# Vision Service Local Franken OCR Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `vision-service` use a real local Franken OCR backend for `/v1/answer-sheet-regions:recognize` when region recognition is enabled, without downloading models at runtime.

**Architecture:** Replace the current runtime-shaped OCR adapter with a backend-backed adapter that owns an `ocr_runtime::FrankenOcrBackend` under the `franken-ocr` feature. Service startup must build the backend from configured local model roots and fail closed if the model is missing or invalid. Non-`franken-ocr` builds keep the explicit unavailable behavior.

**Tech Stack:** Rust, Axum, `vision-service`, `ocr-runtime` with `franken-ocr` feature, local `.focrq` model files via `EDUFUSION_OCR_MODEL_DIR` or `[models.ocr].dirs`.

---

## File Structure

- Modify `services/vision-service/src/recognizers.rs`
  - Keep `PixelOmrRecognizer` unchanged.
  - Add a `FrankenRegionOcrRecognizer` behind `#[cfg(feature = "franken-ocr")]` that owns `ocr_runtime::FrankenOcrBackend`.
  - Keep `RuntimeOcrRecognizer` as the no-backend fallback for non-feature builds and tests.
- Modify `services/vision-service/src/server/mod.rs`
  - Under `franken-ocr`, build `FrankenRegionOcrRecognizer` from `config.models.ocr.to_franken_deployment_config()`.
  - Force `use_upstream_cache_fallback = false` when region recognition is enabled unless explicitly configured, so startup does not auto-download or silently rely on upstream cache.
  - Return a startup error if the backend cannot resolve or construct the local model.
- Modify `services/vision-service/Cargo.toml`
  - Ensure the package feature enables both `ocr-runtime/franken-ocr` and the dependency feature on `ocr-runtime` if needed.
- Modify tests under `services/vision-service/tests/`
  - Add non-secret config tests for local model dirs and startup failure when missing.
  - Add feature-gated OCR adapter test using `StaticFixtureOcrBackend` only if the adapter is generic, or a construction failure test if the adapter uses Franken directly.

## Task 1: Backend-backed OCR adapter

**Files:**
- Modify: `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Add an adapter shape that can call a real backend**

Add `BackendRegionOcrRecognizer<B>` for any `B: ocr_runtime::OcrBackend + Send + Sync + 'static` and implement `RegionOcrRecognizer` by building the same one-region `OcrRequest`, calling `OcrRuntime::new().recognize(&self.backend, request)`, and mapping `Recognized`, `Blank`, and `LowConfidence` into `OcrRecognitionOutput`.

- [ ] **Step 2: Preserve fallback behavior**

Define `pub type RuntimeOcrRecognizer = BackendRegionOcrRecognizer<ocr_runtime::NoopOcrBackend>;` or keep the existing struct with `NoopOcrBackend`, so non-Franken builds still return the explicit backend-unavailable error.

- [ ] **Step 3: Add feature-gated Franken alias**

Behind `#[cfg(feature = "franken-ocr")]`, define `pub type FrankenRegionOcrRecognizer = BackendRegionOcrRecognizer<ocr_runtime::FrankenOcrBackend>;` or a constructor wrapper with `new(backend: FrankenOcrBackend)`.

- [ ] **Step 4: Run focused tests**

Run: `PATH="/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH" rtk cargo test -p vision-service recognizers`

Expected: all recognizer tests pass.

- [ ] **Step 5: Commit**

Commit message: `feat: add backend-backed region ocr adapter`.

## Task 2: Server startup wires local Franken backend

**Files:**
- Modify: `services/vision-service/src/server/mod.rs`
- Modify: `services/vision-service/src/config.rs` only if config needs an explicit no-download invariant.

- [ ] **Step 1: Build Franken backend under the feature**

In `configured_region_recognition_service`, under `#[cfg(feature = "franken-ocr")]`, build a `FrankenModelDeploymentConfig` from `config.models.ocr.to_franken_deployment_config()`, convert it into `FrankenModelRegistryConfig`, use `FrankenOcrConfig::registry_default_model()`, replace its registry with the local registry config, then construct `ocr_runtime::FrankenOcrBackend::new(franken_config)`.

- [ ] **Step 2: Fail closed when feature is absent**

If `region_recognition.enabled` is true and the binary is built without `franken-ocr`, keep using the Noop recognizer only for default router/tests, but make configured startup return a clear error: `vision-service was built without franken-ocr; rebuild with --features franken-ocr for region OCR`.

- [ ] **Step 3: Enforce no runtime download**

When building the deployment config for region recognition, set `use_upstream_cache_fallback = false`. Rely on `[models.ocr].dirs` and `EDUFUSION_OCR_MODEL_DIR` only. Do not call any download API.

- [ ] **Step 4: Run feature check**

Run: `PATH="/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH" rtk cargo check -p vision-service --features franken-ocr`

Expected: 0 errors.

- [ ] **Step 5: Commit**

Commit message: `feat: wire local franken ocr in vision service`.

## Task 3: Tests for local model startup behavior

**Files:**
- Modify or create tests under `services/vision-service/tests/`.

- [ ] **Step 1: Add startup failure test without feature or missing model**

Add a test that builds a config with `region_recognition.enabled = true`, `cos.enabled = true`, and a missing `[models.ocr].dirs` path. Under `franken-ocr`, assert `build_router_from_config` returns an error containing `OCR model` and `missing` or `does not exist`. Under non-feature builds, assert the error asks for `--features franken-ocr`.

- [ ] **Step 2: Add config parsing test for local no-download settings**

Parse TOML with `[models.ocr] dirs = ["/tmp/local-ocr"]`, `use_upstream_cache_fallback = false`, and assert those values are preserved.

- [ ] **Step 3: Run tests**

Run: `PATH="/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH" rtk cargo test -p vision-service --features franken-ocr config_file franken`

Expected: relevant config/startup tests pass.

- [ ] **Step 4: Commit**

Commit message: `test: cover local franken ocr startup`.

## Task 4: Formal verification with local model and COS request

**Files:**
- No committed file changes required.

- [ ] **Step 1: Run full tests**

Run: `PATH="/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH" rtk cargo test -p vision-service --features franken-ocr`

Expected: all tests pass.

- [ ] **Step 2: Run real OCR smoke test using existing local model**

Run with `EDUFUSION_FRANKEN_OCR_MODEL="$EDUFUSION_OCR_MODEL_DIR/unlimited-ocr.v0.7.0.int8.focrq"` and `--ignored`, without printing environment values.

Expected: `franken_real_ocr` passes.

- [ ] **Step 3: Run formal COS-backed HTTP request**

Start `vision-service` with `--features franken-ocr`, the temp formal config, `.env` loaded, and `[models.ocr] dirs` set to the local model dir with `use_upstream_cache_fallback = false`. POST `services/vision-service/examples/region-recognition-request.json` to `/v1/answer-sheet-regions:recognize`.

Expected: HTTP 200. PDF sheets reach region recognition. OCR regions no longer fail with `OCR runtime backend is not configured`. If real OCR text is blank or low quality, report exact region statuses and sample text without exposing secrets.

- [ ] **Step 4: Commit any verification-doc/config updates if needed**

Only commit if source/test/config files changed. Do not commit local `.env` or temp formal config.
