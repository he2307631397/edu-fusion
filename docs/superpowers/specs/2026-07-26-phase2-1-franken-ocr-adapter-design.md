# Phase 2.1 Franken OCR Adapter Design

## Purpose

Phase 2 delivered EduFusion's OCR runtime boundary, strict OCR DTOs, deterministic backends, and explicit `exam-runtime` composition. Phase 2.1 adds the first real OCR backend before Phase 3: a non-default `franken_ocr` adapter that can recognize application-provided text regions from answer-sheet images while preserving all existing dependency boundaries.

This design intentionally follows [`docs/10-references/franken-ocr-integration.md`](../../10-references/franken-ocr-integration.md). The preferred integration shape is Rust library embedding with a long-lived `franken_ocr::OcrEngine`, not a per-request CLI subprocess.

## Feasibility findings

Local investigation found the adapter is technically feasible with conditions:

1. `franken_ocr` exposes the required Rust library API:
   - `OcrEngine::recognize_with_model(&Path, &Path) -> FocrResult<String>`.
   - `OcrEngine::recognize_with_layout_model(&Path, &Path) -> FocrResult<RecognizedDocument>`.
   - `RecognizedDocument { markdown, layout }` carries model text plus layout spans.
2. The upstream `focr models --json` manifest reports `unlimited-ocr` as `ready`, implemented, and pullable with the `int8` quant.
3. The default document OCR artifact is `unlimited-ocr.v0.7.0.int8.focrq`, about 4.16 GB, with release-bound SHA256 verification.
4. Source builds are possible only when sibling path dependencies are present beside `franken_ocr`: `../asupersync`, `../frankentorch`, and `../frankensqlite`. The local development environment has that sibling layout under `/Volumes/wdata/work/tech/`, so Phase 2.1 may use a non-default path dependency for the `franken-ocr` feature.
5. Current network conditions prevented completing a model download in-session. `focr pull` started correctly and failed only by timeout. Phase 2.1 therefore treats model files as explicit local prerequisites for real-OCR tests and runtime use.

## Scope

In scope:

1. Add a feature-gated `FrankenOcrBackend` under `ocr-runtime`.
2. Keep `franken-ocr` disabled by default.
3. Require an explicit model path or explicitly resolved cache model path. Missing models fail closed with a backend error and actionable message.
4. Convert EduFusion's grayscale `OcrImage` and selected `OcrRegion` rectangles into temporary image files or cropped `DynamicImage` inputs suitable for `franken_ocr`.
5. Return one `OcrTextResult` per requested region.
6. Preserve OCR-owned evidence: every result keeps the request region and `source_image` artifact.
7. Add a gated real OCR integration test that only runs when a valid local model path is provided.
8. Add deterministic non-model tests for adapter configuration, missing model behavior, crop validation, and default dependency boundaries.
9. Document model provisioning commands and offline model placement.

Out of scope:

1. No default dependency on `franken_ocr`, OpenCV, Tesseract, Python, CUDA, or general ML frameworks.
2. No automatic network download during normal OCR recognition.
3. No production model redistribution inside the EduFusion repository.
4. No teacher review UI, scoring, or business workflow.
5. No attempt to make `omr-engine` depend on OCR.
6. No Phase 3 service endpoint work beyond preserving DTO compatibility.

## Architecture

```text
ocr-runtime
  default features
    -> OcrBackend trait
    -> NoopOcrBackend
    -> StaticFixtureOcrBackend

ocr-runtime --features franken-ocr
    -> franken module
        -> FrankenOcrConfig
        -> FrankenModelSource
        -> FrankenOcrBackend
             owns Arc<Mutex<franken_ocr::OcrEngine>>
             validates configured model path before recognition
             writes/crops input regions through an adapter-private temp path
             maps focr errors to FusionError::recognition_failed or invalid_input
```

The adapter lives inside `ocr-runtime` because OCR DTOs and backend behavior are OCR-owned. `exam-runtime` continues to compose OCR explicitly through the `OcrBackend` trait. `fusion-api` and `fusion-sdk` remain runtime-light and DTO-focused.

## Public API shape

`ocr-runtime` should export these only when `franken-ocr` is enabled:

```rust
#[cfg(feature = "franken-ocr")]
pub use backend::franken::{FrankenModelSource, FrankenOcrBackend, FrankenOcrConfig};

#[cfg(feature = "franken-ocr")]
pub use models::{
    FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus,
    FrankenModelVerification,
};
```

