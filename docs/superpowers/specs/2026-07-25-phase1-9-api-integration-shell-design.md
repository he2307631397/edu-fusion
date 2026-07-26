# Phase 1.9 API Integration Shell Design

## Purpose

Phase 1.9 creates the production-integration shell for EduFusion answer-sheet recognition without introducing production transport, storage, scoring, PDF ingestion, or business workflows. The deliverable is a stable public API contract and a minimal in-process service boundary that can later be hosted by HTTP, gRPC, a queue worker, or a CLI adapter.

This phase is intentionally smaller than a full service. It turns the existing `fusion-api` and `fusion-sdk` skeletons into versioned, compatibility-tested contracts and adds a `fusion-api` service layer that delegates recognition to existing runtime crates.

## Current context

Existing crates already separate core responsibilities:

- `fusion-core` owns shared image, geometry, and error primitives.
- `omr-engine` owns OMR image recognition and must stay independent from answer-sheet and OCR crates.
- `answer-sheet-engine` owns template loading, lint enforcement, template expansion, and answer aggregation.
- `ocr-runtime` owns optional OCR request/result/backend DTOs and deterministic test backends.
- `exam-runtime` owns composition of answer-sheet OMR and optional OCR results.
- `fusion-api` currently contains minimal API DTOs only.
- `fusion-sdk` currently contains a minimal request builder and public path constant.

Phase 1.9 should build on these boundaries instead of moving logic across them.

## Non-negotiable boundaries

1. `omr-engine` must not depend on `answer-sheet-engine`, `ocr-runtime`, `fusion-api`, `fusion-sdk`, or OCR tooling.
2. `fusion-api` may depend on `exam-runtime` because it is the integration shell, but `exam-runtime` must not depend on `fusion-api`.
3. `fusion-sdk` may depend on `fusion-api` DTOs, but must not depend on `exam-runtime`, OMR, OCR, or image processing crates.
4. Default builds must not pull in real OCR, OpenCV, Tesseract, VLM, LLM, database, web server, or PDF production dependencies.
5. Production answer-sheet recognition remains `template.json + PNG/JPEG image` for this phase.
6. PDF rendering remains an optional development/runtime feature outside the default API shell.
7. All public request, response, status, and error-code JSON must be deterministic and compatibility-tested.

## Recommended approach

Use an in-process service contract first.

`fusion-api` should expose versioned DTOs and a small `AnswerSheetApiService` that accepts public API requests, validates API-level inputs, delegates to `exam-runtime`, and maps runtime results/errors into public response envelopes.

This is preferred over adding an HTTP server now because it locks the public contract without forcing a transport framework, async runtime, file upload policy, authentication, deployment topology, or storage backend. A future HTTP or gRPC adapter can be a thin wrapper around the same service.

Alternative approaches considered:

1. **DTO-only contract.** This is safest but leaves Phase 1.9 without a service skeleton or mapping behavior, so compatibility tests cannot cover runtime integration.
2. **Full HTTP service now.** This looks production-like but would force premature choices for Axum/Actix, request size limits, auth, multipart files, artifacts, and deployment.
3. **In-process service shell.** This gives stable contracts and integration tests while preserving deployment flexibility. This is the chosen approach.

## Public API shape

The phase should define a versioned `v1` answer-sheet recognition API in `fusion-api`.

Canonical endpoint identifier for future transports:

```text
POST /v1/answer-sheets:recognize
```

The path remains a string constant in SDK and API docs. Phase 1.9 does not start an HTTP server.

### Request DTO

`RecognizeAnswerSheetApiRequest` should be strict and transport-neutral:

```json
{
  "api_version": "v1",
  "request_id": "req-001",
  "template_ref": "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
  "image_ref": "fixtures/answer-sheets/real-samples/scans/real-answer-sheet.png",
  "options": {
    "review_confidence_threshold": 0.85,
    "include_debug": false,
    "save_normalized_image": true,
    "save_marked_image": true,
    "ocr": {
      "mode": "disabled",
      "required": false,
      "regions": []
    }
  }
}
```

Field decisions:

- `api_version` is required and currently only accepts `v1`.
- `request_id` is required so responses and errors are traceable without introducing a database task model.
- `template_ref` is a caller-provided reference understood by the service adapter. In the initial in-process file service, it is a local file path.
- `image_ref` is a caller-provided PNG/JPEG reference. In the initial in-process file service, it is a local file path.
- `options.ocr.mode` is explicit. The initial supported value is `disabled`; `noop` and `static_fixture` may be added only if the implementation task explicitly wires deterministic OCR test backends without adding real OCR dependencies.
- Unknown fields should be rejected with serde `deny_unknown_fields` on public DTOs.

