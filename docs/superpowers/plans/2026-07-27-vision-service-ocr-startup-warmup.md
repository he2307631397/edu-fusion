# Vision Service OCR Startup Warmup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make region OCR production startup fail closed and operationally safe by adding configurable Franken OCR warmup, readiness reporting, and bounded per-region OCR execution.

**Architecture:** Extend `RegionRecognitionConfig` with OCR timeout and warmup settings, pass the timeout into `RegionRecognitionOptions`, and make `BackendRegionOcrRecognizer` execute real OCR on `spawn_blocking` behind `tokio::time::timeout`. Add `ReadinessState` to the router so `/healthz` remains process liveness while `/readyz` reports whether startup warmup completed. For `franken-ocr` builds, service construction runs a real non-blank warmup crop when region recognition is enabled and `ocr_warmup_on_startup = true`.

**Tech Stack:** Rust, Axum, Tokio, `ocr-runtime`, local `franken_ocr`, existing `vision-service` config and region recognition modules.

---

## File Structure

- Modify `services/vision-service/src/config.rs`
  - Add `ocr_region_timeout_ms`, `ocr_warmup_on_startup`, and `ocr_warmup_timeout_ms` to `RegionRecognitionConfig` and TOML parsing.
  - Validate non-zero timeout values when region recognition is enabled.
- Modify `services/vision-service/src/region_recognition.rs`
  - Add `ocr_region_timeout` to `RegionRecognitionOptions`.
- Modify `services/vision-service/src/recognizers.rs`
  - Run backend OCR in `spawn_blocking` and enforce `ocr_region_timeout`.
  - Add unit tests using fake backends that sleep or panic.
- Modify `services/vision-service/src/server/mod.rs`
  - Add `READYZ_PATH`, `ReadinessState`, `build_router_with_region_recognition_and_readiness`, and startup warmup construction path.
  - Keep fail-closed local model lookup with no upstream fallback.
- Modify `services/vision-service/src/server/handlers.rs`
  - Add `readyz` handler.
- Modify `services/vision-service/tests/region_http.rs`
  - Test `/readyz` status for ready and not-ready routers.
- Modify `services/vision-service/tests/ocr_model_config.rs`
  - Test new config defaults and TOML parsing.

---

### Task 1: Add config fields and parsing

**Files:**
- Modify: `services/vision-service/src/config.rs`
- Test: `services/vision-service/tests/ocr_model_config.rs`

- [ ] **Step 1: Write failing config tests**

Add tests asserting:

```rust
#[test]
fn region_recognition_ocr_startup_defaults_are_production_safe() {
    let config = ServiceConfig::default();
    assert!(config.region_recognition.ocr_warmup_on_startup);
    assert_eq!(config.region_recognition.ocr_warmup_timeout_ms, 15 * 60 * 1000);
    assert_eq!(config.region_recognition.ocr_region_timeout_ms, 10 * 60 * 1000);
}
```

and TOML parsing for explicit values.

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p vision-service --features franken-ocr region_recognition_ocr_startup_defaults_are_production_safe
```

Expected: compile failure because fields do not exist.

- [ ] **Step 3: Implement config fields**

Add fields to `RegionRecognitionConfig` and `FileRegionRecognitionConfig`, defaults:

```rust
ocr_region_timeout_ms: 10 * 60 * 1000,
ocr_warmup_on_startup: true,
ocr_warmup_timeout_ms: 15 * 60 * 1000,
```

Parse TOML values and validate non-zero timeout values when region recognition is enabled.

- [ ] **Step 4: Run tests**

Run:

```bash
rtk cargo test -p vision-service --features franken-ocr ocr_model_config
```

Expected: all tests pass.

---

### Task 2: Add per-region OCR timeout

**Files:**
- Modify: `services/vision-service/src/region_recognition.rs`
- Modify: `services/vision-service/src/recognizers.rs`
- Test: `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Write failing timeout test**