Backend configuration:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelSource {
    ExplicitPath(PathBuf),
    Environment,
    RegistryModel { model_id: String, quant: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenOcrConfig {
    pub model_source: FrankenModelSource,
    pub backend_id: String,
    pub registry: FrankenModelRegistryConfig,
}
```

Expected constructors:

```rust
impl FrankenOcrConfig {
    pub fn explicit_model(path: impl Into<PathBuf>) -> Self;
    pub fn from_environment() -> FusionResult<Self>;
    pub fn registry_default_model() -> Self;
}

impl FrankenOcrBackend {
    pub fn new(config: FrankenOcrConfig) -> FusionResult<Self>;
    pub fn resolved_model_path(&self) -> &Path;
    pub fn model_file(&self) -> &FrankenModelFile;
}
```

`new` must resolve and validate the model path. It must not silently create a backend that later returns deterministic empty text because a model is missing.

## Model management architecture

Phase 2.1 should introduce an EduFusion-owned model registry abstraction instead of treating the model as a raw path hidden inside the backend. The recognition backend should only consume a verified `FrankenModelFile`. Model discovery, integrity checking, lifecycle metadata, and operator-facing status belong to the registry.

When the `franken-ocr` feature is enabled, the registry should adapt `franken_ocr`'s public model-management API instead of duplicating stale constants. It may read `franken_ocr::dist::builtin_manifest()` for filename, size, SHA256, recipe, and license metadata, and `franken_ocr::dist::cache_models_dir()` for the upstream cache convention. EduFusion still owns the policy: it reports readiness, verifies local files, and fails closed, but it must not call `franken_ocr::dist::pull` during recognition or status checks.

```text
operator or deployment automation
  -> focr pull / offline mirror / artifact copy
  -> EduFusion model registry
       reads model roots
       checks file presence
       checks optional sha256 and byte size
       records model id, quant, filename, source, license, status
       returns verified FrankenModelFile
  -> FrankenOcrBackend
       loads OcrEngine with verified path
       recognizes OCR regions
```

Registry configuration:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelRegistryConfig {
    pub roots: Vec<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelFile {
    pub model_id: String,
    pub quant: String,
    pub path: PathBuf,
    pub filename: String,
    pub expected_sha256: Option<String>,
    pub expected_size_bytes: Option<u64>,
    pub license_notice: Option<String>,
    pub verification: FrankenModelVerification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelVerification {
    VerifiedSha256,
    VerifiedSizeOnly,
    PresentUnchecked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelStatus {
    Ready(FrankenModelFile),
    Missing { model_id: String, quant: String, searched_roots: Vec<PathBuf> },
    Invalid { path: PathBuf, reason: String },
}
```

Model root resolution order:

1. Explicit registry roots from `FrankenModelRegistryConfig`.
2. `EDUFUSION_OCR_MODEL_DIR`, split using the platform path separator.
3. `FOCR_MODEL_PATH` parent directory when a single explicit model path is configured.
4. `~/.cache/franken_ocr/models` on Unix-like systems or `%LOCALAPPDATA%\\franken_ocr\\models` on Windows, matching franken_ocr's cache convention.

The default target for Phase 2.1 is `model_id = "unlimited-ocr"` and `quant = "int8"`. The registry should also allow additional records later for `got-ocr2`, `tromr`, or locally mirrored variants without changing `OcrBackend`.

## Recognition strategy

Phase 2.1 recognizes configured regions independently. The first implementation should crop each requested region and call `OcrEngine::recognize_with_model` on that cropped image. This maps naturally to EduFusion's current `OcrRequest`, where the application already supplies text regions.

Reasoning:

1. EduFusion currently needs names, classes, school fields, and subjective text areas, not full-document Markdown indexing.
2. Region-level calls produce direct one-result-per-region behavior without solving full-page layout-to-region matching first.
3. Full-page layout recognition remains a later extension once the `franken_ocr` adapter is proven.

The backend should mark text as:

- `Recognized` when trimmed model output is non-empty and confidence is above threshold.
- `Blank` when trimmed model output is empty.
- `LowConfidence` only if a future calibrated confidence exists and falls below threshold.
- `Failed` only for region-local errors that can be represented as results. Global configuration, model load, and image decode errors should return `FusionError`.

Because `franken_ocr` does not expose calibrated per-region confidence in the inspected API, Phase 2.1 should use `Confidence::clamp(1.0)` for successful non-empty model output and add a `BackendMessage` warning explaining that calibrated confidence is unavailable when necessary.

## Model provisioning and maintenance

EduFusion must not embed model bytes, but it must own the operational contract for model readiness. Supported provisioning paths:

1. Explicit path: application passes a `.focrq` path through `FrankenOcrConfig::explicit_model`.
2. Environment path: adapter reads `FOCR_MODEL_PATH` and requires it to point to an existing file.
3. Registry path: adapter resolves `unlimited-ocr/int8` through the EduFusion model registry across configured roots and default franken cache roots.

Operational documentation should recommend:

```bash
# Online setup performed outside normal EduFusion request handling.
/path/to/focr pull

# Or point EduFusion at a model prepared offline.
export FOCR_MODEL_PATH=/opt/edufusion/models/unlimited-ocr.v0.7.0.int8.focrq

# Or maintain a managed model directory for EduFusion deployments.
export EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/models
```

Model maintenance rules:

1. Recognition requests must never download model files.
2. Registry status commands may report missing models and exact operator remediation, but must not mutate the filesystem unless an explicit future install command is added.
3. Registry records should preserve model id, quant, filename, size, SHA256 when known, license notice, and verification level.
4. Corrupt or mismatched files must be reported as `Invalid`, not silently ignored if they match the requested filename.
5. If a local manifest is provided, it should be treated as the source of expected filename, size, SHA256, tokenizer, sidecars, and license metadata.
6. If no manifest is available, an explicit model path may still be accepted as `PresentUnchecked` unless `require_sha256` is true.
7. The default real OCR model should be declared as `unlimited-ocr/int8`, but the registry must not hard-code recognition logic to only that model.
8. Feature-enabled registry code should prefer `franken_ocr::dist` metadata when available, so EduFusion follows upstream artifact names, hashes, and cache roots without changing upstream behavior.
9. EduFusion must not modify the sibling `franken_ocr` checkout, change its global feature behavior, set or clear `FOCR_*` environment variables behind the operator's back, or call downloader APIs from request handling.

Phase 2.1 should include a small operator-facing CLI under `ocr-runtime` examples or a crate-local test utility only if it remains feature-gated and non-default. The minimum useful command shape is:

```bash
cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked
```

Expected output should be deterministic text or JSON listing searched roots, model status, resolved path, verification level, and remediation hints.

Tests must never try to download a model. A real OCR test should run only when `EDUFUSION_FRANKEN_OCR_MODEL` points to an existing `.focrq` file.

## Dependency boundaries

Default build rules:

1. `ocr-runtime` default features must not depend on `franken_ocr`.
2. `exam-runtime` default features must not pull `franken_ocr` transitively.
3. `omr-engine` must not depend on `ocr-runtime`, `franken_ocr`, `answer-sheet-engine`, `fusion-api`, or `fusion-sdk`.
4. `fusion-sdk` remains DTO-only/runtime-light.

Feature build rules:

1. `ocr-runtime --features franken-ocr` may depend on `franken_ocr` via a local path dependency or later a git dependency once source packaging is stable.
2. The plan must support the current upstream source reality: `franken_ocr` is not a simple crates.io dependency because it requires sibling path dependencies.
3. If EduFusion uses a path dependency for local development, the path must be non-default and documented.
4. EduFusion must consume `franken_ocr` as an external crate through public APIs only. No EduFusion task may patch upstream source or rely on private modules.
5. If the local upstream stack requires a transitive `[patch.crates-io]`, EduFusion may add the root manifest patch required by Cargo's resolver, but only for sibling source checkouts and only with verification that default EduFusion builds do not pull the patched crate.

## Testing strategy

Always-run tests:

1. Config rejects missing explicit model paths.
2. Environment config rejects unset or nonexistent `FOCR_MODEL_PATH`.
3. Default cache config returns an actionable model-not-found error when no cache model exists.
4. Default workspace tests and dependency-boundary checks prove no heavy dependency regression.
5. Image crop logic is tested without loading a model.

Feature-gated tests:

1. `cargo test -p ocr-runtime --features franken-ocr --test franken_config --locked` should pass without a model by asserting fail-closed config errors.
2. `EDUFUSION_FRANKEN_OCR_MODEL=/path/to/unlimited-ocr.v0.7.0.int8.focrq cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked -- --ignored` should run a real PNG fixture and assert non-empty OCR text.

Real fixture policy:

- Use a small committed PNG fixture with printed text.
- If current answer-sheet fixtures are too sparse for OCR, add a tiny generated text fixture under `fixtures/ocr/text-region/simple-name.png`.
- The real test must assert useful behavior, not exact full OCR text unless the model output is stable enough. Minimum accepted assertion: non-empty normalized text plus at least one expected token such as `Alice`, `Name`, or the generated fixture's text.

## Acceptance criteria

Phase 2.1 is accepted when:

1. A docs-only design and implementation plan are committed first.
2. `ocr-runtime` default build remains lightweight.
3. `ocr-runtime --features franken-ocr` compiles in the prepared local `franken_ocr` source environment.
4. Missing model cases fail closed with clear errors.
5. A real OCR test is present, ignored by default, and documented with exact model-path command.
6. When the user supplies the offline model, the real OCR test passes on at least one committed PNG fixture.
7. Default workspace verification still passes.
8. Two independent review gates approve spec compliance and code/documentation quality after implementation.
