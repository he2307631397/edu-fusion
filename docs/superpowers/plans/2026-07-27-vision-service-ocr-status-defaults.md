# Vision Service OCR Status Defaults Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Extend `/readyz` with non-sensitive OCR warmup/model status and enable region recognition OCR support by default.

**Architecture:** Add a small serializable OCR readiness status model to server state and response structs. Router construction sets safe status values according to configured OCR mode and startup warmup result, while default config enables region recognition.

**Tech Stack:** Rust, axum, serde, tokio integration tests, cargo test.

---

## File Structure

- Modify `services/vision-service/src/config.rs`: change `RegionRecognitionConfig::default().enabled` from `false` to `true`.
- Modify `services/vision-service/src/server/reqsp.rs`: add `OcrReadinessResponse` and optional `ocr` field on `ReadinessResponse`.
- Modify `services/vision-service/src/server/mod.rs`: add `OcrReadinessStatus` type and store it in `ReadinessState`.
- Modify `services/vision-service/src/server/handlers.rs`: serialize `state.readiness.ocr_status()` in `/readyz`.
- Modify `services/vision-service/tests/config_file.rs`: assert default region recognition is enabled.
- Modify `services/vision-service/tests/region_http.rs`: assert `/readyz` OCR fields for ready and warming states.

---

### Task 1: TDD for Config Default Enablement

**Files:**
- Modify: `services/vision-service/tests/config_file.rs`
- Modify: `services/vision-service/src/config.rs`

- [ ] **Step 1: Write failing config default assertion**

In `service_config_uses_binary_defaults_without_args`, add:

```rust
assert!(config.region_recognition.enabled);
```

Place it near the other default assertions after COS/model defaults.

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p vision-service service_config_uses_binary_defaults_without_args
```

Expected: fails because current default is `false`.

- [ ] **Step 3: Implement default enablement**

In `services/vision-service/src/config.rs`, change:

```rust
enabled: false,
```

to:

```rust
enabled: true,
```

inside `impl Default for RegionRecognitionConfig`.

- [ ] **Step 4: Run config tests**

Run:

```bash
rtk cargo test -p vision-service config_file
```

Expected: passes.

---

### Task 2: TDD for Readiness OCR Status JSON

**Files:**
- Modify: `services/vision-service/tests/region_http.rs`
- Modify: `services/vision-service/src/server/reqsp.rs`
- Modify: `services/vision-service/src/server/mod.rs`
- Modify: `services/vision-service/src/server/handlers.rs`

- [ ] **Step 1: Write failing ready-state assertions**

In `readyz_returns_ready_for_ready_router`, after existing `service` assertion, add:

```rust
assert_eq!(json["ocr"]["enabled"], true);
assert_eq!(json["ocr"]["backend"], "franken");
assert_eq!(json["ocr"]["warmup"], "succeeded");
assert_eq!(json["ocr"]["model_loaded"], true);
```

- [ ] **Step 2: Write failing warming-state assertions**

In `readyz_returns_service_unavailable_while_warming`, after existing `message` assertion, add:

```rust
assert_eq!(json["ocr"]["enabled"], true);
assert_eq!(json["ocr"]["backend"], "franken");
assert_eq!(json["ocr"]["warmup"], "warming");
assert_eq!(json["ocr"]["model_loaded"], false);
```

- [ ] **Step 3: Run readyz tests to verify failure**

Run:

```bash
rtk cargo test -p vision-service readyz
```

Expected: fails because `ocr` field is absent.

- [ ] **Step 4: Add response DTO**

In `services/vision-service/src/server/reqsp.rs`, add this struct after `ReadinessResponse` or before it:

```rust
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrReadinessResponse {
    pub enabled: bool,
    pub backend: String,
    pub warmup: String,
    pub model_loaded: bool,
}
```

Change `ReadinessResponse` to include:

```rust
#[serde(skip_serializing_if = "Option::is_none")]
pub ocr: Option<OcrReadinessResponse>,
```

- [ ] **Step 5: Add server-side OCR readiness state**

In `services/vision-service/src/server/mod.rs`, add:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrReadinessStatus {
    pub enabled: bool,
    pub backend: &'static str,
    pub warmup: &'static str,
    pub model_loaded: bool,
}

impl OcrReadinessStatus {
    pub fn franken_ready() -> Self {
        Self { enabled: true, backend: "franken", warmup: "succeeded", model_loaded: true }
    }

    pub fn franken_warming() -> Self {
        Self { enabled: true, backend: "franken", warmup: "warming", model_loaded: false }
    }

    pub fn disabled() -> Self {
        Self { enabled: false, backend: "none", warmup: "not_applicable", model_loaded: false }
    }
}
```

