# Phase 2 OCR Runtime Boundary Design

## Purpose

This document records how EduFusion starts Phase 2 OCR Runtime work while preserving the now-delivered Phase 1.8 and Phase 1.9 prerequisites. Phase 1.7 stabilized the OMR real-fixture path, so the next high-value increment is an optional OCR runtime boundary that can read application-provided text regions without changing the default OMR recognition path.

The chosen approach is **delivered 1.8/1.9 prerequisite preservation plus Phase 2 OCR Runtime boundary design**. Phase 2 starts with abstractions and deterministic test backends. A real `franken_ocr` adapter is planned behind a feature gate after the crate boundary is stable.

## Current state

Completed OMR foundation:

- Phase 1 OMR MVP recognizes template-driven bubble fields and returns structured JSON.
- Phase 1.5 supports `template.json + PNG/JPEG` recognition demos.
- Phase 1.6 adds optional PDF development rendering under a feature gate.
- Phase 1.7 adds real answer-sheet rendered PNG fixtures, expected recognition JSON, overlays, and default regression tests.

Existing OCR boundary docs already state that OCR must enter EduFusion through a narrow adapter interface rather than being embedded in the OMR pipeline.

## Phase 1.8 delivered prerequisites

Phase 1.8 is delivered. Its template schema and tooling contracts remain important prerequisites, but they do not block the first OCR runtime increment.

Delivered prerequisites:

1. Publish a formal `AnswerSheetTemplate` JSON Schema.
2. Add a template lint/check CLI with clear diagnostics for:
   - out-of-bounds coordinates
   - invalid ROI dimensions
   - duplicate field labels
   - invalid range expansion
   - inconsistent single-choice or multiple-choice field definitions
3. Stabilize overlay generation commands for application-provided coordinates.
4. Improve schema validation ergonomics for external applications that generate templates.
5. Document a canonical app-to-runtime template handoff contract.

Phase 2 must not make these harder. Any OCR region model should be compatible with a future schema extension for non-bubble regions.

## Phase 1.9 delivered prerequisites

Phase 1.9 is delivered. Its production-integration shell for OMR and future OCR capabilities remains separate from the first OCR runtime crate.

Delivered prerequisites:

1. Add a minimal `fusion-api` service skeleton for OMR/OCR requests.
2. Version public DTOs and error codes.
3. Add API compatibility tests.
4. Add SDK and end-to-end API demo examples.
5. Document production deployment and request/response contracts.

Phase 2 must produce DTOs that can later be exposed by `fusion-api` without rewriting the core OCR result model.

## Phase 2 scope

Phase 2 starts with an optional OCR runtime crate and deterministic test backends.

In scope for the first Phase 2 implementation plan:

1. Add `crates/ocr-runtime` to the workspace.
2. Define OCR request and result types:
   - `OcrRequest`
   - `OcrRegion`
   - `OcrRegionKind`
   - `OcrTextResult`
   - `OcrEvidence`
   - `OcrWarning`
   - `OcrError`
3. Define an `OcrBackend` trait with a stable backend boundary.
4. Implement deterministic development backends:
   - `NoopOcrBackend`, which returns no text and clear warnings.
   - `StaticFixtureOcrBackend`, which returns configured text for tests and fixtures.
5. Add `exam-runtime` composition types for combined OMR and OCR output without forcing OCR into the OMR path.
6. Add tests proving OCR remains optional and default OMR still builds and runs without OCR backend dependencies.
7. Document the future `franken_ocr` adapter shape and feature gate.

Out of scope for the first Phase 2 implementation plan:

1. No real OCR model dependency in the default build.
2. No teacher review UI.
3. No scoring, answer keys, grade calculation, or exam result business logic.
4. No school, class, student, paper, or question-bank database model.
5. No production PDF ingestion.
6. No VLM or LLM recognition chain.
7. No batch import service, file moving side effects, or storage backend commitment.
8. No schema/tooling work from Phase 1.8 except compatibility constraints.
9. No HTTP/gRPC service work from Phase 1.9 except DTO compatibility constraints.

