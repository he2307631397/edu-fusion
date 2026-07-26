# Phase 1.11 COS, Configuration, and Docker Deployment Design

## Purpose

Phase 1.10 created `services/vision-service` as a minimal HTTP service with local-file-only answer-sheet recognition. Phase 1.11 should make the service deployable in local, server, and Docker environments by adding a file-based runtime configuration system, Tencent COS client integration, OCR model directory configuration, and a docker-compose baseline.

This phase should integrate COS carefully without turning the recognition API into a broad remote-ingestion platform. It should establish the service-local infrastructure needed for COS-backed inputs and deployment, while preserving stable public DTO boundaries and the existing OCR model management rule that operators provision models outside EduFusion runtime paths.

## Current-state audit

Files and docs inspected before this design:

- `services/vision-service/src/config.rs`: currently parses only `--listen` and defaults to `127.0.0.1:3000`.
- `docs/40-services/vision-service/README.md`: Phase 1.10 documents service-local routing/config ownership and defers COS, upload, auth, DB, queues, and model download.
- `crates/ocr-runtime/src/models.rs`: existing OCR model deployment configuration supports explicit roots, `EDUFUSION_OCR_MODEL_DIR`, bundle roots, platform defaults, upstream cache fallback, manifest path, and SHA-256 policy.
- `docs/superpowers/specs/2026-07-26-ocr-model-deployment-config-design.md`: approved OCR model deployment policy that service config should reuse instead of replacing.
- `docs.rs` for `cos-rust-sdk`:
  - crate overview shows `Config::new(secret_id, secret_key, region, bucket)`, `CosClient::new`, and `ObjectClient::new`.
  - `cos_rust_sdk::config::Config` exposes `with_timeout`, `with_https`, `with_domain`, and `validate`.
  - `cos_rust_sdk::object::ObjectClient` exposes `get_object`, `get_object_to_file`, `put_object`, `put_object_from_file`, `head_object`, and `object_exists`.

## Goals

1. Add a production runtime TOML configuration file for `vision-service`.
2. Keep COS long-lived credentials out of config files and Git.
3. Configure COS region, bucket, prefixes, timeout, and HTTPS through the TOML file.
4. Read COS credentials only from environment variables.
5. Add a service-local COS abstraction around `cos-rust-sdk` object-read operations.
6. Add OCR model directory configuration to the same service config file and map it into existing `ocr-runtime` deployment semantics.
7. Add Docker and docker-compose deployment design with config, secret injection, model volume, and temp volume.
8. Keep Phase 1.10 local-file recognition behavior working.

## Non-goals

Phase 1.11 must not implement or introduce:

1. Multipart HTTP upload.
2. COS object upload from user requests.
3. Public remote URL ingestion.
4. Authentication or authorization.
5. Database persistence.
6. Async job queues.
7. Business workflow state.
8. Model download during startup, health checks, status checks, or request handling.
9. Calls to `franken_ocr::dist::pull` from `vision-service` runtime paths.
10. Mutation of `FOCR_*` environment variables.
11. Long-lived Tencent Cloud credentials in committed config files, sample config values, logs, error JSON, or panic messages.
12. Public `fusion-api` DTO changes unless the later implementation plan proves a DTO extension is needed and keeps backward compatibility.

## Recommended approach

Use a file-config-driven service shell with an env-only secret provider and a service-local COS adapter.

Rejected alternatives:

| Approach | Decision | Reason |
| --- | --- | --- |
| Only add config files and defer all COS code | Rejected | It would not satisfy the user request to integrate COS. |
| Add COS fields directly to stable recognition DTOs | Rejected | It would prematurely expand the public API and mix deployment storage concerns into stable cross-business DTOs. |
| Add service-local config, COS client wrapper, Docker baseline, and OCR model-dir mapping | Recommended | It integrates COS infrastructure and deployment without breaking public API boundaries or turning Phase 1.11 into upload/auth/queue work. |

## Runtime configuration file

The service should accept a TOML file with this shape:

```toml
[http]
listen = "0.0.0.0:3000"

[cos]
enabled = true
region = "ap-guangzhou"
bucket = "edufusion-prod-1234567890"
input_prefix = "vision/input/"
temp_dir = "/tmp/edufusion/vision-service"
timeout_secs = 30
use_https = true
# Optional. Leave absent for normal Tencent COS endpoint construction.
# domain = "cos.example.com"

[models.ocr]
dirs = ["/models/ocr"]
manifest_path = "/models/ocr/manifest.json"
require_sha256 = true
use_platform_defaults = true
use_upstream_cache_fallback = false
```

Defaults:

| Key | Default | Notes |
| --- | --- | --- |
| `http.listen` | `127.0.0.1:3000` for binary default, `0.0.0.0:3000` in Docker example | CLI `--listen` may override. |
| `cos.enabled` | `false` | COS client is not built when disabled. |
| `cos.region` | absent | Required when `cos.enabled = true`. |
| `cos.bucket` | absent | Required when `cos.enabled = true`. Must include app id when COS requires it, such as `bucket-1234567890`. |
| `cos.input_prefix` | empty string | Normalized to avoid leading slash and allow optional trailing slash. |
| `cos.temp_dir` | platform temp dir plus `edufusion/vision-service` | Must be writable when COS downloads are used. |
| `cos.timeout_secs` | `30` | Passed to `cos_rust_sdk::Config::with_timeout`. |
| `cos.use_https` | `true` | Passed to `cos_rust_sdk::Config::with_https`. |
| `cos.domain` | absent | Passed to `with_domain` only when present. |
| `models.ocr.dirs` | empty explicit root list | Preserves `EDUFUSION_OCR_MODEL_DIR` and existing fallbacks unless disabled. |
| `models.ocr.manifest_path` | absent | Passed to existing OCR model registry config when present. |
| `models.ocr.require_sha256` | `false` | Production sample sets it to `true`. |
| `models.ocr.use_platform_defaults` | `true` | Matches existing OCR deployment behavior. |
| `models.ocr.use_upstream_cache_fallback` | `true` for local binary default, `false` in Docker example | Docker/server deployments should avoid relying on developer cache paths. |

Unknown TOML fields should fail configuration loading. Missing required COS fields should fail only when `cos.enabled = true`.

## CLI and configuration precedence

`vision-service` should support:

```bash
vision-service --config /etc/edufusion/vision-service.toml
vision-service --listen 127.0.0.1:3000
vision-service --config ./vision-service.toml --listen 127.0.0.1:3001
```

Precedence:

1. Built-in defaults.
2. TOML file values.
3. CLI overrides such as `--listen`.
4. Environment variables only for secrets and existing OCR model-dir compatibility.

The implementation may also support `EDUFUSION_VISION_CONFIG` as a convenience default path override, but it must not be required for Docker.

## Secret handling

COS credentials must come only from environment variables:

```bash
EDUFUSION_COS_SECRET_ID=...
EDUFUSION_COS_SECRET_KEY=...
```

Rules:

1. The config file must not contain `secret_id`, `secret_key`, or token fields.
2. Example files must list env variable names, not real values.
3. `Debug` output for service config must not print secret values because it should not store them.
4. Startup errors may say a required env var is missing, but must not echo any value.
5. Docker Compose should reference environment variables or an uncommitted `.env`, not embed credentials.

## COS adapter boundary

Add COS integration under `services/vision-service`, not `fusion-api` and not `crates/`.

Conceptual modules:

```text
services/vision-service/src/
├── config.rs          # service config loading, validation, CLI precedence
├── cos.rs             # service-local COS config, secret source, object adapter
└── server/            # routes stay focused on HTTP wiring
```

The adapter should wrap only the COS operations needed for object input readiness:

- Build `cos_rust_sdk::Config` using env credentials plus TOML region/bucket/timeout/HTTPS/domain.
- Build `CosClient` and `ObjectClient`.
- Provide service-local operations equivalent to:
  - `object_exists(key)`
  - `get_object(key)` for small fixture/tests and future ingestion composition
  - `get_object_to_file(key, path)` for deterministic download-to-temp behavior