Add a fake backend that sleeps longer than the configured timeout, then assert `recognize_ocr` returns an error containing `timed out` without hanging.

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p vision-service backend_region_ocr_recognizer_times_out_slow_backend
```

Expected: compile failure or long backend does not time out.

- [ ] **Step 3: Implement timeout**

Add `ocr_region_timeout: std::time::Duration` to `RegionRecognitionOptions` and `BackendRegionOcrRecognizer`. Execute OCR in `tokio::task::spawn_blocking` and wrap the join handle in `tokio::time::timeout`.

- [ ] **Step 4: Run recognizer tests**

Run:

```bash
rtk cargo test -p vision-service recognizers
```

Expected: all recognizer tests pass.

---

### Task 3: Add readiness route

**Files:**
- Modify: `services/vision-service/src/server/mod.rs`
- Modify: `services/vision-service/src/server/handlers.rs`
- Test: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Write failing `/readyz` tests**

Add tests asserting ready routers return `200` with `{"status":"ready"}` and not-ready routers return `503` with `{"status":"warming"}`.

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
rtk cargo test -p vision-service readyz
```

Expected: route not found or missing symbols.

- [ ] **Step 3: Implement readiness state and route**

Add `ReadinessState` as Axum state alongside the region service using `Router::merge` or a shared app state. Keep `/healthz` unchanged.

- [ ] **Step 4: Run HTTP tests**

Run:

```bash
rtk cargo test -p vision-service region_http
```

Expected: all HTTP tests pass.

---

### Task 4: Add Franken OCR startup warmup

**Files:**
- Modify: `services/vision-service/src/server/mod.rs`
- Modify: `crates/ocr-runtime/src/backend/franken.rs` if a public warmup helper is needed
- Test: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Write failing construction tests**

Test that config with `ocr_warmup_on_startup = false` still constructs after model resolution, and config with warmup enabled calls the warmup path through a testable helper.

- [ ] **Step 2: Implement warmup helper**

Create a small non-blank grayscale crop and call the same OCR recognizer path with `ocr_warmup_timeout_ms`. The warmup must not use network, COS, or upstream model fallback.

- [ ] **Step 3: Run targeted tests**

Run:

```bash
rtk cargo test -p vision-service --features franken-ocr production_router_rejects_enabled_region_recognition_with_missing_local_ocr_model
rtk cargo test -p vision-service --features franken-ocr readyz
```

Expected: tests pass without requiring a real model.

---

### Task 5: Verify, clean probes, and commit

**Files:**
- Remove temporary local probes unless intentionally kept ignored:
  - `services/vision-service/tests/cos_real_probe.rs`
  - `services/vision-service/tests/franken_crop_probe.rs`
  - `services/vision-service/tests/crop_stats_probe.rs`
- Do not add `services/vision-service/config/vision-service.toml`.

- [ ] **Step 1: Run verification**

Run:

```bash
rtk cargo check -p vision-service --features franken-ocr
rtk cargo test -p vision-service recognizers
rtk cargo test -p vision-service --features franken-ocr
```

Expected: all pass.

- [ ] **Step 2: Run redacted HTTP E2E**

Run startup with warmup disabled for quick HTTP smoke, then with warmup enabled only if allowing the long local warmup window. Record HTTP status, request status, sheet statuses, region counts, and OCR timeout errors without printing secrets.

- [ ] **Step 3: Inspect diff**

Run:

```bash
rtk git status
rtk git diff -- services/vision-service/src crates/ocr-runtime/src services/vision-service/tests docs/superpowers/plans/2026-07-27-vision-service-ocr-startup-warmup.md
```

Expected: no local config or secrets in diff.

- [ ] **Step 4: Commit**

Run:

```bash
git add docs/superpowers/plans/2026-07-27-vision-service-ocr-startup-warmup.md services/vision-service/src services/vision-service/tests crates/ocr-runtime/src
rtk git status
git commit -m "feat: add OCR startup warmup readiness and timeouts"
```

Expected: commit succeeds with only scoped changes.

---

## Self-Review

- Spec coverage: covers fail-closed local model startup, warmup, readiness, bounded OCR execution, observability through response errors, and verification.
- Placeholder scan: no TBD/TODO placeholders remain.
- Type consistency: config field names use `ocr_*_ms`, runtime options use `Duration`, and route path is `/readyz`.
