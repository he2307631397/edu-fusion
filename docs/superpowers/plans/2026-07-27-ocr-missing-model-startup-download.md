# OCR Missing Model Startup Download Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Allow `vision-service` to start with an empty OCR model directory so operators can use the admin download API to pull the first Franken OCR model.

**Architecture:** Keep fail-closed behavior for disabled features and COS misconfiguration, but treat only missing local OCR model files as a recoverable startup state. The router starts with a disabled/noop OCR recognizer for requests, exposes admin download routes, and reports `/readyz` as warming with `model_loaded=false` until the service is restarted after a successful download.

**Tech Stack:** Rust, Axum, `vision-service`, `ocr-runtime` with `franken-ocr`, existing readiness and OCR model admin modules.

---

### Task 1: Change missing model startup behavior with TDD

**Files:**
- Modify: `services/vision-service/tests/region_http.rs`
- Modify: `services/vision-service/src/server/mod.rs`

- [ ] **Step 1: Replace the failing-startup regression test**

Change `production_router_rejects_enabled_region_recognition_with_missing_local_ocr_model` into an async test named `production_router_starts_warming_with_missing_local_ocr_model`.

Expected test behavior:
- Build a config with `region_recognition.enabled = true`, `cos.enabled = true`, and `models.ocr.dirs` pointing to a unique missing temp directory.
- `build_router_from_config(config)` must return `Ok(router)`.
- `GET /readyz` must return `503 Service Unavailable`.
- JSON must include `status = "warming"`, `ocr.backend = "franken"`, `ocr.model_loaded = false`, and a message containing `OCR model` and `missing`.

- [ ] **Step 2: Run test to verify RED**

Run:

```bash
rtk cargo test -p vision-service production_router_starts_warming_with_missing_local_ocr_model --test region_http --features franken-ocr
```

Expected: FAIL because current code returns `Err("failed to configure local Franken OCR model...")`.

- [ ] **Step 3: Implement minimal recoverable missing-model handling**

In `services/vision-service/src/server/mod.rs`:
- Compute OCR readiness after attempting OCR configuration, not before.
- For Franken builds, if `FrankenOcrBackend::new` fails with a message that indicates a missing OCR model, return `ConfiguredRegionOcrRecognizer::default()` plus `ReadinessState::warming(error_message)` instead of returning `Err`.
- Keep non-missing OCR configuration errors fatal.
- Keep `cos.enabled` validation fatal when region recognition is enabled.
- Do not hot reload after download.

- [ ] **Step 4: Run focused test to verify GREEN**

Run:

```bash
rtk cargo test -p vision-service production_router_starts_warming_with_missing_local_ocr_model --test region_http --features franken-ocr
```

Expected: PASS.

### Task 2: Verify existing readiness and admin behavior

**Files:**
- Modify only if tests reveal a regression: `services/vision-service/src/server/mod.rs`

- [ ] **Step 1: Run readyz and OCR admin tests**

Run:

```bash
rtk cargo test -p vision-service readyz --test region_http --features franken-ocr
rtk cargo test -p vision-service admin_model --test ocr_model_admin_http --features franken-ocr
```

Expected: PASS. Admin routes remain available because router builds successfully.

- [ ] **Step 2: Run compile and formatting gates**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p vision-service --features franken-ocr
rtk cargo check -p vision-service --no-default-features
git diff --check
```

Expected: all PASS.

- [ ] **Step 3: Commit intended files only**

Run:

```bash
rtk git status --short
rtk git diff -- services/vision-service/src/server/mod.rs services/vision-service/tests/region_http.rs docs/superpowers/plans/2026-07-27-ocr-missing-model-startup-download.md
```

Commit only the server/test/plan files. Do not add `.cargo/`, `.idea/`, or `services/vision-service/config/vision-service.toml`.

```bash
git add services/vision-service/src/server/mod.rs services/vision-service/tests/region_http.rs docs/superpowers/plans/2026-07-27-ocr-missing-model-startup-download.md
git commit -m "fix: allow OCR model bootstrap download"
```

---

## Self-review

Spec coverage: covers empty startup directory, admin download availability through successful router build, readyz 503, no hot reload, and fatal non-model config errors.

Placeholder scan: no placeholders remain.

Type consistency: uses existing `ReadinessState`, `OcrReadinessStatus`, `ConfiguredRegionOcrRecognizer`, and existing integration test helpers.
