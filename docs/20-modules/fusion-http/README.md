# fusion-http

`fusion-http` is the HTTP transport shell for EduFusion services. It adapts business-facing HTTP routes into stable EduFusion public DTOs and service calls.

## Purpose

- Expose selected EduFusion capabilities over HTTP.
- Keep HTTP routing, request wrappers, response wrappers, and transport errors outside `fusion-api`.
- Keep reusable public DTOs and error codes in `fusion-api`.
- Keep OCR/OMR/runtime business logic out of HTTP handlers.

## Reference structure

The service structure should follow the user's reference project at `/Volumes/wdata/mountainsea-lab/mountquant/services/hmds-server` where it fits EduFusion.

Recommended layout:

```text
crates/fusion-http/
├── Cargo.toml
├── src/
│   ├── main.rs              # thin tokio entry point
│   ├── lib.rs               # exports config, error, server
│   ├── config.rs            # HTTP service configuration
│   ├── error.rs             # transport error and IntoResponse mapping
│   └── server/
│       ├── mod.rs           # run_server, build_routes, route groups
│       ├── handlers.rs      # route handlers
│       └── reqsp.rs         # route-specific HTTP request/response wrappers
└── tests/
    └── http_routes.rs       # axum route tests
```

The crate should borrow the reference service's separation of bootstrap, route construction, handlers, config, errors, and request/response wrappers. It should not copy database, global model manager, background sync, or exchange-client code.

## DTO ownership rule

`fusion-api` owns only public, stable, cross-business contracts:

- public DTOs,
- API versions,
- stable error codes,
- transport-neutral endpoint constants,
- in-process service adapters.

`fusion-http::server::reqsp` owns business-facing HTTP request and response wrappers. These wrappers may change as application requirements change. Each wrapper must explicitly convert into a stable `fusion-api` DTO or service call shape before invoking reusable EduFusion services.

This avoids pushing every business workflow parameter into `fusion-api` while preserving a stable reusable core contract.

## Handler rule

HTTP handlers should be thin:

1. Accept axum extractors.
2. Deserialize route-specific `reqsp` models.
3. Convert wrappers into `fusion-api` DTOs or service request objects.
4. Call a service adapter, such as `AnswerSheetApiService::local_files()`.
5. Return JSON or a transport error.

Handlers must not implement OMR, OCR, template parsing, model download, storage-client logic, or long-running orchestration.

## Phase 1.10 endpoint

Phase 1.10 exposes the existing answer-sheet recognition capability in local-file mode.

```text
GET  /healthz
POST /v1/answer-sheets:recognize
```

The recognition path should use `fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH` instead of duplicating the string.

Phase 1.10 HTTP request wrapper:

```json
{
  "request_id": "req-001",
  "template_ref": "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
  "image_ref": "fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png",
  "options": {
    "save_marked_image": true,
    "save_normalized_image": true,
    "include_debug": false,
    "review_confidence_threshold": 0.85,
    "ocr": {
      "mode": "disabled",
      "required": false,
      "regions": []
    }
  }
}
```

The wrapper omits `api_version` because the route path carries `/v1`. The conversion layer sets `ApiVersion::V1` when constructing `RecognizeAnswerSheetApiRequest`.

## Error model

Use two layers of errors:

1. Transport errors in `fusion-http::error`, such as malformed JSON or server binding failures.
2. API recognition failures in `fusion-api` envelopes, such as invalid request fields or missing local files.

Recommended HTTP status behavior:

| Case | HTTP status | Body owner |
| --- | --- | --- |
| health check succeeds | `200` | `fusion-http::server::reqsp::HealthResponse` |
| malformed JSON | `400` | `fusion-http::error::TransportErrorResponse` |
| unknown HTTP wrapper field | `400` | `fusion-http::error::TransportErrorResponse` |
| valid request with API validation failure | `200` | `fusion-api` envelope |
| valid request with missing local files | `200` | `fusion-api` envelope |
| bind/listen failure | startup error | `fusion-http::error` |

## Configuration rule

Phase 1.10 needs only a listen address.

- CLI flag: `--listen 127.0.0.1:3000`.
- Default: `127.0.0.1:3000`.

Do not add COS configuration in Phase 1.10. Future COS integration should add an explicit storage configuration design covering credentials, region, bucket allowlists, tenant prefixes, temporary download/cache policy, file size limits, and audit logging.

## Future extension points

When COS support is added later:

- Add storage config to `fusion-http::config` or a dedicated storage config module.
- Add route-specific COS request wrappers in `server::reqsp`.
- Add a storage adapter module outside handlers.
- Convert COS refs into local temporary files or future stream-based service requests.
- Keep public reusable storage DTOs in `fusion-api` only if they become stable cross-business contracts.

When async jobs are added later:

- Add job request/response wrappers in `server::reqsp`.
- Add a queue/runtime service layer outside handlers.
- Keep synchronous local-file recognition available for tests and small local deployments.
