# fusion-api

`fusion-api` owns EduFusion public API contracts and the Phase 1.9 in-process service shell.

## Scope

- Versioned public DTOs for answer-sheet recognition.
- Stable API task statuses and error codes.
- A local-file in-process service that delegates to `exam-runtime`.
- Transport-neutral endpoint constants for future HTTP/gRPC adapters.

## Current endpoint contract

```text
POST /v1/answer-sheets:recognize
```

Phase 1.9 does not start an HTTP server. The path is a compatibility constant used by SDKs, examples, and future transports.

## Required request fields

- `api_version`: currently `v1`.
- `request_id`: caller-provided trace id.
- `template_ref`: local template JSON path for the Phase 1.9 local-file service.
- `image_ref`: local PNG/JPEG path for the Phase 1.9 local-file service.
- `options`: recognition flags, threshold, and explicit OCR mode.

Unknown fields are rejected by public DTO deserialization.

## Stable error codes

- `invalid_request`
- `unsupported_api_version`
- `template_not_found`
- `template_invalid`
- `image_not_found`
- `image_invalid`
- `recognition_failed`
- `internal_error`

## Boundary rules

`fusion-api` may depend on `exam-runtime` because it is the integration shell. `omr-engine` must not depend on `fusion-api`, `fusion-sdk`, `answer-sheet-engine`, or `ocr-runtime`.
