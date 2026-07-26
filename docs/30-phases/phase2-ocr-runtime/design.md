# Phase 2 OCR Runtime Delivery

Phase 2 introduces an optional OCR runtime boundary for text regions while preserving the Phase 1 OMR production boundary.

## Delivered in Phase 2.0

- `crates/ocr-runtime` with OCR DTOs, request validation, `OcrBackend`, `NoopOcrBackend`, and `StaticFixtureOcrBackend`.
- `exam-runtime` composition for explicit answer-sheet OMR plus OCR output.
- Tests for OCR request validation, deterministic backends, combined serialization, and default OMR regression.
- Documentation for the future `franken-ocr` feature gate.

## Preserved boundaries

- Default OMR remains `template coordinates + PNG/JPEG -> recognition JSON`.
- OCR is optional and explicit.
- A real OCR model is not included in the default build.
- Production PDF ingestion remains out of scope.
- `omr-engine` must not depend on `ocr-runtime`.

## Delivered Phase 1.8 prerequisites

Phase 1.8 has now been delivered after the original Phase 2 boundary plan was written. Its template schema and tooling contracts are preserved as prerequisites for future OCR-aware template extensions.

## Delivered Phase 1.9 prerequisites

Phase 1.9 has now been delivered after the original Phase 2 boundary plan was written. Its public API and SDK shell remain separate from `ocr-runtime`; future OCR API exposure should reuse the same strict DTO and compatibility-test discipline.

## Future `franken_ocr` adapter shape

A future adapter should implement `ocr_runtime::OcrBackend` behind a non-default `franken-ocr` feature. It may call a Rust library, external process, or service wrapper, but it must keep model/runtime dependencies out of the default workspace build.

The adapter should return `OcrTextResult` values with original region evidence, confidence, backend ID, status, and warnings rather than applying business decisions.
