# Phase 1.10 HTTP Serviceization Design

## Status

Approved for design documentation on 2026-07-26.

## User decision summary

EduFusion should add a minimal HTTP service before moving into later AI or COS-backed phases. The first HTTP slice uses local files only. Tencent Cloud COS integration is intentionally deferred because it needs service configuration for credentials, region, bucket, prefixes, tenant isolation, and operational policy.

## Goal

Expose the existing in-process answer-sheet recognition API over HTTP while keeping the business logic inside `fusion-api` and the runtime crates. This phase provides a service boundary that application developers can call during integration tests and local deployments.

## Non-goals

This phase does not implement:

- COS, OSS, S3, or other object-storage adapters.
- Multipart file upload.
- Remote URL ingestion.
- Authentication or authorization.
- Database persistence.
- Async job queues or background workers.
- OCR model download or automatic model provisioning.
- Any call to `franken_ocr::dist::pull`.
- Mutation of `FOCR_*` environment variables.

## Recommended architecture

Add a new workspace service package named `vision-service` under `services/`.

```text
application client
  |
  | HTTP JSON
  v
vision-service
  | parses transport JSON
  | maps route to service call
  v
fusion-api::service::AnswerSheetApiService::local_files()
  | validates API request and local file refs
  v
exam-runtime / answer-sheet-engine / omr-engine
```

`vision-service` is a service deployment shell only. It must not duplicate OMR, OCR, template, or answer-sheet recognition logic. It should depend on `fusion-api` with the `service` feature and reuse the public v1 DTOs.

The implementation should follow the structure of the user's reference service at `/Volumes/wdata/mountainsea-lab/mountquant/services/hmds-server` where applicable. The relevant patterns are:

- `main.rs` is a thin `#[tokio::main]` entry point that calls `server::run_server`.
- `server.rs` owns `run_server`, `build_routes`, and route-group functions.
- `server/handlers.rs` and handler submodules own HTTP handlers.
- `server/reqsp` owns transport request/response wrapper models when a route needs HTTP-specific shape conversion.
- `error.rs` owns the service-local error type and `IntoResponse` mapping.
- `config.rs` owns listen-address configuration.

EduFusion should borrow this shape, not its database/model/runtime-specific code. The Phase 1.10 service should stay much smaller because it has no database, global model manager, background sync runtime, or external exchange clients.

For request and response model encapsulation, Phase 1.10 should use a layered approach. `fusion-api` should own only public, stable, cross-business DTOs and errors. Business-facing HTTP request parameters can change with application requirements, so `vision-service::server::reqsp` should own route-specific request and response wrapper models. Each wrapper must explicitly convert into the stable `fusion-api` request DTO or call shape before invoking `AnswerSheetApiService`. This keeps the public API reusable while allowing the HTTP business contract to evolve independently.

## Service and crate boundaries

### Proposed `vision-service` file layout

```text
services/vision-service/
├── Cargo.toml
├── src/
│   ├── main.rs              # thin tokio entry point
│   ├── lib.rs               # exports config, error, server
│   ├── config.rs            # listen address only in Phase 1.10
│   ├── error.rs             # HTTP transport error and IntoResponse
│   └── server/
│       ├── mod.rs           # run_server, build_routes, route groups
│       ├── handlers.rs      # healthz and answer-sheet recognition handlers
│       └── reqsp.rs         # route-specific HTTP request/response wrappers and conversions
└── tests/
    └── http_routes.rs       # axum route integration tests
```

This mirrors the reference service's separation between bootstrap, route construction, handlers, config, and transport errors while avoiding unused submodules until they are needed.

### `services/vision-service`

Responsibilities:

- Start an HTTP server.
- Register routes.
- Deserialize request JSON into route-specific `server::reqsp` request wrappers.
- Convert HTTP wrappers into stable `fusion-api` DTOs or service call shapes.
- Call `AnswerSheetApiService::local_files()`.
- Serialize route-specific or public envelope responses back to JSON.
- Map malformed transport input to an HTTP-level error.

It may depend on HTTP/runtime crates such as `axum`, `tokio`, `tower`, `http`, and `serde_json`.

### `fusion-api`

Responsibilities remain unchanged:

- Own public, stable, cross-business DTOs.
- Own stable API error codes.
- Own public request validation.
- Own local-file service adapter.
- Map runtime results into public JSON envelopes.

It should not absorb every application-specific HTTP parameter. If an HTTP field exists only because of a current business workflow, that field belongs in `vision-service::server::reqsp` and should be converted into the public DTO or service call explicitly.

No HTTP framework dependency should be added to `fusion-api` in this phase.

### Runtime crates

`exam-runtime`, `answer-sheet-engine`, `omr-engine`, and `ocr-runtime` should not know HTTP exists.

## HTTP endpoints

### `GET /healthz`

Returns a small JSON health response.

Example response:

```json
{
  "status": "ok",
  "service": "vision-service"
}
```

Expected HTTP status: `200 OK`.

### `POST /v1/answer-sheets:recognize`

Consumes a Phase 1.10 HTTP recognition request wrapper and returns a recognition response envelope. For the first local-file slice, the wrapper can be intentionally close to the existing public DTO, but it remains owned by `vision-service::server::reqsp` so later business-specific parameters do not have to be pushed into `fusion-api`.

Example Phase 1.10 HTTP request wrapper:

```json
{
  "request_id": "req-001",
  "template_ref": "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
  "image_ref": "fixtures/answer-sheets/real-samples/images/real-answer-sheet.png",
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

The wrapper intentionally omits `api_version` from the external HTTP body because the URL already carries `/v1`. `vision-service::server::reqsp::RecognizeAnswerSheetHttpRequest` should convert this into `fusion_api::answer_sheet::RecognizeAnswerSheetApiRequest` by setting `api_version` to `ApiVersion::V1`.

Equivalent public DTO after conversion:

```json
{
  "api_version": "v1",
  "request_id": "req-001",
  "template_ref": "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
  "image_ref": "fixtures/answer-sheets/real-samples/images/real-answer-sheet.png",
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

Example response shape:

```json
{
  "api_version": "v1",
  "request_id": "req-001",
  "status": "succeeded",
  "result": {
    "recognition_status": "succeeded",
    "template_id": "...",
    "image": {
      "source": "...",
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

The exact recognition `result` fields are produced by the existing runtime mapping. The HTTP layer may wrap or adapt the outer transport shape when needed, but it must not reinterpret OMR/OCR recognition semantics.

## HTTP status mapping

| Case | HTTP status | Body |
| --- | --- | --- |
| `GET /healthz` succeeds | `200` | health JSON |
| Request JSON is syntactically invalid | `400` | transport error JSON |
| Request JSON violates `serde(deny_unknown_fields)` | `400` | transport error JSON |
| API validation fails, such as empty `request_id` | `200` | existing `RecognizeAnswerSheetApiEnvelope` with `status: failed` |
| Local file does not exist | `200` | existing `RecognizeAnswerSheetApiEnvelope` with `status: failed` |
| Runtime recognition fails | `200` | existing `RecognizeAnswerSheetApiEnvelope` with `status: failed` |
| Unexpected server failure outside the recognition envelope | `500` | transport error JSON |

The distinction is intentional. Malformed HTTP input is a transport failure. A valid API request that cannot be recognized is an API-level failed recognition envelope.

## CLI behavior

The binary should accept a listen address.

Recommended command:

```bash
cargo run -p vision-service -- --listen 127.0.0.1:3000
```

Default listen address may be `127.0.0.1:3000`.

No config file is required in Phase 1.10. This keeps COS-specific configuration out of the first HTTP slice.

## Future COS adapter direction

Phase 1.11 can extend the storage model after config design is approved.

Recommended future request model:

```json
{
  "kind": "cos_object",
  "bucket": "edu-answer-sheet",
  "region": "ap-guangzhou",
  "key": "tenant-a/exam-001/sheet-001.png",
  "sha256": "optional"
}
```

The HTTP service should not implement this now. If the current string `template_ref` and `image_ref` are later replaced or extended, the change should happen through versioned DTO design rather than ad-hoc parsing in `vision-service`.

## Testing strategy

Phase 1.10 should be implemented test-first.

Required tests:

1. `GET /healthz` returns `200` and `status: ok`.
2. `POST /v1/answer-sheets:recognize` accepts the Phase 1.10 local-file HTTP request wrapper and returns the expected recognition envelope.
3. Malformed JSON returns HTTP `400`.
4. Unknown request fields return HTTP `400` because DTOs deny unknown fields.
5. Valid JSON with invalid API content returns HTTP `200` and an API failure envelope.
6. Missing local files return HTTP `200` and the existing API error code from `fusion-api`.

Verification commands should include:

```bash
rtk cargo fmt --check
rtk cargo test -p vision-service --locked
rtk cargo test --workspace --locked
git diff --check
```

If dependency downloads are required because `axum` or `tokio` are new, the lockfile update is expected and should be reviewed as part of the implementation commit.

## Acceptance criteria

Phase 1.10 is complete when:

- `vision-service` is a workspace member.
- `GET /healthz` works.
- `POST /v1/answer-sheets:recognize` works with local files.
- The HTTP route uses `vision-service::server::reqsp` wrappers and explicitly converts to reusable `fusion-api` DTOs or service call shapes before invoking `AnswerSheetApiService::local_files()`.
- No COS, upload, auth, database, queue, or OCR model download behavior is added.
- Targeted `vision-service` tests pass.
- Default workspace tests pass.
- Formatting and diff checks pass.
- The final commit leaves only the pre-existing untracked `.codegraph/` ignored by this task.