- Normalize configured prefix plus object key so callers cannot accidentally create keys with leading `/` or `..` path semantics.

The first implementation may keep HTTP recognition local-file-only while adding tested COS adapter behavior and a service startup configuration path. If a small internal smoke route or CLI check is added for COS readiness, it must be service-local and must not become a stable public `fusion-api` contract in this phase.

## OCR model directory integration

The service config should convert `[models.ocr]` into the existing `ocr-runtime` deployment config rather than creating a new model registry policy.

Mapping:

| Service config | Existing OCR model deployment field |
| --- | --- |
| `models.ocr.dirs` | explicit roots |
| existing `EDUFUSION_OCR_MODEL_DIR` | existing env root behavior |
| `models.ocr.manifest_path` | manifest path |
| `models.ocr.require_sha256` | require SHA-256 |
| `models.ocr.use_platform_defaults` | platform default fallback |
| `models.ocr.use_upstream_cache_fallback` | upstream cache fallback |

Rules:

1. Configuration loading and health checks must not download OCR models.
2. Docker examples should mount `/models/ocr:ro` and set `use_upstream_cache_fallback = false`.
3. Local development may still use `EDUFUSION_OCR_MODEL_DIR` or platform defaults.
4. OCR model validation remains status/readiness only until real OCR validation completes.

## Docker runtime design

Container defaults:

- Config path: `/etc/edufusion/vision-service.toml`.
- Listen address in container config: `0.0.0.0:3000`.
- OCR model mount: `/models/ocr:ro`.
- Temp mount: `/tmp/edufusion/vision-service` writable.
- COS credentials: environment variables or orchestrator secrets.
- Startup command: `vision-service --config /etc/edufusion/vision-service.toml`.

The container must not download OCR models during entrypoint execution. The image may include the binary and example config, but not production secrets or large model artifacts.

## Docker Compose design

Add a compose baseline under `services/vision-service/docker-compose.yml` or a repo-level deployment directory if the implementation plan chooses a broader deployment layout. For this phase, service-local placement is preferred because only `vision-service` exists as a deployable service.

Compose responsibilities:

```yaml
services:
  vision-service:
    build:
      context: ../..
      dockerfile: services/vision-service/Dockerfile
    command: ["vision-service", "--config", "/etc/edufusion/vision-service.toml"]
    ports:
      - "3000:3000"
    environment:
      EDUFUSION_COS_SECRET_ID: ${EDUFUSION_COS_SECRET_ID}
      EDUFUSION_COS_SECRET_KEY: ${EDUFUSION_COS_SECRET_KEY}
    volumes:
      - ./config/vision-service.toml:/etc/edufusion/vision-service.toml:ro
      - ${EDUFUSION_OCR_MODEL_DIR:-./models/ocr}:/models/ocr:ro
      - vision-service-tmp:/tmp/edufusion/vision-service
volumes:
  vision-service-tmp: {}
```

Support files:

```text
services/vision-service/
├── Dockerfile
├── docker-compose.yml
├── .env.example
└── config/
    └── vision-service.example.toml
```

`.env.example` should contain only variable names and safe placeholders:

```bash
EDUFUSION_COS_SECRET_ID=
EDUFUSION_COS_SECRET_KEY=
EDUFUSION_OCR_MODEL_DIR=./models/ocr
```

The real `.env` file must be gitignored if this service directory adds a local ignore file.

## Error handling

Configuration errors should fail service startup with concise messages:

- Missing config file path: include the path.
- Invalid TOML: include file path and parser location when available.
- Unknown field: include field name.
- COS enabled but missing `region`, `bucket`, or env credentials: name the missing setting or variable, never print secret values.
- Invalid listen address: keep the existing readable error behavior.
- Invalid model config paths: report path and policy, but do not require model files to exist unless a future explicit readiness gate is enabled.

