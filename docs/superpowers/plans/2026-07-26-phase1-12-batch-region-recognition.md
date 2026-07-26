# Phase 1.12 Batch Region Recognition Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a batch answer-sheet region recognition API in `vision-service` that accepts COS-backed sheets, per-sheet business IDs, application-provided batch recognition rules, service registry fallback rules, crop archive upload, OCR/OMR dispatch, and structured partial-success responses.

**Architecture:** Keep COS, temp-file, rule registry, crop archive, and HTTP transport concerns service-local under `services/vision-service`. Add strict request/response DTOs and pure validation/orchestration helpers that are easy to test without real COS. Reuse `omr-engine` and `ocr-runtime` boundaries without enabling `franken-ocr` by default.

**Tech Stack:** Rust 2021, axum, serde/serde_json, toml, cos-rust-sdk, image crate, `omr-engine`, `ocr-runtime`, TDD with package tests and workspace gates.

---

## Scope Rules

- Do not change existing `/v1/answer-sheets:recognize` JSON behavior.
- Do not add auth, DB, queue, scoring, upload, signed URL generation, or remote URL ingestion.
- Do not put COS credentials in TOML, request DTOs, response DTOs, logs, or fixtures.
- Do not call `franken_ocr::dist::pull` or mutate `FOCR_*` env vars.
- Keep `franken-ocr` non-default.
- Leave known unrelated untracked files alone.

## File Structure

Planned files:

```text
services/vision-service/src/
├── config.rs                    # add region_recognition config defaults/strict TOML/validation
├── cos.rs                       # add put_object support and archive key normalization coverage
├── lib.rs                       # expose new service-local modules
├── region_api.rs                # strict request/response DTOs and validation helpers
├── region_rules.rs              # request rule + registry rule models, merge/lookup, TOML loader
├── region_image.rs              # image decode, bounds checks, crop, PNG encode helpers
├── region_recognition.rs        # batch orchestration with injectable object store and recognizers
└── server/
    ├── handlers.rs              # new HTTP handler
    ├── mod.rs                   # new route registration
    └── reqsp.rs                 # route-local wrapper if needed, otherwise reuse region_api DTOs

services/vision-service/tests/
├── region_api_contract.rs       # strict JSON and validation contract tests
├── region_rules.rs              # rule precedence and registry tests
├── region_image.rs              # crop/bounds/PNG tests
├── region_recognition.rs        # fake COS + fake recognizers orchestration tests
└── region_http.rs               # axum route smoke and malformed JSON tests

docs/40-services/vision-service/README.md  # document route, resource config, archive behavior
```

If implementation discovers a file exceeds roughly 350 lines, split by responsibility rather than adding unrelated helpers to the same file.

---

## Task 1: Strict Region API DTOs and Request Validation

**Files:**
- Create: `services/vision-service/src/region_api.rs`
- Modify: `services/vision-service/src/lib.rs`
- Test: `services/vision-service/tests/region_api_contract.rs`

- [ ] **Step 1: Write failing strict JSON and validation tests**

Create `services/vision-service/tests/region_api_contract.rs` with tests that deserialize the canonical request, reject unknown fields, reject duplicate `sheet_id`, reject duplicate `region_id`, reject invalid geometry, and enforce request limits through a small validation config.

Test content to include:

```rust
use vision_service::region_api::{
    validate_region_batch_request, RegionBatchLimits, RegionBatchRequest, RegionMethod,
};

fn canonical_request_json() -> serde_json::Value {
    serde_json::json!({
        "request_id": "req-001",
        "template_id": "template-a-v1",
        "recognition_rules": {
            "student_name": { "method": "ocr", "ocr_profile": "printed_text" },
            "choice_block_1_20": {
                "method": "omr",
                "layout": {
                    "question_count": 20,
                    "options": ["A", "B", "C", "D"],
                    "orientation": "vertical",
                    "multi_select": false,
                    "question_order": "top_to_bottom",
                    "option_order": "left_to_right",
                    "threshold_policy": "auto"
                }
            }
        },
        "sheets": [{
            "sheet_id": "sheet-001",
            "business_id": "biz-001",
            "oss_key": "answer-sheets/001.png",
            "regions": [
                { "region_id": "student_name", "region_type": "student_name", "method": "ocr", "region": { "x": 10.0, "y": 20.0, "width": 30.0, "height": 40.0 } },
                { "region_id": "choices", "region_type": "choice_block_1_20", "method": "omr", "region": { "x": 100.0, "y": 200.0, "width": 300.0, "height": 400.0 } }
            ]
        }]
    })
}

#[test]
fn canonical_batch_request_deserializes_and_validates() {
    let request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    assert_eq!(request.request_id, "req-001");
    assert_eq!(request.template_id, "template-a-v1");
    assert_eq!(request.sheets[0].business_id.as_deref(), Some("biz-001"));
    assert_eq!(request.sheets[0].regions[1].method, RegionMethod::Omr);
    validate_region_batch_request(&request, RegionBatchLimits::default()).unwrap();
}

#[test]
fn unknown_top_level_field_is_rejected() {
    let mut value = canonical_request_json();
    value.as_object_mut().unwrap().insert("secret_id".into(), serde_json::json!("bad"));
    let error = serde_json::from_value::<RegionBatchRequest>(value).unwrap_err();
    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn duplicate_sheet_id_is_rejected_before_processing() {
    let mut request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    let clone = request.sheets[0].clone();
    request.sheets.push(clone);
    let error = validate_region_batch_request(&request, RegionBatchLimits::default()).unwrap_err();
    assert_eq!(error.code(), "duplicate_sheet_id");
}

#[test]
fn duplicate_region_id_within_sheet_is_rejected_before_processing() {
    let mut request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    request.sheets[0].regions[1].region_id = "student_name".to_string();
    let error = validate_region_batch_request(&request, RegionBatchLimits::default()).unwrap_err();
    assert_eq!(error.code(), "duplicate_region_id");
}

#[test]
fn invalid_region_geometry_is_rejected() {
    let mut request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    request.sheets[0].regions[0].region.width = 0.0;
    let error = validate_region_batch_request(&request, RegionBatchLimits::default()).unwrap_err();
    assert_eq!(error.code(), "invalid_region_geometry");
}

#[test]
fn request_limits_are_enforced() {
    let request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    let error = validate_region_batch_request(
        &request,
        RegionBatchLimits { max_sheets_per_request: 0, max_regions_per_sheet: 100 },
    ).unwrap_err();
    assert_eq!(error.code(), "too_many_sheets");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p vision-service --test region_api_contract --locked
```

Expected: FAIL because `region_api` module and DTOs do not exist.

- [ ] **Step 3: Implement minimal DTOs and validation**

Create `services/vision-service/src/region_api.rs` with:

- `RegionBatchRequest`
- `RegionBatchSheet`
- `RegionBatchRegion`
- `RegionRecognitionRules`
- `RegionRule`
- `OcrRegionRule`
- `OmrRegionRule`
- `OmrLayoutRule`
- `RegionMethod`
- `RegionRect`
- `RegionBatchLimits`
- `RegionApiValidationError`
- `validate_region_batch_request`

Use `#[serde(deny_unknown_fields)]` on every struct and `#[serde(rename_all = "snake_case")]` on enums. `RegionRect` should use `f32` fields named `x`, `y`, `width`, and `height`.

Validation behavior:

- non-empty `request_id`
- non-empty `template_id`
- sheet count `<= max_sheets_per_request`
- non-empty unique `sheet_id`
- non-empty `oss_key`
- non-empty region list
- region count `<= max_regions_per_sheet`
- non-empty unique `region_id`
- non-empty `region_type`
- positive finite rectangle fields
- request rule method must match the nested rule method when a nested rule exists

Modify `services/vision-service/src/lib.rs` to include:

```rust
pub mod region_api;
```

- [ ] **Step 4: Run test to verify it passes**

Run:

```bash
rtk cargo test -p vision-service --test region_api_contract --locked
```

Expected: PASS, all contract tests pass.

- [ ] **Step 5: Run focused package tests**

Run:

```bash
rtk cargo test -p vision-service --locked
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add services/vision-service/src/lib.rs \
        services/vision-service/src/region_api.rs \
        services/vision-service/tests/region_api_contract.rs
git commit -m "feat: add batch region API contract"
```

---

## Task 2: Region Recognition Config and Rule Registry

**Files:**
- Modify: `services/vision-service/src/config.rs`
- Create: `services/vision-service/src/region_rules.rs`
- Modify: `services/vision-service/src/lib.rs`
- Test: `services/vision-service/tests/region_rules.rs`

- [ ] **Step 1: Write failing config and rule precedence tests**