Add an `ocr: Option<OcrReadinessStatus>` field to `ReadinessState`. Update constructors:

```rust
pub fn ready() -> Self {
    Self { status: ReadinessStatus::Ready, message: None, ocr: Some(OcrReadinessStatus::franken_ready()) }
}

pub fn warming(message: impl Into<String>) -> Self {
    Self { status: ReadinessStatus::Warming, message: Some(message.into()), ocr: Some(OcrReadinessStatus::franken_warming()) }
}

pub fn with_ocr(mut self, ocr: OcrReadinessStatus) -> Self {
    self.ocr = Some(ocr);
    self
}

pub fn ocr_status(&self) -> Option<&OcrReadinessStatus> {
    self.ocr.as_ref()
}
```

- [ ] **Step 6: Serialize OCR readiness in handler**

In `services/vision-service/src/server/handlers.rs`, import `OcrReadinessResponse` and set:

```rust
ocr: state.readiness.ocr_status().map(|ocr| OcrReadinessResponse {
    enabled: ocr.enabled,
    backend: ocr.backend.to_string(),
    warmup: ocr.warmup.to_string(),
    model_loaded: ocr.model_loaded,
}),
```

inside `ReadinessResponse` construction.

- [ ] **Step 7: Run readyz tests**

Run:

```bash
rtk cargo test -p vision-service readyz
```

Expected: passes.

---

### Task 3: Set Configured Router OCR Status Accurately

**Files:**
- Modify: `services/vision-service/src/server/mod.rs`
- Test: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Inspect router construction**

Confirm `build_router`, `build_router_with_region_recognition`, and `build_router_from_config` all flow through `ReadinessState::ready()` or explicit readiness state.

- [ ] **Step 2: Adjust configured status for disabled region recognition**

In `configured_region_recognition_service`, where region recognition is disabled and default/noop service is returned, make router construction pass:

```rust
ReadinessState::ready().with_ocr(OcrReadinessStatus::disabled())
```

For enabled Franken OCR with warmup enabled, pass:

```rust
ReadinessState::ready().with_ocr(OcrReadinessStatus::franken_ready())
```

For warmup disabled, add:

```rust
pub fn franken_warmup_disabled() -> Self {
    Self { enabled: true, backend: "franken", warmup: "disabled", model_loaded: false }
}
```

and use it when `ocr_warmup_on_startup == false`.

- [ ] **Step 3: Add a disabled-config HTTP test if practical without secrets**

If `build_router_from_config` can be called with `region_recognition.enabled = false` without COS/model setup, add a test asserting `/readyz` returns disabled OCR status. If this conflicts with unrelated startup validation, skip this test and rely on unit-level constructors.

- [ ] **Step 4: Run server tests**

Run:

```bash
rtk cargo test -p vision-service region_http
```

Expected: passes.

---

### Task 4: Full Verification and Commit

**Files:**
- All modified implementation and test files.

- [ ] **Step 1: Format check**

Run:

```bash
rtk cargo fmt --check
```

Expected: passes.

- [ ] **Step 2: Compile with Franken OCR**

Run:

```bash
rtk cargo check -p vision-service --features franken-ocr
```

Expected: passes.

- [ ] **Step 3: Run targeted tests**

Run:

```bash
rtk cargo test -p vision-service config_file
rtk cargo test -p vision-service region_http
```

Expected: passes.

- [ ] **Step 4: Run full vision-service tests with and without Franken OCR**

Run:

```bash
rtk cargo test -p vision-service
rtk cargo test -p vision-service --features franken-ocr
```

Expected: passes.

- [ ] **Step 5: Commit implementation**

Run:

```bash
git add services/vision-service/src/config.rs \
  services/vision-service/src/server/reqsp.rs \
  services/vision-service/src/server/mod.rs \
  services/vision-service/src/server/handlers.rs \
  services/vision-service/tests/config_file.rs \
  services/vision-service/tests/region_http.rs \
  docs/superpowers/plans/2026-07-27-vision-service-ocr-status-defaults.md
git commit -m "feat: expose OCR readiness status by default"
```

Do not add `services/vision-service/config/vision-service.toml` or `.idea/`.

---

## Self-Review

- Spec coverage: `/readyz` OCR fields, default enablement, privacy, tests, and fail-closed behavior are covered.
- Placeholder scan: no TBD/TODO placeholders remain.
- Type consistency: DTO `OcrReadinessResponse` mirrors server state `OcrReadinessStatus` and the handler maps enum-like string fields explicitly.