COS operation errors should map to service-local errors. They should not expose secret values, signed URLs, or authorization headers.

## Testing strategy

Design the implementation with TDD around these checks:

1. Config parser tests for defaults, TOML loading, CLI override precedence, unknown-field rejection, and missing COS-required fields.
2. Secret provider tests proving credentials are read from `EDUFUSION_COS_SECRET_ID` and `EDUFUSION_COS_SECRET_KEY`, and config structs do not store them.
3. COS adapter unit tests with a trait-backed fake object client for prefix/key normalization and error mapping.
4. Optional feature/integration smoke against real COS only when explicit env variables are present. It must be ignored or skipped by default.
5. OCR config mapping tests proving `[models.ocr]` maps into existing model registry config and keeps `EDUFUSION_OCR_MODEL_DIR` behavior.
6. Docker artifact tests or static checks proving compose references env variables, mounts `/models/ocr:ro`, uses the config path, and does not embed credentials.
7. Service route regression tests proving existing `/healthz` and local-file recognition behavior still work.

## Acceptance checks for the implementation plan

The later implementation plan should include at least these commands:

```bash
rtk cargo fmt --check
rtk cargo test -p vision-service --locked
rtk cargo test -p fusion-api --test service --locked
rtk cargo test --workspace --locked
git diff --check
```

Boundary and safety checks:

```bash
! rg "secret_id\s*=|secret_key\s*=|AKID[A-Za-z0-9]{20,}" services/vision-service docs -g '!*.md' -g '!*.example'
! rg "franken_ocr::dist::pull|std::env::set_var\(\s*\"FOCR_" services/vision-service crates/fusion-api
cargo metadata --format-version 1 --no-deps | jq '.packages[].name' | rg 'vision-service|fusion-api|ocr-runtime'
```

Documentation checks:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path('docs')
for path in root.rglob('*.md'):
    text = path.read_text()
    for match in re.findall(r'\[[^\]]+\]\(([^)]+)\)', text):
        if '://' in match or match.startswith('#'):
            continue
        target = (path.parent / match.split('#')[0]).resolve()
        if match.split('#')[0] and not target.exists():
            raise SystemExit(f'missing link: {path}: {match}')
print('markdown_links=ok')
PY
```

Docker/compose static checks should assert:

- compose file contains `/etc/edufusion/vision-service.toml`.
- compose file contains `/models/ocr:ro`.
- compose file references `${EDUFUSION_COS_SECRET_ID}` and `${EDUFUSION_COS_SECRET_KEY}`.
- committed files do not contain real Tencent Cloud credential-looking values.

Live smoke after implementation:

```bash
vision-service --config services/vision-service/config/vision-service.example.toml
curl -fsS http://127.0.0.1:3000/healthz
```

The smoke config should keep `cos.enabled = false` or use fake/skipped COS credentials so it can run without a Tencent Cloud account.

## Review checklist

A reviewer should be able to mark each item pass/fail:

1. Current-state audit lists exact files and COS docs used.
2. COS credentials are env-only and variable names are explicit.
3. TOML schema lists every Phase 1.11 key and default.
4. Module boundaries keep COS code service-local and preserve `fusion-api` stability.
5. OCR model directory config maps into existing `ocr-runtime` deployment policy.
6. Docker and docker-compose are first-class deployment targets.
7. Non-goals exclude upload, auth, DB, queue, model download, and `FOCR_*` mutation.
8. Acceptance checks can detect secret leaks, boundary regressions, doc-link breakage, and default test regressions.

## Success criteria

1. Operators can run `vision-service` with a committed example TOML and a private runtime TOML.
2. Operators can run the service through Docker Compose with config, secrets, OCR models, and temp storage mounted separately.
3. COS integration is available through a tested service-local adapter using `cos-rust-sdk`.
4. Existing local-file recognition remains compatible.
5. OCR model paths are configured in the same service config without introducing runtime downloads.
6. No public API, module boundary, or secret-handling regression is introduced.