Create tests that prove strict TOML parses `[region_recognition]`, registry TOML rejects unknown fields, request rules are preferred when allowed, registry rules are used when request rules are absent, and missing rules are reported.

Essential assertions:

```rust
use vision_service::config::ServiceConfig;
use vision_service::region_api::{RegionMethod, RegionRule};
use vision_service::region_rules::{resolve_region_rule, RegionRuleRegistry, RuleSource};

#[test]
fn service_config_parses_region_recognition_defaults_and_overrides() {
    let dir = tempfile::tempdir().unwrap();
    let config_path = dir.path().join("vision.toml");
    std::fs::write(&config_path, r#"
        [region_recognition]
        enabled = true
        max_sheets_per_request = 25
        max_regions_per_sheet = 80
        max_source_image_bytes_in_memory = 1048576
        max_batch_bytes_in_memory = 8388608
        max_concurrent_sheets = 2
        temp_dir = "/tmp/edufusion-test/regions"
        archive_prefix = "vision/region-archive/"
        rule_registry_path = "/etc/edufusion/region-rules.toml"
        allow_request_rules = true
        prefer_request_rules = true
    "#).unwrap();

    let config = ServiceConfig::from_args(["vision-service", "--config", config_path.to_str().unwrap()]).unwrap();
    assert!(config.region_recognition.enabled);
    assert_eq!(config.region_recognition.max_sheets_per_request, 25);
    assert_eq!(config.region_recognition.archive_prefix, "vision/region-archive/");
}

#[test]
fn request_rule_is_preferred_over_registry_rule() {
    let request_rule = RegionRule::ocr("printed_text");
    let registry = RegionRuleRegistry::from_toml_str(r#"
        [[templates]]
        template_id = "template-a-v1"
        [templates.rules.student_name]
        method = "ocr"
        ocr_profile = "registry_text"
    "#).unwrap();

    let resolved = resolve_region_rule(
        "template-a-v1",
        "student_name",
        Some(&request_rule),
        &registry,
        true,
        true,
    ).unwrap();
    assert_eq!(resolved.source, RuleSource::Request);
    assert_eq!(resolved.rule.method(), RegionMethod::Ocr);
}

#[test]
fn registry_rule_is_used_when_request_rule_is_absent() {
    let registry = RegionRuleRegistry::from_toml_str(r#"
        [[templates]]
        template_id = "template-a-v1"
        [templates.rules.choice_block]
        method = "omr"
        question_count = 2
        options = ["A", "B"]
        orientation = "vertical"
        multi_select = false
        question_order = "top_to_bottom"
        option_order = "left_to_right"
        threshold_policy = "auto"
    "#).unwrap();
    let resolved = resolve_region_rule("template-a-v1", "choice_block", None, &registry, true, true).unwrap();
    assert_eq!(resolved.source, RuleSource::Registry);
}

#[test]
fn missing_rule_is_reported() {
    let registry = RegionRuleRegistry::empty();
    let error = resolve_region_rule("template-a-v1", "missing", None, &registry, true, true).unwrap_err();
    assert_eq!(error.code(), "missing_rule");
}
```

- [ ] **Step 2: Run test to verify it fails**

```bash
rtk cargo test -p vision-service --test region_rules --locked
```

Expected: FAIL because config fields and registry module do not exist.

- [ ] **Step 3: Add config fields**

Add `RegionRecognitionConfig` to `ServiceConfig` with defaults:

- `enabled = false`
- `max_sheets_per_request = 50`
- `max_regions_per_sheet = 100`
- `max_source_image_bytes_in_memory = 10 * 1024 * 1024`
- `max_batch_bytes_in_memory = 64 * 1024 * 1024`
- `max_concurrent_sheets = 4`
- `temp_dir = std::env::temp_dir().join("edufusion").join("vision-service").join("regions")`
- `archive_prefix = "vision/region-archive/"`
- `rule_registry_path = None`
- `allow_request_rules = true`
- `prefer_request_rules = true`

Add strict file config structs for `[region_recognition]`. Validation should reject zero limits and empty archive prefix when region recognition is enabled.

- [ ] **Step 4: Add registry loader and resolver**

Create `region_rules.rs` with:

- `RegionRuleRegistry::empty()`
- `RegionRuleRegistry::from_toml_str(&str)`
- `RegionRuleRegistry::from_toml_file(&Path)`
- `resolve_region_rule(template_id, region_type, request_rule, registry, allow_request_rules, prefer_request_rules)`
- `ResolvedRegionRule { source, rule }`
- `RuleSource::{Request, Registry}` serialized as snake_case later by response mapping
- `RegionRuleError` with `code()` returning stable strings

Use `serde(deny_unknown_fields)` for registry TOML structs. Convert registry entries into the same `RegionRule` model used by request rules.

- [ ] **Step 5: Run tests**

```bash
rtk cargo test -p vision-service --test region_rules --locked
rtk cargo test -p vision-service --test region_api_contract --locked
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add services/vision-service/src/config.rs \
        services/vision-service/src/lib.rs \
        services/vision-service/src/region_rules.rs \
        services/vision-service/tests/region_rules.rs
git commit -m "feat: add region rule registry config"
```

---

## Task 3: COS Upload Support and Archive Key Normalization

**Files:**
- Modify: `services/vision-service/src/cos.rs`
- Test: existing unit tests in `cos.rs` or create `services/vision-service/tests/cos_archive.rs`

- [ ] **Step 1: Write failing COS upload tests**

Add a fake `CosObjectClient` test that records `put_object` calls. Test that `CosObjectStore::put_object("archive/a.png", bytes)` prefixes and normalizes keys. Test that keys containing `..` are rejected.

Key assertions:

```rust
#[tokio::test]
async fn put_object_uses_normalized_prefixed_key() {
    let client = RecordingCosClient::default();
    let store = CosObjectStore::from_client(cos_config_with_prefix("vision"), client.clone());
    store.put_object("archive/a.png", b"png").await.unwrap();
    assert_eq!(client.puts(), vec![("vision/archive/a.png".to_string(), b"png".to_vec())]);
}

#[tokio::test]
async fn put_object_rejects_parent_segments() {
    let client = RecordingCosClient::default();
    let store = CosObjectStore::from_client(cos_config_with_prefix("vision"), client);
    let error = store.put_object("../bad.png", b"png").await.unwrap_err();
    assert!(error.to_string().contains(".."));
}
```

- [ ] **Step 2: Run tests to verify failure**

```bash
rtk cargo test -p vision-service cos --locked
```

Expected: FAIL because `put_object` does not exist.

- [ ] **Step 3: Implement upload support**

Extend `CosObjectClient` with:

```rust
async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String>;
```

Implement it for `TencentCosObjectClient` using `ObjectClient::put_object` or the SDK equivalent. Add `CosObjectStore::put_object` with the same prefix normalization path as reads.

- [ ] **Step 4: Run tests**

```bash
rtk cargo test -p vision-service cos --locked
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add services/vision-service/src/cos.rs
git commit -m "feat: add COS object upload support"
```

---

## Task 4: Region Image Loading, Bounds Check, Crop, and PNG Encoding

**Files:**
- Create: `services/vision-service/src/region_image.rs`
- Modify: `services/vision-service/src/lib.rs`
- Test: `services/vision-service/tests/region_image.rs`

- [ ] **Step 1: Write failing image crop tests**

Create tests that decode PNG bytes to a gray image, crop exact integer pixel bounds, reject out-of-bounds rectangles, and encode crop PNG bytes that can be decoded again.

Required test cases:

```rust
use fusion_core::ImageSize;
use omr_engine::GrayImageBuffer;
use vision_service::region_api::RegionRect;
use vision_service::region_image::{crop_gray_region, decode_source_image, encode_gray_png_bytes};

#[test]
fn crops_requested_region_pixels() {
    let image = GrayImageBuffer::new(
        ImageSize { width: 4, height: 3 },
        vec![
            1, 2, 3, 4,
            5, 6, 7, 8,
            9, 10, 11, 12,
        ],
    ).unwrap();
    let crop = crop_gray_region(&image, RegionRect { x: 1.0, y: 1.0, width: 2.0, height: 2.0 }).unwrap();
    assert_eq!(crop.size(), ImageSize { width: 2, height: 2 });
    assert_eq!(crop.pixels(), &[6, 7, 10, 11]);
}

#[test]
fn rejects_region_outside_source_image() {
    let image = GrayImageBuffer::filled(10, 10, 200).unwrap();
    let error = crop_gray_region(&image, RegionRect { x: 9.0, y: 9.0, width: 2.0, height: 1.0 }).unwrap_err();
    assert!(error.to_string().contains("outside image bounds"));
}

#[test]
fn encoded_crop_png_round_trips() {
    let image = GrayImageBuffer::filled(2, 2, 88).unwrap();
    let bytes = encode_gray_png_bytes(&image).unwrap();
    let decoded = decode_source_image(&bytes).unwrap();
    assert_eq!(decoded.size(), ImageSize { width: 2, height: 2 });
    assert_eq!(decoded.pixels(), &[88, 88, 88, 88]);
}
```

