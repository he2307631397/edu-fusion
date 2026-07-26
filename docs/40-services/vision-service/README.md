# vision-service

`vision-service` is the HTTP service deployment entry point for EduFusion vision capabilities.
It lives under `services/` because service bootstrap, routing, and listen configuration are deployment code, not reusable foundational crate functionality.

## Architecture boundary

This follows `docs/00-overview/architecture-design.md`:

- `crates/` contains reusable foundational modules.
- `fusion-api` owns public HTTP/gRPC API contracts, stable request/response DTOs, error codes, endpoint constants, and in-process service adapters.
- `services/vision-service` owns service process bootstrap, HTTP router construction, handler wiring, transport-local request wrappers when needed, and listen-address configuration.
- Runtime crates such as `exam-runtime`, `answer-sheet-engine`, `omr-engine`, and `ocr-runtime` do not know HTTP exists.

## Phase 1.10 scope

Phase 1.10 exposes existing local-file answer-sheet recognition through a minimal HTTP service.

```text
GET  /healthz
POST /v1/answer-sheets:recognize
```

The recognition path should use `fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH` instead of duplicating the path string.

## Recommended layout

```text
services/vision-service/
├── Cargo.toml
├── src/
│   ├── main.rs              # thin tokio entry point
│   ├── lib.rs               # exports config, error, server
│   ├── config.rs            # listen address only in Phase 1.10
│   ├── error.rs             # HTTP transport error and IntoResponse mapping
│   └── server/
│       ├── mod.rs           # run_server, build_routes, route groups
│       ├── handlers.rs      # healthz and answer-sheet recognition handlers
│       └── reqsp.rs         # service-local HTTP request/response wrappers
└── tests/
    └── http_routes.rs       # axum route tests
```

## DTO ownership rule

`fusion-api` owns only stable public contracts. A route-specific wrapper belongs in `vision_service::server::reqsp` only when the HTTP service needs a transport or deployment-specific shape. That wrapper must explicitly convert into stable `fusion-api` DTOs or service calls before invoking reusable EduFusion services.

Do not add HTTP framework dependencies to `fusion-api` in this phase.

## Deferred behavior

Phase 1.10 must not implement COS/object storage, multipart upload, remote URL ingestion, authentication, database persistence, async queues, model download, `franken_ocr::dist::pull`, or `FOCR_*` environment mutation.
