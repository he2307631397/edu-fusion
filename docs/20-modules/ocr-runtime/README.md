# OCR Runtime Module

`ocr-runtime` owns EduFusion's optional text-region recognition boundary.

## Responsibilities

- Define OCR request and result DTOs for application-provided text regions.
- Validate image size, pixel data, OCR region bounds, duplicate region IDs, and confidence thresholds.
- Expose the `OcrBackend` trait for real or deterministic OCR implementations.
- Provide deterministic `NoopOcrBackend` and `StaticFixtureOcrBackend` implementations for development and tests.
- When the `franken-ocr` feature is explicitly enabled, adapt local `franken_ocr` model metadata and run OCR against caller-supplied regions.

## Non-responsibilities

- It does not perform OMR bubble recognition.
- It does not own answer-sheet template expansion.
- It does not add teacher review UI, scoring, database workflows, or service endpoints.
- It does not ingest PDFs in production.
- It does not include a real OCR model in the default build.
- It does not download OCR models at runtime.

## Dependency boundary

`ocr-runtime` depends on `fusion-core` and serialization crates only in the default build. It must not depend on `omr-engine`.

The optional `franken-ocr` feature adds a non-default local path dependency on the sibling checkout at `/Volumes/wdata/work/tech/franken_ocr` through:

```toml
franken_ocr = { path = "../../../franken_ocr", optional = true }
```

This source checkout must exist beside the main EduFusion repository checkout. The workspace root includes an EduFusion-owned `[patch.crates-io] asupersync = { path = "../asupersync" }` because Cargo only honors patches from the root manifest, not from the transitive `franken_ocr` path dependency. The patch is required only when the non-default `franken-ocr` feature pulls the local franken_ocr/frankensqlite stack and remains inert for default EduFusion builds.

`exam-runtime` may compose OMR and OCR outputs by converting normalized images into `ocr-runtime::OcrImage` requests and calling an explicit `OcrBackend`.

`omr-engine` must not depend on `ocr-runtime`.

## Feature gates

The default build includes only DTOs, validation, `NoopOcrBackend`, and `StaticFixtureOcrBackend`.

The `franken-ocr` feature enables `FrankenOcrBackend` and the EduFusion model registry:

- `FrankenOcrBackend::new` resolves the configured model and constructs `franken_ocr::OcrEngine` fail-closed.
- Each request region is cropped from the validated grayscale `OcrImage`, decoded as an in-memory image, and sent to `OcrEngine::recognize_dynamic_with_model` with the resolved model path.
- Non-empty OCR output is trimmed and returned as `recognized` with confidence `1.0`; empty output is returned as `blank`.
- Configuration and model-readiness failures are reported as `invalid_input`; runtime OCR failures are reported as `recognition_failed`.

## Model registry, deployment directories, and downloads

EduFusion uses its own `FrankenModelRegistry` boundary to report model readiness before constructing the OCR backend. The registry is read-only during normal status checks, service startup, and request handling.

Model lookup order and metadata behavior:

1. Explicit EduFusion manifest entries win. If `FrankenModelRegistryConfig::manifest_path` points at an EduFusion manifest, matching entries provide filename, size, sha256, and license notice.
2. If no EduFusion manifest entry matches and the `franken-ocr` feature is enabled, EduFusion adapts `franken_ocr::dist::builtin_manifest()` metadata for the selected model and quant.
3. Deployment roots are resolved in this order: explicit configuration roots, `EDUFUSION_OCR_MODEL_DIR`, bundle-relative `models/ocr`, platform defaults, then upstream franken_ocr cache when enabled.

Recommended model directories:

| Deployment | OCR model directory |
| --- | --- |
| Runtime bundle | `<bundle-root>/models/ocr` |
| Linux server | `/var/lib/edufusion/models/ocr` |
| macOS app/dev | `~/Library/Application Support/EduFusion/models/ocr` |
| Windows service/app | `%ProgramData%\\EduFusion\\models\\ocr` |
| Docker/server volume | `/models/ocr` with `EDUFUSION_OCR_MODEL_DIR=/models/ocr` |

EduFusion production code never calls `franken_ocr::dist::pull`. Operators must provision model files out of band into an explicit path, an EduFusion registry root, or the upstream franken_ocr cache directory.

Large model downloads should not use the default home cache when that filesystem is small. The upstream `franken_ocr pull` command currently installs into `$HOME/.cache/franken_ocr/models` on non-Windows platforms, so set `HOME` only for the maintenance command and keep Cargo's cache pinned separately:

```bash
MODEL_HOME=/Volumes/wdata/edufusion-model-cache
mkdir -p "$MODEL_HOME"
cd /Volumes/wdata/work/tech/franken_ocr

HOME="$MODEL_HOME" \
CARGO_HOME=/Volumes/wdata/rust/.cargo \
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH \
  cargo run --locked -- pull unlimited-ocr --quant int8
```

That command installs the default int8 artifact under:

```text
/Volumes/wdata/edufusion-model-cache/.cache/franken_ocr/models
```

Point EduFusion at that directory for status checks or runtime configuration:

```bash
cd /Volumes/wdata/work/tech/edu-fusion

EDUFUSION_OCR_MODEL_DIR=/Volumes/wdata/edufusion-model-cache/.cache/franken_ocr/models \
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH \
  rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked -- \
    unlimited-ocr int8
```

If the status reports `ready`, run the live OCR smoke test with the installed `.focrq` path:

```bash
EDUFUSION_FRANKEN_OCR_MODEL=/Volumes/wdata/edufusion-model-cache/.cache/franken_ocr/models/unlimited-ocr.int8.focrq \
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH \
  rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked -- --ignored
```

Read-only status example:

```bash
rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked -- \
  --bundle-root /opt/edufusion
```

Docker volume example:

```bash
EDUFUSION_OCR_MODEL_DIR=/models/ocr \
  rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked -- \
  --no-platform-defaults --no-upstream-cache
```

Explicit maintenance downloads are allowed only through a deliberate operator command or deployment script. A future EduFusion CLI may expose:

```bash
edufusion model status ocr
edufusion model pull ocr --model unlimited-ocr --quant int8 --output /models/ocr
edufusion model verify ocr --model unlimited-ocr --quant int8
```

`model status` and service startup must not download by default. Any future `--pull-if-missing` flag must be explicit and must remain outside request handling.
## Real OCR smoke test

The live OCR integration test is ignored by default because it requires a large local model:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH \
  rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked
```

A non-ignored run should compile the test target and report the smoke test as ignored. To run it against a local model:

```bash
EDUFUSION_FRANKEN_OCR_MODEL=/path/to/model.focrq \
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH \
  rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked -- --ignored
```