## Recommended architecture

```text
exam-runtime
  -> ocr-runtime
      -> OcrBackend trait
          -> NoopOcrBackend
          -> StaticFixtureOcrBackend
          -> future franken_ocr adapter behind feature gate
```

`ocr-runtime` owns OCR-specific request, result, evidence, warning, and backend abstractions. `exam-runtime` composes OCR with the existing answer-sheet recognition result when an application explicitly asks for text-region extraction.

`omr-engine` must not depend on `ocr-runtime`. OMR marker alignment, ROI sampling, thresholding, and bubble classification remain independent.

`answer-sheet-engine` may continue to own answer-sheet template and region concepts. If OCR regions are added to templates later, they should be represented as application-provided text regions and passed into `ocr-runtime` through stable DTOs.

## Data model direction

`OcrRegion` should represent a rectangular image region and its semantic purpose.

Recommended fields:

- `region_id`: stable application-provided identifier.
- `label`: human-readable label.
- `kind`: semantic enum such as `student_name`, `school_name`, `class_name`, `subjective_answer`, `other`.
- `rect`: pixel-space rectangle in the normalized or source image coordinate space.
- `expected_language`: optional language hint.
- `metadata`: optional string map for future application hints.

`OcrTextResult` should include:

- `region_id`
- `text`
- `confidence`
- `backend`
- `evidence`
- `warnings`
- `status`, for example `recognized`, `blank`, `low_confidence`, `backend_unavailable`, or `failed`

Confidence is evidence, not a business decision. Low confidence should create a warning and keep the original region coordinates available for review.

## Error handling

Errors should distinguish between request problems and backend problems.

Request errors:

- region out of image bounds
- invalid rectangle size
- missing image data
- duplicate region IDs
- unsupported image format

Backend errors:

- backend unavailable
- model not configured
- inference failure
- unsupported language or region kind
- timeout if a future backend supports timeouts

No error should force OMR recognition to fail unless the caller requested a combined operation that treats OCR as required. The default composition should allow OMR success with OCR warnings.

## Feature gate strategy

The default workspace build must not require heavy OCR dependencies.

Recommended gates:

- default: core OCR DTOs plus deterministic test backends only.
- `franken-ocr`: future adapter to `franken_ocr` or a command/service wrapper around it.
- additional OCR backend features only after the adapter interface proves stable.

The first implementation should add boundary tests proving the default build does not pull model/runtime dependencies.

## Testing strategy

Minimum tests for the first implementation plan:

1. `ocr-runtime` unit tests for request validation.
2. `ocr-runtime` unit tests for `NoopOcrBackend` warnings.
3. `ocr-runtime` unit tests for `StaticFixtureOcrBackend` deterministic results.
4. `exam-runtime` tests for combined OMR + OCR result serialization.
5. Default workspace tests proving OMR recognition still passes without real OCR.
6. Dependency checks proving heavy OCR backends are feature-gated.

Real OCR tests should be added only when a feature-gated adapter exists and the environment can supply the backend.

## Documentation outputs

The implementation plan should create or update:

- `docs/30-phases/phase2-ocr-runtime/design.md` or an equivalent phase doc.
- `docs/20-modules/ocr-runtime/README.md` after the crate exists.
- `docs/20-modules/exam-runtime/ocr-boundary.md` to point to the concrete Phase 2 runtime once implemented.
- `docs/README.md` phase and module indexes.

## Success criteria

Phase 2.0 is complete when:

1. `ocr-runtime` exists and builds in the default workspace.
2. The `OcrBackend` trait and core DTOs are documented and tested.
3. Deterministic test backends support meaningful integration tests without a real model.
4. `exam-runtime` can compose OMR and OCR results when OCR regions are provided.
5. Default OMR recognition remains unchanged and does not depend on OCR.
6. The future `franken_ocr` adapter is documented behind a feature gate.
7. Phase 1.8 and Phase 1.9 delivered prerequisites remain explicitly referenced and not silently dropped.
