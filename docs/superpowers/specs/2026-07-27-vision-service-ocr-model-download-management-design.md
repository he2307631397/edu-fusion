# Vision Service OCR Model Download Management Design

## Purpose

Add a production-usable admin surface for downloading Franken OCR model artifacts through `vision-service`. The first version prioritizes safe, observable, operator-controlled downloads over hot-reload complexity.

The service already treats OCR model provisioning as operator-owned and read-only during normal startup and request handling. This design keeps that boundary for business requests, but adds an explicit admin-only management path that can download and verify approved OCR artifacts into a configured model store directory.

## Goals

- Let administrators trigger OCR model downloads through HTTP.
- Keep business recognition requests free of model download side effects.
- Store downloaded model files under a configurable directory, not beside service config files.
- Use Franken OCR's official or built-in manifest metadata for filenames, part lists, sizes, and SHA-256 hashes.
- Reject arbitrary download URLs in the first version.
- Expose asynchronous job progress through HTTP and `tracing` logs.
- Install files atomically only after successful part download, reassembly, size check, and SHA-256 verification.
- Require service restart after a successful download for the loaded OCR backend to use the new model.

## Non-goals

- No authentication or authorization in the first version. Operators must expose `/admin/...` only on trusted networks.
- No arbitrary URL download API.
- No request-time auto-download.
- No automatic hot reload after download.
- No distributed job persistence across service restarts.
- No multi-node orchestration. Each service instance manages its own local model store.

## Configuration

Add a nested download config under the existing OCR model config:

```toml
[models.ocr.download]
enabled = true
store_dir = "/models/ocr"
max_concurrent_jobs = 1
```

Fields:

- `enabled`: defaults to `false`. Admin download routes return disabled errors unless this is explicitly true.
- `store_dir`: required when `enabled = true`. It is the only directory where downloaded artifacts are installed.
- `max_concurrent_jobs`: defaults to `1`. The first version should allow one active download at a time to avoid disk, bandwidth, and memory pressure.

When model downloads are enabled, `store_dir` must also appear in `models.ocr.dirs`. This ensures the downloaded model is part of the service startup model search path after restart. Startup validation should fail with a clear config error if `models.ocr.download.enabled = true` and `store_dir` is absent from `models.ocr.dirs`.

The config directory remains separate from model storage. Config files and manifests are small control-plane artifacts. Model blobs are large data-plane artifacts and belong on a writable data volume.

## HTTP API

All routes live under `/admin` to make their operational role clear. First version has no application-level authentication by explicit project decision, so documentation must warn operators not to expose these routes publicly.

### `GET /admin/ocr-models/status`

Returns the configured model store and readiness information without triggering network access.

Example response:

```json
{
  "enabled": true,
  "store_dir_configured": true,
  "store_dir_writable": true,
  "model_loaded": true,
  "restart_required": false,
  "models": [
    {
      "model": "unlimited-ocr",
      "quant": "int8",
      "status": "ready",
      "verification": "verified_sha256",
      "filename": "unlimited-ocr.int8.focrq",
      "expected_size_bytes": 4157448783
    }
  ]
}
```

The response must not include local absolute paths by default except a coarse `store_dir_configured` and `store_dir_writable` status. If an operator needs exact paths later, that can be added behind an explicit debug flag.

### `POST /admin/ocr-models/downloads`

Starts an asynchronous download job.

Request:

```json
{
  "model": "unlimited-ocr",
  "quant": "int8"
}
```

Rules:

- `model` defaults to `unlimited-ocr` if omitted.
- `quant` defaults to `int8` if omitted.
- Only models present in the built-in Franken OCR manifest are accepted.
- Arbitrary `url`, `manifest_url`, or path fields are not accepted.
- If the requested artifact is already verified in `store_dir`, the job may finish immediately with `from_cache = true`.

Response:

```json
{
  "job_id": "01J...",
  "status": "queued"
}
```

### `GET /admin/ocr-models/downloads/{job_id}`

Returns current or final job state.

Example running response:

```json
{
  "job_id": "01J...",
  "status": "running",
  "model": "unlimited-ocr",
  "quant": "int8",
  "phase": "downloading",
  "current_file": "unlimited-ocr.int8.focrq",
  "current_part": 2,
  "total_parts": 3,
  "downloaded_bytes": 1932735283,
  "total_bytes": 4157448783,
  "percent": 46.49,
  "message": "downloading part 2/3"
}
```

Example succeeded response:

```json
{
  "job_id": "01J...",
  "status": "succeeded",
  "model": "unlimited-ocr",
  "quant": "int8",
  "phase": "installed",
  "downloaded_bytes": 4157448783,
  "total_bytes": 4157448783,
  "percent": 100.0,
  "from_cache": false,
  "restart_required": true,
  "message": "model installed; restart vision-service to load it"
}
```

Example failed response:

```json
{
  "job_id": "01J...",
  "status": "failed",
  "model": "unlimited-ocr",
  "quant": "int8",
  "phase": "failed",
  "percent": 12.4,
  "error_code": "download_failed",
  "message": "all mirrors failed for part 1"
}
```

Errors should be specific and safe. They may mention model id, quant, phase, part number, and high-level cause. They must not expose secrets. They should avoid absolute paths in normal responses.

## Download engine

The preferred implementation is to extend or wrap Franken OCR's `dist` pull implementation rather than reimplementing manifest parsing and verification from scratch.

Required behavior:

1. Load the built-in manifest.
2. Select approved model and quant.
3. Resolve destination under configured `store_dir`.
4. Create or verify the destination directory.
5. Download each manifest part to a staging file.
6. Stream bytes to disk instead of buffering the model in memory.
7. Emit progress events for file, part, received bytes, total bytes, and phase.
8. Verify each part's SHA-256 and expected size.
9. Verify reassembled file SHA-256 and expected size.
10. Atomically rename staging file into final location.
11. Install tokenizer and sidecars beside the `.focrq` according to manifest layout.
12. Mark the job succeeded and set `restart_required = true` if a non-cached install changed local files.

The current upstream pull implementation already provides manifest validation, part verification, staging, locks, and atomic install. It currently installs into the upstream cache directory and exposes human progress lines. This feature should add a library-level entry point that accepts an explicit output directory and structured progress callback.

## Job management

Add an in-memory job manager to `vision-service` state.

Responsibilities:

- Generate unique job ids.
- Store bounded recent job records.
- Enforce `max_concurrent_jobs`.
- Spawn background download tasks with `tokio::task::spawn_blocking` if the underlying pull API is synchronous.
- Update job state from structured progress callbacks.
- Record final success or failure.

A simple bounded map is sufficient for first version. Keep the most recent jobs, for example 32 or 100, and evict old terminal jobs. Jobs do not need to survive process restart.

Statuses:

- `queued`
- `running`
- `succeeded`
- `failed`

Phases:

- `validating_request`
- `checking_cache`
- `downloading_manifest`
- `downloading`
- `verifying`
- `installing`
- `installed`
- `failed`

## Logging and observability

Use `tracing`, not `println!` or `eprintln!`, in `vision-service`.

Log events should include:

- job id
- model id
- quant
- phase
- current file basename
- current part and total parts
- downloaded bytes and total bytes
- percentage
- from-cache final state
- failure code and safe message

Logs must not include COS credentials, admin tokens, signed URLs, or local absolute model paths. Basenames and configured logical model ids are allowed.

## Safety and operational constraints

- Download management is disabled by default.
- First version has no auth, so docs must explicitly say to bind or expose admin routes only on trusted networks.
- The API must not accept arbitrary URLs.
- The API must not write outside `store_dir`.
- Path traversal is prevented by accepting model ids and quant tags only, then using manifest filenames after upstream manifest validation.
- Existing model files are replaced only by atomic rename after full verification.
- Business recognition requests never trigger downloads.
- Startup remains fail-closed when region recognition is enabled and required local model configuration is missing or invalid.

## Service lifecycle

A successful download does not update the already constructed OCR backend. The response must clearly set `restart_required = true` unless all files were already cached and the running backend is already loaded.

This avoids mutable model state inside live recognition requests for the first version. A future version may add `POST /admin/ocr-models/reload`, but that is intentionally out of scope.

## Testing strategy

Unit and integration tests should cover:

- Config defaults keep download disabled.
- `enabled = true` requires `store_dir`.
- `store_dir` must be included in `models.ocr.dirs` when region recognition is enabled.
- Routes are not registered or return disabled errors when download management is disabled.
- Download request rejects unknown fields, especially `url` and `manifest_url`.
- Download request accepts default model and quant.
- Job manager transitions queued -> running -> succeeded.
- Job manager records failed jobs with safe error messages.
- Concurrent job limit rejects or queues extra jobs according to chosen behavior. First version should reject with a clear conflict error.
- Progress callback updates bytes and percent monotonically.
- Install uses a temporary file and final atomic rename.
- Responses and logs do not contain secrets or local absolute paths.

For large real model downloads, keep an ignored/manual integration test or runbook. Normal CI must use a tiny test manifest or mocked downloader to avoid network and multi-GB artifacts.

## Documentation updates

Update `docs/40-services/vision-service/README.md` with:

- Download management config example.
- Admin route warning: no auth in first version, trusted network only.
- Example `POST` and polling commands.
- Explanation that restart is required after successful download.
- Note that model storage is separate from config storage.

Update `docs/20-modules/ocr-runtime/README.md` to clarify that normal runtime/startup/request handling remains download-free, but `vision-service` now has an explicit admin maintenance path.

## Open decisions resolved

- Production administrators may call this API.
- First version has no application-layer authentication.
- The API is asynchronous.
- The first version requires restart after download.
- Store directory is configurable and separate from config directory.
- Download source is restricted to approved Franken OCR manifest entries, not arbitrary URLs.