### Response envelope

Every successful service call should return a public response envelope, not raw runtime structs:

```json
{
  "api_version": "v1",
  "request_id": "req-001",
  "status": "succeeded",
  "result": {
    "recognition_status": "recognized",
    "template_id": "real-answer-sheet-v1",
    "image": {
      "source": "fixtures/answer-sheets/real-samples/scans/real-answer-sheet.png",
      "normalized_image": null,
      "marked_image": null
    },
    "answers": [],
    "ocr_text": [],
    "quality": {
      "page_size": null,
      "global_threshold": null,
      "low_confidence_bubbles": 0,
      "multi_marked_fields": [],
      "blank_fields": []
    },
    "warnings": []
  },
  "error": null
}
```

`status` is an API task status and should be one of:

- `succeeded`
- `needs_review`
- `failed`

The previous generic task values `pending` and `running` can remain available as enum variants for future async transports, but the synchronous in-process service only returns terminal statuses.

### Error envelope

Errors should be public, versioned, and stable:

```json
{
  "api_version": "v1",
  "request_id": "req-001",
  "status": "failed",
  "result": null,
  "error": {
    "code": "template_invalid",
    "message": "template lint failed: ...",
    "details": [
      {
        "path": "$.field_blocks[0].origin.x",
        "message": "origin.x must be non-negative"
      }
    ]
  }
}
```

Initial public error codes:

| Code | Meaning | Runtime mapping |
| --- | --- | --- |
| `invalid_request` | API DTO or option validation failed | API validation before runtime |
| `unsupported_api_version` | `api_version` is not accepted | API validation before runtime |
| `template_not_found` | Template reference could not be read | runtime/file IO load failure matching template path |
| `template_invalid` | Template JSON/schema/lint failed | answer-sheet template loader/lint failure |
| `image_not_found` | Image reference could not be read | runtime/file IO load failure matching image path |
| `image_invalid` | Image decode or size validation failed | image decode/normalize errors |
| `recognition_failed` | Recognition ran but failed | runtime `RecognitionFailed` or failed OMR/OCR status |
| `internal_error` | Unexpected non-contract failure | fallback only |

The implementation must avoid leaking unstable Rust debug strings into `code`. Messages may include runtime text for developer usefulness, but compatibility tests should only assert stable code, status, version, and selected path fields.

## Service components

### `fusion-api::version`

Owns `ApiVersion` serialization as `"v1"`, parsing, and constants. The enum should use serde snake/lowercase behavior and compatibility tests should snapshot the JSON string.

### `fusion-api::error`

Owns public error DTOs:

- `ApiErrorCode`
- `ApiErrorDetail`
- `ApiError`
- helpers for mapping `fusion_core::FusionError` into stable public codes

Mapping should be conservative. If the mapper cannot identify a specific path or category, it should return `internal_error` rather than inventing a misleading code.

### `fusion-api::answer_sheet`

Owns public answer-sheet request and response DTOs. It can keep existing field-answer response DTOs if they are made strict, versioned, and compatible with runtime mappings.

New or revised DTOs:

- `RecognizeAnswerSheetApiRequest`
- `RecognizeAnswerSheetApiOptions`
- `RecognizeAnswerSheetOcrApiOptions`
- `RecognizeAnswerSheetApiEnvelope`
- `RecognizeAnswerSheetApiResult`
- `RecognizedImageRefs`
- `ApiFieldAnswer`
- `ApiBubbleEvidence`
- `ApiRecognitionQuality`

All public DTOs should derive `Serialize`, `Deserialize`, `Debug`, `Clone`, and `PartialEq`, and should use `#[serde(deny_unknown_fields)]`.

### `fusion-api::service`

Owns the minimal in-process service skeleton:

- `AnswerSheetApiService`
- `AnswerSheetFileResolver`
- `RecognizeAnswerSheetApiServiceRequest` only if a wrapper is needed to distinguish public refs from resolved local files

The first resolver can be a local-file resolver that treats `template_ref` and `image_ref` as paths. This is enough for SDK/demo examples and compatibility tests. Future transport layers can supply different resolvers without changing the public DTO.

The service flow:

1. Validate `api_version`, `request_id`, refs, and options.
2. Resolve `template_ref` and `image_ref` to local paths.
3. Build `exam_runtime::answer_sheet::RecognizeAnswerSheetFilesRequest`.
4. Run `recognize_answer_sheet_files`.
5. If OCR mode is disabled, map OMR result to public result with empty `ocr_text`.
6. If deterministic OCR modes are explicitly included in implementation, call `exam_runtime::ocr::recognize_answer_sheet_with_ocr` with only deterministic test backends.
7. Map runtime result status to API envelope status.
8. Map runtime errors to public `ApiError`.

### `fusion-sdk::answer_sheet`

The SDK remains dependency-light. It should expose:

- `RECOGNIZE_ANSWER_SHEET_PATH`
- `RecognizeAnswerSheetBuilder`
- methods to set `request_id`, threshold, debug, and artifact options
- `build()` returning `RecognizeAnswerSheetApiRequest`

The SDK should not send HTTP requests in Phase 1.9. It only helps construct stable DTOs and examples.

## Compatibility tests

Phase 1.9 should add deterministic compatibility tests, preferably under `crates/fusion-api/tests/compatibility.rs` and `crates/fusion-sdk/tests/answer_sheet_builder.rs`.

Required compatibility coverage:

1. Request JSON roundtrip for the canonical `v1` recognition request.
2. Response JSON shape for a successful recognition envelope.
3. Error JSON shape and stable error code for unsupported API version.
4. Unknown public DTO fields are rejected.
5. SDK builder emits the same canonical request JSON expected by `fusion-api`.
6. In-process file service can recognize a synthetic or existing fixture PNG using a template path.
7. Missing template maps to `template_not_found`.
8. Missing image maps to `image_not_found`.
9. Invalid template JSON or template lint failure maps to `template_invalid`.
10. `omr-engine` dependency boundary remains preserved by metadata/grep check.

Tests should prefer exact JSON field assertions over whole pretty snapshots, except for small canonical examples where sorted stable JSON is practical.

## SDK and demo examples

Phase 1.9 should add examples that demonstrate contract usage, not production deployment:

- `examples/api-recognize-answer-sheet.rs` or an equivalent crate example that builds a request with `fusion-sdk`, calls the in-process `fusion-api` service, and prints stable response JSON.
- Documentation showing the future HTTP path and the current in-process invocation.

The example should use existing committed fixture assets. It must not require network, database, OCR model, PDF rendering, OpenCV, or external services.

## Documentation deliverables

Add or update:

- `docs/20-modules/fusion-api/README.md` for API DTOs, error codes, and service boundary.
- `docs/20-modules/fusion-sdk/README.md` for builder usage and path constants.
- `docs/30-phases/phase1-9-api-integration-shell/design.md` as the phase-facing summary or link to this spec.
- `docs/README.md` links for the Phase 1.9 design and implementation plan.

If duplication becomes likely, keep the long-term module details under `20-modules/` and let the phase document link to them.

## Out of scope

Phase 1.9 does not add:

- A running HTTP or gRPC server.
- Authentication, authorization, tenants, users, classes, students, papers, question banks, scoring, grading, or review UI.
- Multipart upload handling, object storage, database persistence, queue jobs, or batch imports.
- Production PDF ingestion.
- Real OCR model dependencies.
- OpenCV in default runtime paths.
- Changes to OMR marker detection or bubble classification algorithms.

## Acceptance criteria

Phase 1.9 is complete when:

1. Public API DTOs are versioned, strict, serde-compatible, and documented.
2. Public error codes are stable, documented, and covered by tests.
3. `fusion-api` exposes a minimal in-process answer-sheet service shell that delegates to `exam-runtime`.
4. `fusion-sdk` builds canonical requests without runtime dependencies.
5. Compatibility tests prove request, success response, and error JSON stability.
6. The demo example runs without external services.
7. Full workspace tests pass.
8. Formatting passes.
9. Docs links pass.
10. Cargo metadata or dependency grep proves the OMR/OCR/API boundaries remain intact.

## Self-review notes

- Placeholder scan: no intentional placeholders remain.
- Scope check: this spec is one implementation-sized phase because it covers only DTOs, stable error mapping, an in-process service shell, SDK builder, examples, docs, and tests.
- Ambiguity resolution: Phase 1.9 explicitly does not add an HTTP server. The service skeleton is in-process and transport-neutral.
- Boundary check: `fusion-api` may depend on `exam-runtime`; `fusion-sdk` remains DTO-only; `omr-engine` remains isolated.
