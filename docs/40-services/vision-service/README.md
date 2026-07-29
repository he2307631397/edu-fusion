# vision-service

`vision-service` is the HTTP service deployment entry point for EduFusion vision capabilities.
It lives under `services/` because service bootstrap, routing, configuration, and deployment artifacts are process code, not reusable foundational crate functionality.

## Architecture boundary

This follows `docs/00-overview/architecture-design.md`:

- `crates/` contains reusable foundational modules.
- `fusion-api` owns public HTTP/gRPC API contracts, stable request/response DTOs, error codes, endpoint constants, and in-process service adapters.
- `services/vision-service` owns service process bootstrap, HTTP router construction, handler wiring, transport-local request wrappers when needed, runtime configuration, COS adapter wiring, and Docker deployment artifacts.
- Runtime crates such as `exam-runtime`, `answer-sheet-engine`, `omr-engine`, and `ocr-runtime` do not know HTTP exists.
- Batch region recognition service code stays under `services/vision-service` until a reusable boundary is intentionally designed.

## HTTP scope

The service exposes health checks, local-file answer-sheet recognition, and service-local batch region recognition through a minimal HTTP service.

```text
GET  /healthz
POST /v1/answer-sheets:recognize
POST /v1/answer-sheet-regions:recognize
```

The local-file recognition path uses `fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH` instead of duplicating the path string.
The batch region recognition path is service-local because its request uses COS object keys, crop archives, and deployment-specific recognition configuration.
Phase 1.12 does not add public remote URL ingestion, multipart upload routes, authentication, database persistence, or async queues.

## Runtime configuration

Start the service with built-in defaults:

```bash
cargo run -p vision-service --locked
```

Start with a TOML config file:

```bash
cargo run -p vision-service --locked -- --config services/vision-service/config/vision-service.example.toml
```

### Local real OCR startup

For local debugging with real Franken OCR, prefer a release build. Debug builds can make the CPU-only model warmup look stuck.

Use the local dev TOML explicitly so the run uses your COS, OCR model, and region-recognition settings:

```bash
RUST_LOG=vision_service=info \
FOCR_TIMING=1 \
FOCR_THREADS=8 \
FOCR_MMAP=1 \
cargo run --release -p vision-service --locked -- \
  --config services/vision-service/config/vision-service.toml
```

If the local dev TOML enables COS and you keep local COS secrets in `services/vision-service/.env`, opt in to release `.env` loading explicitly. `EDUFUSION_VISION_LOAD_DOTENV=1` only controls local release dotenv loading; it does not enable COS. COS is still enabled by `[cos].enabled = true` in the TOML:

```bash
EDUFUSION_VISION_LOAD_DOTENV=1 \
RUST_LOG=vision_service=info \
FOCR_TIMING=1 \
FOCR_THREADS=8 \
FOCR_MMAP=1 \
cargo run --release -p vision-service --locked -- \
  --config services/vision-service/config/vision-service.toml
```

`FOCR_TIMING=1` prints Franken OCR stage timings so startup can distinguish model load, vision, and decode costs. `FOCR_THREADS=8` gives Franken OCR a fixed local CPU budget. `FOCR_MMAP=1` is only for trusted, immutable local model files; omit it if the model path can be modified while the service is running.

The binary discovers `services/vision-service/config/vision-service.toml` automatically from common repo and binary roots, but the explicit `--config` form is preferred for repeatable local debugging. Debug builds attempt to load `services/vision-service/.env` for local development convenience. Release builds only load that `.env` when `EDUFUSION_VISION_LOAD_DOTENV=1` is set. Keep the real `.env` and `config/vision-service.toml` uncommitted. Production and release deployments must inject secrets through the environment and should not depend on local `.env` loading.

After the log reaches `vision-service listening`, verify the HTTP interface:

```bash
curl --noproxy '*' -sS http://127.0.0.1:3000/healthz
curl --noproxy '*' -sS http://127.0.0.1:3000/readyz
```

If startup remains at `starting local Franken OCR startup warmup`, keep waiting until the configured warmup timeout or inspect the `FOCR_TIMING=1` stage output. The service intentionally builds the router and completes OCR warmup before binding the HTTP listener, so an open port should now mean the HTTP server is actually serving.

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
# COS is enabled from TOML, not from a startup environment variable.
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

