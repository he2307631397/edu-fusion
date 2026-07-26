# vision-service

`vision-service` is the HTTP service deployment entry point for EduFusion vision capabilities.
It lives under `services/` because service bootstrap, routing, configuration, and deployment artifacts are process code, not reusable foundational crate functionality.

## Architecture boundary

This follows `docs/00-overview/architecture-design.md`:

- `crates/` contains reusable foundational modules.
- `fusion-api` owns public HTTP/gRPC API contracts, stable request/response DTOs, error codes, endpoint constants, and in-process service adapters.
- `services/vision-service` owns service process bootstrap, HTTP router construction, handler wiring, transport-local request wrappers when needed, runtime configuration, COS adapter wiring, and Docker deployment artifacts.
- Runtime crates such as `exam-runtime`, `answer-sheet-engine`, `omr-engine`, and `ocr-runtime` do not know HTTP exists.

## HTTP scope

The service exposes existing local-file answer-sheet recognition through a minimal HTTP service.

```text
GET  /healthz
POST /v1/answer-sheets:recognize
```

The recognition path uses `fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH` instead of duplicating the path string.
Phase 1.11 keeps the route behavior local-file-only. It adds deployable configuration and COS infrastructure, but does not add public remote URL ingestion or multipart upload routes.

## Runtime configuration

Start the service with built-in defaults:

```bash
cargo run -p vision-service --locked
```

Start with a TOML config file:

```bash
cargo run -p vision-service --locked -- --config services/vision-service/config/vision-service.example.toml
```

You can also set `EDUFUSION_VISION_CONFIG` to a TOML path. CLI `--config` wins over `EDUFUSION_VISION_CONFIG`, and CLI `--listen` wins over both TOML and defaults.

```bash
EDUFUSION_VISION_CONFIG=services/vision-service/config/vision-service.example.toml \
  cargo run -p vision-service --locked -- --listen 127.0.0.1:3001
```

The service config is strict TOML. Unknown fields fail startup.

```toml
[http]
listen = "0.0.0.0:3000"

[cos]
enabled = false
region = "ap-guangzhou"
bucket = "edufusion-prod-1234567890"
input_prefix = "vision/input/"
temp_dir = "/tmp/edufusion/vision-service"
timeout_secs = 30
use_https = true

[models.ocr]
dirs = ["/models/ocr"]
manifest_path = "/models/ocr/manifest.json"
require_sha256 = true
use_platform_defaults = true
use_upstream_cache_fallback = false
```

## COS secrets

COS credentials are env-only and are never stored in TOML:

```bash
EDUFUSION_COS_SECRET_ID=
EDUFUSION_COS_SECRET_KEY=
```

When `[cos].enabled = true`, startup validates that both environment variables are present and non-empty before binding the HTTP server. Region, bucket, prefix, temp directory, timeout, HTTPS, and optional domain remain non-secret TOML settings.

The service-local `vision_service::cos` adapter supports object existence checks and object downloads for deployment integration. Current public HTTP routes still only accept local files.

## OCR model deployment

`[models.ocr]` maps to `ocr-runtime` Franken model deployment configuration behind the existing non-default `franken-ocr` feature boundary. Default workspace builds keep this feature off so OCR integration cannot globally enable heavier image decoding features for unrelated crates. The provided Dockerfile opts in with `--features franken-ocr` for the deployable service image. Model download remains operator-owned and external.

EduFusion runtime does not call `franken_ocr::dist::pull`, does not download OCR models during startup, health checks, status checks, or requests, and does not mutate `FOCR_*` environment variables.

For Docker Compose, mount OCR models read-only at `/models/ocr:ro`.

## Docker Compose

From the service directory:

```bash
cd services/vision-service
cp .env.example .env
# Fill EDUFUSION_COS_SECRET_ID and EDUFUSION_COS_SECRET_KEY only if COS is enabled.
docker compose up --build
```

The real `.env` file stays uncommitted and is ignored by `services/vision-service/.gitignore`.
The Compose baseline mounts:

- `./config/vision-service.example.toml` to `/etc/edufusion/vision-service.toml:ro`.
- `${EDUFUSION_OCR_MODEL_DIR:-./models/ocr}` to `/models/ocr:ro`.
- `vision-service-tmp` to `/tmp/edufusion/vision-service`.

## Recommended layout

```text
services/vision-service/
├── Cargo.toml
├── Dockerfile
├── docker-compose.yml
├── .env.example
├── .gitignore
├── config/
│   └── vision-service.example.toml
├── src/
│   ├── main.rs              # thin tokio entry point
│   ├── lib.rs               # exports config, cos, error, server
│   ├── config.rs            # strict TOML config, CLI/env precedence, OCR mapping
│   ├── cos.rs               # service-local Tencent COS adapter and env secret source
│   ├── error.rs             # HTTP transport error and IntoResponse mapping
│   └── server/
│       ├── mod.rs           # run_server, build_routes, route groups
│       ├── handlers.rs      # healthz and answer-sheet recognition handlers
│       └── reqsp.rs         # service-local HTTP request/response wrappers
└── tests/
    ├── config_file.rs
    ├── cos_adapter.rs
    ├── docker_artifacts.rs
    ├── http_routes.rs
    ├── ocr_model_config.rs
    └── reqsp_conversion.rs
```

## DTO ownership rule

`fusion-api` owns only stable public contracts. A route-specific wrapper belongs in `vision_service::server::reqsp` only when the HTTP service needs a transport or deployment-specific shape. That wrapper must explicitly convert into stable `fusion-api` DTOs or service calls before invoking reusable EduFusion services.

Do not add HTTP framework dependencies to `fusion-api` for service deployment concerns.

## Non-goals

Phase 1.11 must not implement COS upload from user requests, multipart upload, public remote URL ingestion, authentication, database persistence, async queues, startup or request-time OCR model download, `franken_ocr::dist::pull`, `FOCR_*` environment mutation, or public `fusion-api` DTO changes.