- [ ] **Step 2: Run test to verify it fails**

```bash
rtk cargo test -p vision-service --test region_image --locked
```

Expected: FAIL because `region_image` does not exist.

- [ ] **Step 3: Implement image helpers**

Create `region_image.rs` with:

- `decode_source_image(bytes: &[u8]) -> FusionResult<GrayImageBuffer>` delegating to `omr_engine::image_io::decode_gray_image_bytes`
- `crop_gray_region(image: &GrayImageBuffer, rect: RegionRect) -> FusionResult<GrayImageBuffer>`
- `encode_gray_png_bytes(image: &GrayImageBuffer) -> FusionResult<Vec<u8>>`

Coordinate policy:

- Round `x` and `y` down with `floor()`.
- Round right/bottom edges up with `ceil()`.
- Reject non-finite or non-positive rects.
- Reject any crop outside image bounds.
- Preserve original-image pixel coordinate semantics.

Add `image = { workspace = true }` to `services/vision-service/Cargo.toml` if needed for PNG encoding.

- [ ] **Step 4: Run tests**

```bash
rtk cargo test -p vision-service --test region_image --locked
rtk cargo test -p vision-service --locked
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add services/vision-service/Cargo.toml \
        services/vision-service/src/lib.rs \
        services/vision-service/src/region_image.rs \
        services/vision-service/tests/region_image.rs
git commit -m "feat: add region image crop helpers"
```

---

## Task 5: Batch Region Recognition Orchestrator with Fake Object Store

**Files:**
- Create: `services/vision-service/src/region_recognition.rs`
- Modify: `services/vision-service/src/lib.rs`
- Test: `services/vision-service/tests/region_recognition.rs`

- [ ] **Step 1: Write failing orchestration tests**

Create fake object store and fake recognizers. Tests must prove:

1. One batch with two sheets returns per-sheet `business_id`.
2. Source image is fetched once per sheet.
3. Each requested region is cropped and archived under deterministic COS keys.
4. Request rule source is reported as `request` when present.
5. Registry fallback source is reported as `registry` when request rule is absent.
6. Missing rules fail only that region and produce a partial batch status.
7. A failed sheet image read fails that sheet without failing other sheets.

Response shape assertions should include:

```rust
assert_eq!(response.request_id, "req-001");
assert_eq!(response.template_id, "template-a-v1");
assert_eq!(response.status.as_str(), "partial_succeeded");
assert_eq!(response.sheets[0].business_id.as_deref(), Some("biz-001"));
assert_eq!(response.sheets[0].regions[0].archive.artifact_type.as_str(), "crop_png");
assert!(response.sheets[0].regions[0].archive.oss_key.contains("req-001/template-a-v1/sheet-001/student_name.png"));
```

- [ ] **Step 2: Run test to verify it fails**

```bash
rtk cargo test -p vision-service --test region_recognition --locked
```

Expected: FAIL because orchestrator does not exist.

- [ ] **Step 3: Define orchestration interfaces and response DTOs**

In `region_recognition.rs`, add:

- `RegionRecognitionService<S, O>` generic over object store and OCR backend or recognizer traits
- `RegionObjectStore` trait with async `get_object_bytes` and `put_object`
- `RegionOcrRecognizer` trait returning service response OCR data
- `RegionOmrRecognizer` trait returning service response OMR data
- `RegionBatchResponse`
- `RegionSheetResponse`
- `RegionRecognitionResult`
- `RegionArchiveRef`
- `RegionError`
- `RegionWarning`
- `BatchStatus::{Succeeded, PartialSucceeded, Failed}`
- `SheetStatus::{Succeeded, PartialSucceeded, Failed}`
- `RegionStatus::{Succeeded, Failed}`

Use stable snake_case serialization for all enums. Make `as_str()` helpers for tests.

- [ ] **Step 4: Implement orchestration logic**

Algorithm:

1. Validate request using `RegionBatchLimits` derived from config.
2. Resolve a `RegionRuleRegistry` once per batch.
3. For each sheet:
   - fetch image bytes from object store by `oss_key`
   - decode gray image
   - for each region:
     - resolve rule by `region_type` with request precedence
     - crop original image by pixel rect
     - encode crop PNG bytes
     - upload archive object using key pattern:
       `archive_prefix/request_id/template_id/sheet_id/region_id.png`
     - dispatch OCR or OMR based on region method
     - include rule source and archive ref in result
4. Convert errors to region or sheet errors with stable `code` values.
5. Compute sheet and batch status from children.

Initial OCR recognizer may use `ocr_runtime::NoopOcrBackend` by default in production wiring, but orchestration tests should use fake recognizers. Initial OMR recognizer may derive bubble specs from layout by evenly partitioning the crop for tests. Keep OMR layout simple and deterministic because Phase 1.12 scope is service-side region flow, not perfect bubble inference.

- [ ] **Step 5: Run tests**

```bash
rtk cargo test -p vision-service --test region_recognition --locked
rtk cargo test -p vision-service --locked
```

Expected: PASS.

- [ ] **Step 6: Commit**

```bash
git add services/vision-service/src/lib.rs \
        services/vision-service/src/region_recognition.rs \
        services/vision-service/tests/region_recognition.rs
git commit -m "feat: orchestrate batch region recognition"
```

---

## Task 6: HTTP Route `/v1/answer-sheet-regions:recognize`

**Files:**
- Modify: `services/vision-service/src/server/mod.rs`
- Modify: `services/vision-service/src/server/handlers.rs`
- Modify: `services/vision-service/src/server/reqsp.rs` if route-local wrappers are needed
- Test: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Write failing HTTP tests**

Create tests using `tower::ServiceExt` that assert:

- route exists at `POST /v1/answer-sheet-regions:recognize`
- malformed JSON returns JSON HTTP error, not plain text
- unknown fields return 400 JSON error
- valid request with missing registry rule returns 200 with `partial_succeeded` and region error `missing_rule` when fake/default registry is empty

The route test should use `build_router()` if state-free. If service state is needed, introduce `build_router_with_state(state)` and keep `build_router()` as default.

- [ ] **Step 2: Run test to verify it fails**

```bash
rtk cargo test -p vision-service --test region_http --locked
```

Expected: FAIL because route is not registered.

- [ ] **Step 3: Add route constant and handler**

Prefer a service-local route constant:

```rust
pub const RECOGNIZE_ANSWER_SHEET_REGIONS_PATH: &str = "/v1/answer-sheet-regions:recognize";
```

Register:

```rust
.route(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, post(handlers::recognize_answer_sheet_regions))
```

Handler requirements:

- Accept strict `Json<RegionBatchRequest>`.
- Return JSON errors for extractor failures.
- Use config defaults and an empty registry when no registry is configured.
- If COS is disabled or unavailable in the default no-state router, return a structured sheet or batch error rather than panicking.
- Do not log request bodies or secrets.

- [ ] **Step 4: Run tests**

```bash
rtk cargo test -p vision-service --test region_http --locked
rtk cargo test -p vision-service --test region_recognition --locked
rtk cargo test -p vision-service --locked
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add services/vision-service/src/server/mod.rs \
        services/vision-service/src/server/handlers.rs \
        services/vision-service/src/server/reqsp.rs \
        services/vision-service/tests/region_http.rs
git commit -m "feat: expose batch region recognition route"
```

---

## Task 7: Documentation, Examples, and Safety Gates

**Files:**
- Modify: `docs/40-services/vision-service/README.md`
- Modify: `docs/README.md` only if adding a new section link is necessary
- Optional create: `services/vision-service/examples/region-recognition-request.json` only if it contains no secrets and uses fake OSS keys

- [ ] **Step 1: Write docs update**

Document:

- `POST /v1/answer-sheet-regions:recognize`
- top-level batch `template_id`
- per-sheet `business_id`
- `sheets[].oss_key` as COS object key only
- request `recognition_rules` precedence over registry fallback
- missing rule behavior
- crop archive key shape
- memory/spill strategy config knobs
- no COS secrets in request/TOML/examples
- no built-in model download behavior

Include a compact request example and partial-success response example. Use fake keys and fake IDs only.

- [ ] **Step 2: Run docs safety scans**

