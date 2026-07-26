# OCR Runtime Module

`ocr-runtime` owns EduFusion's optional text-region recognition boundary.

## Responsibilities

- Define OCR request and result DTOs for application-provided text regions.
- Validate image size, pixel data, OCR region bounds, duplicate region IDs, and confidence thresholds.
- Expose the `OcrBackend` trait for real or deterministic OCR implementations.
- Provide deterministic `NoopOcrBackend` and `StaticFixtureOcrBackend` implementations for development and tests.

## Non-responsibilities

- It does not perform OMR bubble recognition.
- It does not own answer-sheet template expansion.
- It does not add teacher review UI, scoring, database workflows, or service endpoints.
- It does not ingest PDFs in production.
- It does not include a real OCR model in the default build.

## Dependency boundary

`ocr-runtime` depends on `fusion-core` and serialization crates only. It must not depend on `omr-engine`.

`exam-runtime` may compose OMR and OCR outputs by converting normalized images into `ocr-runtime::OcrImage` requests and calling an explicit `OcrBackend`.

`omr-engine` must not depend on `ocr-runtime`.

## Feature gates

The default build includes only DTOs, validation, `NoopOcrBackend`, and `StaticFixtureOcrBackend`.

The reserved `franken-ocr` feature is for a future adapter to `franken_ocr` or a process/service wrapper. That adapter must not become a default dependency.