[region_recognition]
# Keep false unless [cos].enabled = true and COS secrets are set in the environment.
enabled = false
max_sheets_per_request = 50
max_regions_per_sheet = 100
max_source_image_bytes_in_memory = 10485760
max_batch_bytes_in_memory = 104857600
max_concurrent_sheets = 4
temp_dir = "/tmp/edufusion/vision-service/regions"
archive_prefix = "vision/region-archive"
rule_registry_path = "services/vision-service/config/region-rules.example.json"
allow_request_rules = true
prefer_request_rules = true
```

## COS secrets

COS credentials are env-only and are never stored in TOML:

Set the following process environment variable names with operator-managed secret values before enabling COS:

- `EDUFUSION_COS_SECRET_ID`
- `EDUFUSION_COS_SECRET_KEY`

COS is not enabled by a startup command variable. The switch is `[cos].enabled` in the mounted TOML config. When `[cos].enabled = true`, startup validates that both environment variables are present and non-empty before binding the HTTP server. Region, bucket, prefix, temp directory, timeout, HTTPS, and optional domain remain non-secret TOML settings.

Batch region recognition reads source sheets from COS. If `[region_recognition].enabled = true`, `[cos].enabled` must also be true. For a deployment with COS, edit `config/vision-service.prod.toml` first, then start with the same Compose command. Compose reads `/opt/edufusion/vision-service/.env` automatically from the deployment root:

```bash
cd /opt/edufusion/vision-service
docker compose -f docker-compose.prod.yml up -d
```

The service-local `vision_service::cos` adapter supports object existence checks, object downloads, and crop archive uploads for deployment integration. Public request and response bodies never contain COS credentials.


## Batch answer-sheet region recognition

Phase 1.12 adds a business-facing batch region recognition endpoint:

```text
POST /v1/answer-sheet-regions:recognize
```

The endpoint accepts one batch for one answer-sheet template. The top-level `template_id` identifies that template version for all sheets in the request. Each `sheets[]` entry carries the caller-owned `sheet_id`, optional `business_id`, a COS object key in `oss_key`, and the regions that should be recognized on that sheet. `oss_key` is an object key only, not a URL, file path, upload payload, or credential container.

Request rules are supplied in `recognition_rules` and keyed by `region_type`. By default the service allows request rules and prefers them over the configured registry. If a request omits a rule, the service falls back to the registry for the same `template_id` and `region_type`. If neither source has a rule, that region fails with `missing_rule` while the sheet and batch preserve stable ordering and may still partially succeed.

The service reads source sheet images from COS, crops each requested rectangle, uploads each successful crop archive as PNG, then invokes the appropriate OCR or OMR recognizer. Crop archive keys have this deterministic shape:

```text
{archive_prefix}/{request_id}/{template_id}/{sheet_id}/{region_id}.png
```

A compact request example is stored at `services/vision-service/examples/region-recognition-request.json`. It uses fake IDs and fake object keys only.

Example partial-success response shape:

```json
{
  "request_id": "req-region-demo-001",
  "template_id": "template-demo-v1",
  "status": "partial_succeeded",
  "sheets": [
    {
      "sheet_id": "sheet-001",
      "business_id": "exam-room-7-seat-12",
      "status": "partial_succeeded",
      "regions": [
        {
          "region_id": "student_name",
          "region_type": "student_name",
          "method": "ocr",
          "status": "succeeded",
          "rule_source": "request",
          "archive": {
            "artifact_type": "crop_png",
            "oss_key": "vision/region-archive/req-region-demo-001/template-demo-v1/sheet-001/student_name.png"
          },
          "ocr": {
            "text": "张三",
            "confidence": 0.92
          }
        },
        {
          "region_id": "essay_missing_rule",
          "region_type": "essay",
          "method": "ocr",
          "status": "failed",
          "error": {
            "code": "missing_rule",
            "message": "missing recognition rule for template_id 'template-demo-v1' region_type 'essay'"
          }
        }
      ]
    }
  ]
}
```

Memory-related configuration knobs are under `[region_recognition]`: `max_sheets_per_request`, `max_regions_per_sheet`, `max_source_image_bytes_in_memory`, `max_batch_bytes_in_memory`, `max_concurrent_sheets`, `temp_dir`, `archive_prefix`, `rule_registry_path`, `allow_request_rules`, and `prefer_request_rules`. These are operational limits and paths only. They do not include COS credentials and they do not trigger model downloads.

## OCR model deployment

`[models.ocr]` maps to `ocr-runtime` Franken model deployment configuration behind the existing non-default `franken-ocr` feature boundary. Default workspace builds keep this feature off so OCR integration cannot globally enable heavier image decoding features for unrelated crates. The provided Dockerfile opts in with `--features franken-ocr` for the deployable service image. Model download remains operator-owned and external.

EduFusion runtime does not call upstream model-pull APIs, does not download OCR models during startup, health checks, status checks, or requests, and does not mutate `FOCR_*` environment variables.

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

### Cloud server Franken OCR deployment

`vision-service` Docker builds enable the `franken-ocr` feature and therefore need both source-time Franken dependencies and runtime OCR model files. The current Cargo manifests use local path dependencies, so a cloud server checkout that builds locally must keep the related repositories beside `edu-fusion`:

```text
/opt/edufusion-src/
├── edu-fusion/
├── franken_ocr/
├── frankentorch/
├── frankensqlite/
└── asupersync/
```

This layout satisfies the paths used by the manifests:

```toml
# edu-fusion/crates/ocr-runtime/Cargo.toml
franken_ocr = { path = "../../../franken_ocr", optional = true, default-features = false }

