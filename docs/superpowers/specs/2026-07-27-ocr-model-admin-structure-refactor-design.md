# OCR Model Admin Structure Refactor Design

## Goal

Refactor the vision-service OCR model download admin implementation so each file has one clear responsibility and future model-management changes are easier to maintain.

## Current Problem

`services/vision-service/src/ocr_model_admin.rs` currently combines DTOs, errors, state management, downloader adaptation, and tests. `services/vision-service/src/server/handlers.rs` also contains OCR model admin HTTP handlers alongside unrelated answer-sheet and readiness handlers. This makes follow-up changes harder to review and test.

## Approved Structure

Create an `ocr_model_admin` module directory:

```text
services/vision-service/src/ocr_model_admin/
  mod.rs        # public exports and route constants
  dto.rs        # request/response/job/progress DTOs
  error.rs      # OcrModelAdminError
  service.rs    # OcrModelAdminState and job state machine
  downloader.rs # Franken OCR runtime adapter and progress mapping
  handlers.rs   # axum handlers and admin error to HTTP mapping
```

Move HTTP integration tests to a clearer file:

```text
services/vision-service/tests/ocr_model_admin_http.rs
```

Add a manual HTTP request file for operator/developer verification:

```text
services/vision-service/tests/http/ocr_model_admin.http
```

## Boundaries

- `dto.rs` contains serializable wire types only.
- `error.rs` contains domain errors only.
- `service.rs` owns in-memory job state, conflict checks, restart-required state, and test seam for success/failure completion.
- `downloader.rs` is the only place that calls `ocr_runtime::pull_franken_model_to_dir` and maps Franken progress into HTTP DTO progress.
- `handlers.rs` owns Axum extractors and maps `OcrModelAdminError` into `HttpError`.
- `server/mod.rs` only wires routes and state.

## Behavior Constraints

No behavior should change except file organization and adding manual verification artifacts. The API remains config-gated, fail-closed, async job-based, no-auth for v1, official Franken manifest-only, progress-reporting, and restart-required after success.

## Verification

Run:

```bash
cargo fmt --check
cargo test -p vision-service admin_model --test ocr_model_admin_http
cargo test -p vision-service ocr_model_download --lib
cargo test -p vision-service --features franken-ocr
cargo test -p ocr-runtime --features franken-ocr
cargo check -p vision-service --no-default-features
```

The manual HTTP file must include examples for status, disabled download, start download, and job query.
