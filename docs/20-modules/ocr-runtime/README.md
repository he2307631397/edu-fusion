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
franken_ocr = { path = "../../../../../franken_ocr", optional = true }
```

This source checkout must exist beside the EduFusion repository/worktree layout. The workspace root includes an EduFusion-owned `[patch.crates-io] asupersync = { path = "../../../asupersync" }` because Cargo only honors patches from the root manifest, not from the transitive `franken_ocr` path dependency. The patch is required only when the non-default `franken-ocr` feature pulls the local franken_ocr/frankensqlite stack and remains inert for default EduFusion builds.

`exam-runtime` may compose OMR and OCR outputs by converting normalized images into `ocr-runtime::OcrImage` requests and calling an explicit `OcrBackend`.

`omr-engine` must not depend on `ocr-runtime`.

## Feature gates

The default build includes only DTOs, validation, `NoopOcrBackend`, and `StaticFixtureOcrBackend`.

The `franken-ocr` feature enables `FrankenOcrBackend` and the EduFusion model registry:

- `FrankenOcrBackend::new` resolves the configured model and constructs `franken_ocr::OcrEngine` fail-closed.
- Each request region is cropped from the validated grayscale `OcrImage`, decoded as an in-memory image, and sent to `OcrEngine::recognize_dynamic_with_model` with the resolved model path.
- Non-empty OCR output is trimmed and returned as `recognized` with confidence `1.0`; empty output is returned as `blank`.
- Configuration and model-readiness failures are reported as `invalid_input`; runtime OCR failures are reported as `recognition_failed`.

## Model registry and runtime downloads

EduFusion uses its own `FrankenModelRegistry` boundary to report model readiness before constructing the OCR backend.

Model lookup order and metadata behavior:

1. Explicit EduFusion manifest entries win. If `FrankenModelRegistryConfig::manifest_path` points at an EduFusion manifest, matching entries provide filename, size, sha256, and license notice.
2. If no EduFusion manifest entry matches and the `franken-ocr` feature is enabled, EduFusion adapts `franken_ocr::dist::builtin_manifest()` metadata for the selected model and quant.
3. Default registry roots include `EDUFUSION_OCR_MODEL_DIR` entries first, then `franken_ocr::dist::cache_models_dir()` when available.

EduFusion never calls `franken_ocr::dist::pull` from production code. Operators must provision model files out of band into an explicit path, an EduFusion registry root, or the upstream franken_ocr cache directory.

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