# franken_ocr/Cargo.toml
ft-kernel-cpu = { path = "../frankentorch/crates/ft-kernel-cpu" }
ft-core = { path = "../frankentorch/crates/ft-core" }

# franken_ocr/Cargo.toml
fsqlite = { path = "../frankensqlite/crates/fsqlite" }
fsqlite-types = { path = "../frankensqlite/crates/fsqlite-types" }

# edu-fusion/Cargo.toml
[patch.crates-io]
asupersync = { path = "../asupersync" }
```

For an Ubuntu server, keep deployment files and mounted resources under one deployment root. This avoids mixing source checkout, Compose state, model artifacts, and temporary files:

```text
/opt/edufusion/vision-service/
├── docker-compose.prod.yml
├── .env
├── config/
│   └── vision-service.prod.toml
└── data/
    ├── models/ocr/
    └── tmp/
```

Create the layout:

```bash
sudo mkdir -p /opt/edufusion/vision-service/config
sudo mkdir -p /opt/edufusion/vision-service/data/models/ocr
sudo mkdir -p /opt/edufusion/vision-service/data/tmp
sudo chown -R "$USER:$USER" /opt/edufusion/vision-service
```

Copy the production Compose file into the deployment root, then create a production TOML from the checked-in example:

```bash
cp services/vision-service/docker-compose.prod.yml /opt/edufusion/vision-service/docker-compose.prod.yml
cp services/vision-service/config/vision-service.example.toml /opt/edufusion/vision-service/config/vision-service.prod.toml
```

The repository root `deploy/` directory is intentionally ignored by git. Use it only for local/server-specific deployment copies, secrets, models, and runtime data.

Place the OCR manifest and model artifacts in `/opt/edufusion/vision-service/data/models/ocr`. With the example config, the host directory should provide the files expected under the container path `/models/ocr`, including `manifest.json` and the `.focrq` file referenced by that manifest. Production startup does not download Franken OCR models automatically.

Franken OCR itself also has an upstream default cache fallback, normally `~/.cache/franken_ocr/models` for the user running the process. EduFusion can include that fallback when `[models.ocr].use_upstream_cache_fallback = true`, but the production example disables it. For server deployments, prefer the explicit deployment-root model directory above so model files are independent of the login user and are visible to Docker Compose.

Create `/opt/edufusion/vision-service/.env`:

```env
EDUFUSION_VISION_SERVICE_IMAGE=dcm4chee/edufusion:tagname
EDUFUSION_VISION_CONFIG_FILE=/opt/edufusion/vision-service/config/vision-service.prod.toml
EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/vision-service/data/models/ocr
EDUFUSION_VISION_TMP_DIR=/opt/edufusion/vision-service/data/tmp
```

Only set COS secrets if `[cos].enabled = true` in the mounted TOML config:

```env
EDUFUSION_COS_SECRET_ID=...
EDUFUSION_COS_SECRET_KEY=...
```

In `config/vision-service.prod.toml`, keep OCR paths as container paths because Compose mounts the host model directory to `/models/ocr`:

```toml
[models.ocr]
dirs = ["/models/ocr"]
manifest_path = "/models/ocr/manifest.json"
require_sha256 = true
use_platform_defaults = true
use_upstream_cache_fallback = false
```

Then run from the deployment root:

```bash
cd /opt/edufusion/vision-service
docker compose -f docker-compose.prod.yml config
docker compose -f docker-compose.prod.yml pull
docker compose -f docker-compose.prod.yml up -d
docker compose -f docker-compose.prod.yml logs -f vision-service
```

After logs show the listener is ready, verify the service:

```bash
curl --noproxy '*' -sS http://127.0.0.1:3000/healthz
curl --noproxy '*' -sS http://127.0.0.1:3000/readyz
```

The repository root `.dockerignore` excludes `target/`, `.git`, and `services/vision-service/.env` from Docker build context. Keep it in place on hosts that build images. Without the `target/` exclusion, prior local Rust builds can make the build context tens of gigabytes and may fail with Docker `no space left on device` errors.

If Docker build fails with a missing `franken_ocr` or `asupersync` path, first check the sibling checkout layout above. If startup fails with a missing or invalid OCR model, check that `EDUFUSION_OCR_MODEL_DIR` points to the deployment-root host model directory and that `manifest.json` matches the mounted `.focrq` artifact.

### Local build and Docker Hub push

When the cloud server has limited disk space, build the image on a local machine or CI runner and push it to Docker Hub. The server can then pull the prebuilt image and avoid Rust compilation on the server.

Authenticate with Docker Hub outside the repository. Do not commit Docker Hub credentials, `.env`, or model files:

```bash
docker login
```

Or use a Docker Hub access token through stdin:

```bash
echo "$DOCKERHUB_TOKEN" | docker login -u "$DOCKERHUB_USERNAME" --password-stdin
```

From the repository root, build for a typical Ubuntu x86_64 server and push to the existing Docker Hub repository:

```bash
scripts/docker-build-push-vision-service.sh --push dcm4chee/edufusion:tagname
```

The script defaults to `--platform linux/amd64`, which is the right target for most Ubuntu cloud servers. This matters when building on Apple Silicon macOS, because a native Mac build would otherwise produce an arm64 image that may not run on an amd64 Ubuntu server. Override the platform only when the server architecture is different:

```bash
scripts/docker-build-push-vision-service.sh --platform linux/arm64 --push dcm4chee/edufusion:tagname
```

The script expects the same local sibling checkout layout documented above:

```text
<workspace-parent>/
├── edu-fusion/
├── franken_ocr/
├── frankentorch/
├── frankensqlite/
└── asupersync/
```

The Docker Hub repository used by this deployment flow is `dcm4chee/edufusion`. Keep the repository name and image tag in documentation or `.env`, but never commit Docker Hub access tokens. Use either `docker login` interactively or token login through stdin as shown above.

On the server, use `docker-compose.prod.yml` from the deployment root so Compose pulls the image instead of building locally. Set the image and mounted resource paths in `/opt/edufusion/vision-service/.env`:

```env
EDUFUSION_VISION_SERVICE_IMAGE=dcm4chee/edufusion:tagname
EDUFUSION_VISION_CONFIG_FILE=/opt/edufusion/vision-service/config/vision-service.prod.toml
EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/vision-service/data/models/ocr
EDUFUSION_VISION_TMP_DIR=/opt/edufusion/vision-service/data/tmp
```

Then run:

```bash
cd /opt/edufusion/vision-service
docker compose -f docker-compose.prod.yml pull
docker compose -f docker-compose.prod.yml up -d
docker compose -f docker-compose.prod.yml logs -f vision-service
```

Verify:

```bash
curl --noproxy '*' -sS http://127.0.0.1:3000/healthz
curl --noproxy '*' -sS http://127.0.0.1:3000/readyz
```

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
├── examples/
│   └── region-recognition-request.json
├── src/
│   ├── main.rs              # thin tokio entry point
│   ├── lib.rs               # exports config, cos, error, server
│   ├── config.rs            # strict TOML config, CLI/env precedence, OCR mapping
│   ├── cos.rs               # service-local Tencent COS adapter and env secret source
│   ├── error.rs             # HTTP transport error and IntoResponse mapping
│   ├── region_api.rs        # strict batch region request DTOs and validation
│   ├── region_image.rs      # image decode, crop, and PNG helpers
│   ├── region_recognition.rs # batch region orchestrator and response DTOs
│   ├── region_rules.rs      # template/region rule registry and fallback resolver
│   └── server/
│       ├── mod.rs           # run_server, build_routes, route groups
│       ├── handlers.rs      # healthz and recognition handlers
│       └── reqsp.rs         # service-local HTTP request/response wrappers
└── tests/
    ├── config_file.rs
    ├── cos_adapter.rs
    ├── docker_artifacts.rs
    ├── http_routes.rs
    ├── ocr_model_config.rs
    ├── region_api_contract.rs
    ├── region_http.rs
    ├── region_image.rs
    ├── region_recognition.rs
    ├── region_rules.rs
    └── reqsp_conversion.rs
```

## DTO ownership rule

`fusion-api` owns only stable public contracts. A route-specific wrapper belongs in `vision_service::server::reqsp` only when the HTTP service needs a transport or deployment-specific shape. That wrapper must explicitly convert into stable `fusion-api` DTOs or service calls before invoking reusable EduFusion services.

Do not add HTTP framework dependencies to `fusion-api` for service deployment concerns.

## Non-goals

Phase 1.12 must not implement multipart upload, public remote URL ingestion, authentication, database persistence, async queues, startup or request-time OCR model download, upstream model-pull API calls, `FOCR_*` environment mutation, or new public `fusion-api` DTO changes for the service-local batch region route. COS credentials stay env-only and never appear in request DTOs, response DTOs, TOML examples, logs, or committed fixtures.