```bash
python3 - <<'PY'
from pathlib import Path
bad=[]
for p in [Path('docs/40-services/vision-service/README.md')]:
    text=p.read_text()
    forbidden = ['EDUFUSION_COS_SECRET_ID=', 'EDUFUSION_COS_SECRET_KEY=', 'secret_id =', 'secret_key =']
    forbidden.extend(['TO' + 'DO', 'TB' + 'D'])
    for token in forbidden:
        if token in text:
            bad.append((str(p), token))
if bad:
    raise SystemExit(f'docs_safety_failed={bad}')
print('docs_safety=ok')
PY
python3 scripts/check_markdown_links.py
rtk git diff --check
```

Expected:

- `docs_safety=ok`
- `markdown_links=ok`
- diff check exits 0

- [ ] **Step 3: Commit**

```bash
git add docs/40-services/vision-service/README.md docs/README.md services/vision-service/examples/region-recognition-request.json
git commit -m "docs: document batch region recognition"
```

If the optional example file is not created, omit it from `git add`.

---

## Task 8: Final Verification and Boundary Review

**Files:**
- No production edits expected unless verification fails.

- [ ] **Step 1: Run formatting and package tests**

```bash
rtk cargo fmt --check
rtk cargo test -p vision-service --locked
rtk cargo test -p fusion-api --test service --locked
rtk cargo test --workspace --locked
```

Expected:

- formatting passes
- vision-service tests pass
- fusion-api service tests pass
- workspace tests pass

- [ ] **Step 2: Run feature-gated smoke tests**

```bash
rtk cargo test -p vision-service --features franken-ocr --locked
```

Expected: PASS. If local franken OCR native dependencies are unavailable, record the exact blocker and run at least:

```bash
rtk cargo test -p vision-service --no-default-features --locked
```

- [ ] **Step 3: Run security and boundary greps**

```bash
python3 - <<'PY'
from pathlib import Path
checks = {
    'cos_secret_id_assignment': ['EDUFUSION_COS_SECRET_ID=', 'secret_id ='],
    'cos_secret_key_assignment': ['EDUFUSION_COS_SECRET_KEY=', 'secret_key ='],
    'franken_pull_runtime': ['franken_ocr::dist::pull'],
    'focr_mutation': ['set_var("FOCR_', "set_var('FOCR_"],
}
roots = [Path('services/vision-service'), Path('crates')]
violations = []
for root in roots:
    for path in root.rglob('*'):
        if path.is_dir() or any(part in {'.git', 'target'} for part in path.parts):
            continue
        try:
            text = path.read_text(errors='ignore')
        except Exception:
            continue
        for name, needles in checks.items():
            for needle in needles:
                if needle in text:
                    violations.append((name, str(path), needle))
if violations:
    for item in violations:
        print(item)
    raise SystemExit('boundary_grep=failed')
print('boundary_grep=ok')
PY
python3 scripts/check_markdown_links.py
rtk git diff --check
```

Expected:

- `boundary_grep=ok`
- `markdown_links=ok`
- diff check exits 0

- [ ] **Step 4: Request code review**

Use `/requesting-code-review` before final closeout. Ask the reviewer to check:

- Phase 1.12 spec coverage
- no secret leakage
- request rule precedence and registry fallback
- batch/per-sheet/per-region partial status behavior
- crop archive upload path and key safety
- resource-first image loading behavior
- default build remains light

- [ ] **Step 5: Fix review findings if needed**

If review finds critical or important issues, use `/receiving-code-review`, write failing tests for each finding, fix, rerun targeted tests and final gates, then amend or add a focused fix commit.

- [ ] **Step 6: Final status and closeout commit if needed**

```bash
rtk git status --short
rtk git log --oneline -5
```

Expected: only known unrelated untracked files remain. If final review fixes produced unstaged changes, commit them with a focused message.

---

## Self-Review Checklist for Plan Execution

Before implementation starts, verify the plan itself:

- [ ] The plan maps every Phase 1.12 design requirement to at least one task.
- [ ] The plan contains no placeholder markers or vague future-work phrases.
- [ ] All file paths are under `services/vision-service`, `docs/`, or existing reusable crates already allowed by scope.
- [ ] DTO names, route path, status names, and rule precedence names are consistent across tasks.
- [ ] No task requires COS secrets in files, requests, responses, logs, examples, or tests.
- [ ] No task enables `franken-ocr` by default or adds model download behavior.
- [ ] Every implementation task has a RED command, GREEN command, and commit step.

