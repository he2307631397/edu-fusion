# OCR Model Admin Structure Refactor Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Split OCR model admin business logic, DTOs, handlers, downloader adapter, and HTTP tests into focused files without changing API behavior.

**Architecture:** Convert `src/ocr_model_admin.rs` into `src/ocr_model_admin/` with `mod.rs`, `dto.rs`, `error.rs`, `service.rs`, `downloader.rs`, and `handlers.rs`. Keep route wiring in `server/mod.rs`, but point it at the feature-specific handlers. Rename the HTTP integration test to `ocr_model_admin_http.rs` and add a checked-in `.http` manual verification file.

**Tech Stack:** Rust, Axum 0.7, Tokio, Serde, tracing, Cargo test.

---

## File Structure

- Replace: `services/vision-service/src/ocr_model_admin.rs`
- Create: `services/vision-service/src/ocr_model_admin/mod.rs`
- Create: `services/vision-service/src/ocr_model_admin/dto.rs`
- Create: `services/vision-service/src/ocr_model_admin/error.rs`
- Create: `services/vision-service/src/ocr_model_admin/service.rs`
- Create: `services/vision-service/src/ocr_model_admin/downloader.rs`
- Create: `services/vision-service/src/ocr_model_admin/handlers.rs`
- Modify: `services/vision-service/src/server/handlers.rs`
- Modify: `services/vision-service/src/server/mod.rs`
- Rename: `services/vision-service/tests/ocr_model_admin.rs` to `services/vision-service/tests/ocr_model_admin_http.rs`
- Create: `services/vision-service/tests/http/ocr_model_admin.http`

## Task 1: Move DTOs and errors

- [ ] Create `dto.rs` containing `OcrModelDownloadJobStatus`, `OcrModelDownloadProgressResponse`, `OcrModelDownloadJob`, `OcrModelAdminStatusResponse`, and `StartOcrModelDownloadRequest`.
- [ ] Create `error.rs` containing `OcrModelAdminError`.
- [ ] Create `mod.rs` exporting `dto`, `error`, and placeholder module declarations.
- [ ] Run `cargo test -p vision-service status_is_disabled_by_default --lib` and fix imports.

## Task 2: Move service and downloader

- [ ] Move `OcrModelAdminState`, `OcrModelAdminInner`, `next_job_id`, and service tests to `service.rs`.
- [ ] Move `pull_franken_model` and `progress_from_franken` to `downloader.rs`.
- [ ] Ensure `service.rs` imports `crate::ocr_model_admin::downloader::pull_franken_model` and DTO/error types from sibling modules.
- [ ] Run `cargo test -p vision-service successful_download_marks_job_and_status_restart_required --lib`.

## Task 3: Move admin handlers

- [ ] Move `get_ocr_model_admin`, `start_ocr_model_download`, `get_ocr_model_download_job`, and `admin_error_to_http` from `server/handlers.rs` into `ocr_model_admin/handlers.rs`.
- [ ] Keep non-admin server handlers in `server/handlers.rs`.
- [ ] Update `server/mod.rs` route wiring to call `ocr_model_admin::handlers::*`.
- [ ] Run `cargo test -p vision-service admin_model --test ocr_model_admin_http` after test rename in Task 4, or run the old test filename if Task 4 is not done yet.

## Task 4: Rename and add HTTP verification files

- [ ] Rename `services/vision-service/tests/ocr_model_admin.rs` to `services/vision-service/tests/ocr_model_admin_http.rs`.
- [ ] Add `services/vision-service/tests/http/ocr_model_admin.http` with examples for:
  - `GET /admin/ocr-model`
  - `POST /admin/ocr-model:download` with default model and quant
  - `GET /admin/ocr-model/jobs/{{ocr_model_download_job_id}}`
  - disabled-mode expected 503 note
- [ ] Run `cargo test -p vision-service admin_model --test ocr_model_admin_http`.

## Task 5: Full verification and commit

- [ ] Run `cargo fmt --check`.
- [ ] Run `cargo test -p vision-service ocr_model_download --lib`.
- [ ] Run `cargo test -p vision-service admin_model --test ocr_model_admin_http`.
- [ ] Run `cargo test -p vision-service --features franken-ocr`.
- [ ] Run `cargo test -p ocr-runtime --features franken-ocr`.
- [ ] Run `cargo check -p vision-service --no-default-features`.
- [ ] Run `git status --short` and ensure `.cargo/`, `.idea/`, and local `services/vision-service/config/vision-service.toml` remain untracked and unstaged.
- [ ] Commit only intended refactor/spec/manual HTTP files with `git commit -m "refactor: split OCR model admin modules"`.

## Self-Review

- Spec coverage: all approved files and behavior constraints are covered by Tasks 1-5.
- Placeholder scan: no TBD/TODO/later placeholders.
- Type consistency: module names and route test names match the approved structure.
