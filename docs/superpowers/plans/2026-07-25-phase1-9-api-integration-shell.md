# Phase 1.9 API Integration Shell Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a versioned, strict, compatibility-tested API integration shell for answer-sheet recognition without adding HTTP hosting, storage, business workflows, PDF ingestion, or real OCR dependencies.

**Architecture:** `fusion-api` owns public DTOs, stable error envelopes, and an in-process `AnswerSheetApiService` that delegates to `exam-runtime`. `fusion-sdk` remains a lightweight DTO builder over `fusion-api` types. Runtime recognition remains in `exam-runtime`, `answer-sheet-engine`, and `omr-engine`, with OMR/OCR dependency boundaries preserved by tests.

**Tech Stack:** Rust workspace, serde/serde_json, existing `fusion-core`, `exam-runtime`, `fusion-api`, `fusion-sdk`, cargo tests, docs markdown link checker.

---

## File structure

Create or modify these files during implementation:

- Modify: `crates/fusion-api/Cargo.toml`
  - Add `exam-runtime` as an integration-shell dependency.
- Modify: `crates/fusion-api/src/lib.rs`
  - Re-export new modules and keep public API version/status surface.
- Create: `crates/fusion-api/src/version.rs`
  - Own `ApiVersion` serde behavior and endpoint path constant.
- Create: `crates/fusion-api/src/error.rs`
  - Own stable public error codes, details, error envelope, and runtime error mapping.
- Modify: `crates/fusion-api/src/answer_sheet.rs`
  - Replace loose DTOs with strict versioned request/response/result DTOs and mapping helpers.
- Create: `crates/fusion-api/src/service.rs`
  - Own the in-process answer-sheet API service and local file resolver.
- Create: `crates/fusion-api/tests/compatibility.rs`
  - Cover canonical request/success/error JSON and strict unknown-field rejection.
- Create: `crates/fusion-api/tests/service.rs`
  - Cover file-backed service success and error-code mapping.
- Modify: `crates/fusion-sdk/src/answer_sheet.rs`
  - Update builder to emit canonical versioned requests and path constants from API.
- Create: `crates/fusion-sdk/tests/answer_sheet_builder.rs`
  - Cover SDK/API canonical request compatibility.
- Create: `examples/api-recognize-answer-sheet.rs`
  - Demonstrate builder + in-process service + stable JSON output using committed fixtures.
- Create: `docs/20-modules/fusion-api/README.md`
  - Document DTOs, service boundary, endpoint path, and error codes.
- Create: `docs/20-modules/fusion-sdk/README.md`
  - Document SDK builder usage and current non-HTTP scope.
- Create: `docs/30-phases/phase1-9-api-integration-shell/design.md`
  - Phase-facing summary that links to the superpowers design spec.
- Modify: `docs/README.md`
  - Link Phase 1.9 design and implementation plan.

---

### Task 1: Versioned strict API DTOs

**Files:**
- Create: `crates/fusion-api/src/version.rs`
- Modify: `crates/fusion-api/src/lib.rs`
- Modify: `crates/fusion-api/src/answer_sheet.rs`
- Test: `crates/fusion-api/tests/compatibility.rs`

- [ ] **Step 1: Write failing compatibility tests for version and canonical request JSON**

Create `crates/fusion-api/tests/compatibility.rs` with this initial content:

```rust
use fusion_api::answer_sheet::{
    RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest,
    RecognizeAnswerSheetOcrApiMode, RecognizeAnswerSheetOcrApiOptions,
};
use fusion_api::version::{ApiVersion, RECOGNIZE_ANSWER_SHEET_PATH};
use serde_json::json;

#[test]
fn api_version_serializes_as_v1() {
    assert_eq!(serde_json::to_value(ApiVersion::V1).unwrap(), json!("v1"));
    assert_eq!(RECOGNIZE_ANSWER_SHEET_PATH, "/v1/answer-sheets:recognize");
}

#[test]
fn canonical_recognition_request_json_is_stable() {
    let request = RecognizeAnswerSheetApiRequest {
        api_version: ApiVersion::V1,
        request_id: "req-001".to_string(),
        template_ref: "fixtures/template.json".to_string(),
        image_ref: "fixtures/sheet.png".to_string(),
        options: RecognizeAnswerSheetApiOptions {
            save_marked_image: true,
            save_normalized_image: true,
            include_debug: false,
            review_confidence_threshold: 0.85,
            ocr: RecognizeAnswerSheetOcrApiOptions {
                mode: RecognizeAnswerSheetOcrApiMode::Disabled,
                required: false,
                regions: Vec::new(),
            },
        },
    };

    let value = serde_json::to_value(&request).unwrap();

    assert_eq!(
        value,
        json!({
            "api_version": "v1",
            "request_id": "req-001",
            "template_ref": "fixtures/template.json",
            "image_ref": "fixtures/sheet.png",
            "options": {
                "save_marked_image": true,
                "save_normalized_image": true,
                "include_debug": false,
                "review_confidence_threshold": 0.85,
                "ocr": {
                    "mode": "disabled",
                    "required": false,
                    "regions": []
                }
            }
        })
    );
}

#[test]
fn unknown_request_fields_are_rejected() {
    let json = r#"{
      "api_version": "v1",
      "request_id": "req-001",
      "template_ref": "fixtures/template.json",
      "image_ref": "fixtures/sheet.png",
      "unexpected": true,
      "options": {
        "save_marked_image": true,
        "save_normalized_image": true,
        "include_debug": false,
        "review_confidence_threshold": 0.85,
        "ocr": { "mode": "disabled", "required": false, "regions": [] }
      }
    }"#;

    let error = serde_json::from_str::<RecognizeAnswerSheetApiRequest>(json)
        .expect_err("unknown top-level field should fail");
    assert!(error.to_string().contains("unknown field"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p fusion-api --test compatibility api_version_serializes_as_v1 canonical_recognition_request_json_is_stable unknown_request_fields_are_rejected
```

Expected: FAIL because `fusion_api::version`, OCR API option DTOs, and strict request fields do not exist yet.

- [ ] **Step 3: Add `version.rs`**

Create `crates/fusion-api/src/version.rs`:

```rust
use serde::{Deserialize, Serialize};

pub const RECOGNIZE_ANSWER_SHEET_PATH: &str = "/v1/answer-sheets:recognize";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiVersion {
    V1,
}

impl ApiVersion {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "v1",
        }
    }
}
```

- [ ] **Step 4: Update `lib.rs` module exports**

Replace `crates/fusion-api/src/lib.rs` with:

```rust
//! API model and in-process service boundary for EduFusion services.

pub mod answer_sheet;
pub mod error;
pub mod service;
pub mod version;

pub use version::ApiVersion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    NeedsReview,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_version_starts_at_v1() {
        assert_eq!(ApiVersion::V1.as_str(), "v1");
    }
}
```

- [ ] **Step 5: Replace public request DTOs in `answer_sheet.rs`**

Replace the top request/options section of `crates/fusion-api/src/answer_sheet.rs` with strict versioned DTOs. Keep existing answer/evidence/quality structs for now, but add `#[serde(deny_unknown_fields)]` to all public structs in the file.

```rust
use crate::version::ApiVersion;
use fusion_core::{ImageArtifact, ImageSize, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiRequest {
    pub api_version: ApiVersion,
    pub request_id: String,
    pub template_ref: String,
    pub image_ref: String,
    pub options: RecognizeAnswerSheetApiOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiOptions {
    pub save_marked_image: bool,
    pub save_normalized_image: bool,
    pub include_debug: bool,
    pub review_confidence_threshold: f32,
    pub ocr: RecognizeAnswerSheetOcrApiOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetOcrApiOptions {
    pub mode: RecognizeAnswerSheetOcrApiMode,
    pub required: bool,
    pub regions: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecognizeAnswerSheetOcrApiMode {
    Disabled,
}

impl Default for RecognizeAnswerSheetApiOptions {
    fn default() -> Self {
        Self {
            save_marked_image: true,
            save_normalized_image: true,
            include_debug: false,
            review_confidence_threshold: 0.85,
            ocr: RecognizeAnswerSheetOcrApiOptions {
                mode: RecognizeAnswerSheetOcrApiMode::Disabled,
                required: false,
                regions: Vec::new(),
            },
        }
    }
}
```

Update the existing unit test in `answer_sheet.rs` so it constructs `template_ref` rather than `template_id`, includes `api_version`, `request_id`, and asserts `template_ref` plus `review_confidence_threshold` appear in JSON.

- [ ] **Step 6: Run targeted test to verify it passes**

Run:

```bash
rtk cargo test -p fusion-api --test compatibility api_version_serializes_as_v1 canonical_recognition_request_json_is_stable unknown_request_fields_are_rejected
```

Expected: PASS for all three tests.

- [ ] **Step 7: Commit Task 1**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p fusion-api
rtk git status --short
rtk git add crates/fusion-api/src/lib.rs crates/fusion-api/src/version.rs crates/fusion-api/src/answer_sheet.rs crates/fusion-api/tests/compatibility.rs
rtk git commit -m "feat: version answer sheet api dto contract"
```

Expected: format passes, fusion-api tests pass, staged files are only Task 1 files, commit succeeds.


### Task 2: Stable API error envelopes

**Files:**
- Create: `crates/fusion-api/src/error.rs`
- Modify: `crates/fusion-api/src/answer_sheet.rs`
- Test: `crates/fusion-api/tests/compatibility.rs`

- [ ] **Step 1: Add failing compatibility tests for error JSON**

Append to `crates/fusion-api/tests/compatibility.rs`:

```rust
use fusion_api::answer_sheet::RecognizeAnswerSheetApiEnvelope;
use fusion_api::error::{ApiError, ApiErrorCode, ApiErrorDetail};
use fusion_api::TaskStatus;

#[test]
fn unsupported_api_version_error_json_is_stable() {
    let envelope: RecognizeAnswerSheetApiEnvelope = RecognizeAnswerSheetApiEnvelope::failure(
        ApiVersion::V1,
        "req-unsupported",
        ApiError {
            code: ApiErrorCode::UnsupportedApiVersion,
            message: "unsupported api_version: v9".to_string(),
            details: vec![ApiErrorDetail {
                path: "$.api_version".to_string(),
                message: "expected v1".to_string(),
            }],
        },
    );

    let value = serde_json::to_value(&envelope).unwrap();

    assert_eq!(
        value,
        json!({
            "api_version": "v1",
            "request_id": "req-unsupported",
            "status": "failed",
            "result": null,
            "error": {
                "code": "unsupported_api_version",
                "message": "unsupported api_version: v9",
                "details": [{
                    "path": "$.api_version",
                    "message": "expected v1"
                }]
            }
        })
    );
}

#[test]
fn error_codes_serialize_as_stable_snake_case() {
    assert_eq!(
        serde_json::to_value(ApiErrorCode::InvalidRequest).unwrap(),
        json!("invalid_request")
    );
    assert_eq!(
        serde_json::to_value(ApiErrorCode::TemplateNotFound).unwrap(),
        json!("template_not_found")
    );
    assert_eq!(
        serde_json::to_value(ApiErrorCode::ImageNotFound).unwrap(),
        json!("image_not_found")
    );
    assert_eq!(
        serde_json::to_value(TaskStatus::NeedsReview).unwrap(),
        json!("needs_review")
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p fusion-api --test compatibility unsupported_api_version_error_json_is_stable error_codes_serialize_as_stable_snake_case
```

Expected: FAIL because `fusion_api::error` and `RecognizeAnswerSheetApiEnvelope` are not implemented.

- [ ] **Step 3: Create stable public error DTOs**

Create `crates/fusion-api/src/error.rs`:

```rust
use fusion_core::{FusionError, FusionErrorKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiErrorCode {
    InvalidRequest,
    UnsupportedApiVersion,
    TemplateNotFound,
    TemplateInvalid,
    ImageNotFound,
    ImageInvalid,
    RecognitionFailed,
    InternalError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiErrorDetail {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiError {
    pub code: ApiErrorCode,
    pub message: String,
    pub details: Vec<ApiErrorDetail>,
}

impl ApiError {
    pub fn new(code: ApiErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: Vec::new(),
        }
    }

    pub fn with_detail(mut self, path: impl Into<String>, message: impl Into<String>) -> Self {
        self.details.push(ApiErrorDetail {
            path: path.into(),
            message: message.into(),
        });
        self
    }
}

pub fn map_runtime_error(error: FusionError, template_ref: &str, image_ref: &str) -> ApiError {
    let message = error.message().to_string();
    let code = match error.kind() {
        FusionErrorKind::InvalidInput if message.contains(template_ref) => ApiErrorCode::TemplateNotFound,
        FusionErrorKind::InvalidInput if message.contains(image_ref) => ApiErrorCode::ImageNotFound,
        FusionErrorKind::InvalidInput if message.contains("template") || message.contains("lint") => {
            ApiErrorCode::TemplateInvalid
        }
        FusionErrorKind::InvalidInput if message.contains("image") || message.contains("decode") => {
            ApiErrorCode::ImageInvalid
        }
        FusionErrorKind::RecognitionFailed => ApiErrorCode::RecognitionFailed,
        FusionErrorKind::InvalidInput => ApiErrorCode::InvalidRequest,
        _ => ApiErrorCode::InternalError,
    };

    ApiError::new(code, message)
}
```

If current `fusion_core::FusionErrorKind` variant names differ, inspect `crates/fusion-core/src/error.rs` and adjust the mapper to the actual names while preserving these public API codes.

- [ ] **Step 4: Add response envelope DTOs**

Append these structs and impls to `crates/fusion-api/src/answer_sheet.rs` after `ApiRecognitionQuality`:

```rust
use crate::error::ApiError;
use crate::TaskStatus;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiEnvelope {
    pub api_version: ApiVersion,
    pub request_id: String,
    pub status: TaskStatus,
    pub result: Option<RecognizeAnswerSheetApiResult>,
    pub error: Option<ApiError>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiResult {
    pub recognition_status: String,
    pub template_id: String,
    pub image: RecognizedImageRefs,
    pub answers: Vec<ApiFieldAnswer>,
    pub ocr_text: Vec<serde_json::Value>,
    pub quality: ApiRecognitionQuality,
    pub warnings: Vec<String>,
}

impl RecognizeAnswerSheetApiEnvelope {
    pub fn success(
        api_version: ApiVersion,
        request_id: impl Into<String>,
        status: TaskStatus,
        result: RecognizeAnswerSheetApiResult,
    ) -> Self {
        Self {
            api_version,
            request_id: request_id.into(),
            status,
            result: Some(result),
            error: None,
        }
    }

    pub fn failure(
        api_version: ApiVersion,
        request_id: impl Into<String>,
        error: ApiError,
    ) -> Self {
        Self {
            api_version,
            request_id: request_id.into(),
            status: TaskStatus::Failed,
            result: None,
            error: Some(error),
        }
    }
}
```

- [ ] **Step 5: Run targeted tests to verify they pass**

Run:

```bash
rtk cargo test -p fusion-api --test compatibility unsupported_api_version_error_json_is_stable error_codes_serialize_as_stable_snake_case
```

Expected: PASS.

- [ ] **Step 6: Commit Task 2**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p fusion-api
rtk git status --short
rtk git add crates/fusion-api/src/error.rs crates/fusion-api/src/answer_sheet.rs crates/fusion-api/tests/compatibility.rs
rtk git commit -m "feat: add stable api error envelopes"
```

Expected: format passes, fusion-api tests pass, staged files are only Task 2 files, commit succeeds.

---

### Task 3: Map runtime answer-sheet results to public API results

**Files:**
- Modify: `crates/fusion-api/Cargo.toml`
- Modify: `crates/fusion-api/src/answer_sheet.rs`
- Test: `crates/fusion-api/tests/compatibility.rs`

- [ ] **Step 1: Add failing compatibility test for success response JSON**

Append to `crates/fusion-api/tests/compatibility.rs`:

```rust
use answer_sheet_engine::aggregate::{BubbleEvidence, FieldAnswer, FieldAnswerStatus};
use exam_runtime::answer_sheet::{AnswerSheetRecognitionResult, AnswerSheetRecognitionStatus};
use fusion_api::answer_sheet::map_answer_sheet_runtime_result;
use fusion_core::{ImageArtifact, ImageArtifactType, Region};

#[test]
fn runtime_success_maps_to_stable_api_result_json() {
    let runtime = AnswerSheetRecognitionResult {
        status: AnswerSheetRecognitionStatus::Recognized,
        template_id: "template-v1".to_string(),
        answers: vec![FieldAnswer {
            field_label: "q1".to_string(),
            selected: vec!["A".to_string()],
            status: FieldAnswerStatus::Recognized,
            confidence: 0.97,
            evidence: vec![BubbleEvidence {
                value: Some("A".to_string()),
                region: Region { x: 1.0, y: 2.0, width: 3.0, height: 4.0 },
                mean_gray: Some(42.0),
                threshold: Some(100.0),
                confidence: 0.97,
            }],
        }],
        source_image: Some(ImageArtifact {
            artifact_ref: "sheet.png".to_string(),
            artifact_type: ImageArtifactType::Source,
        }),
        normalized_image: None,
        marked_image: None,
        warnings: Vec::new(),
    };

    let envelope = map_answer_sheet_runtime_result(ApiVersion::V1, "req-001", runtime);
    let value = serde_json::to_value(&envelope).unwrap();

    assert_eq!(value["api_version"], json!("v1"));
    assert_eq!(value["request_id"], json!("req-001"));
    assert_eq!(value["status"], json!("succeeded"));
    assert_eq!(value["error"], json!(null));
    assert_eq!(value["result"]["recognition_status"], json!("recognized"));
    assert_eq!(value["result"]["template_id"], json!("template-v1"));
    assert_eq!(value["result"]["image"]["source"], json!("sheet.png"));
    assert_eq!(value["result"]["answers"][0]["field_label"], json!("q1"));
    assert_eq!(value["result"]["answers"][0]["selected"], json!(["A"]));
    assert_eq!(value["result"]["ocr_text"], json!([]));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p fusion-api --test compatibility runtime_success_maps_to_stable_api_result_json
```

Expected: FAIL because `fusion-api` does not depend on runtime crates and mapping helper does not exist.

- [ ] **Step 3: Add integration-shell dependencies**

Modify `crates/fusion-api/Cargo.toml` dependencies:

```toml
[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine" }
exam-runtime = { path = "../exam-runtime" }
fusion-core = { path = "../fusion-core" }
serde = { workspace = true }
serde_json = { workspace = true }
```

- [ ] **Step 4: Add runtime result mapping helper**

Add to `crates/fusion-api/src/answer_sheet.rs`:

```rust
pub fn map_answer_sheet_runtime_result(
    api_version: ApiVersion,
    request_id: impl Into<String>,
    result: exam_runtime::answer_sheet::AnswerSheetRecognitionResult,
) -> RecognizeAnswerSheetApiEnvelope {
    let status = match result.status {
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::NeedsReview => TaskStatus::NeedsReview,
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::Failed
        | exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::TemplateMismatch
        | exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::MarkerNotFound => TaskStatus::Failed,
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::Recognized
        | exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::RecognizedWithWarnings => {
            TaskStatus::Succeeded
        }
    };

    let api_result = RecognizeAnswerSheetApiResult {
        recognition_status: serde_json::to_value(&result.status)
            .ok()
            .and_then(|value| value.as_str().map(str::to_string))
            .unwrap_or_else(|| "failed".to_string()),
        template_id: result.template_id,
        image: RecognizedImageRefs {
            source: result
                .source_image
                .as_ref()
                .map(|artifact| artifact.artifact_ref.clone())
                .unwrap_or_default(),
            normalized_image: result.normalized_image,
            marked_image: result.marked_image,
        },
        answers: result
            .answers
            .into_iter()
            .map(|answer| ApiFieldAnswer {
                field_label: answer.field_label,
                selected: answer.selected,
                status: serde_json::to_value(&answer.status)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_string))
                    .unwrap_or_else(|| "failed".to_string()),
                confidence: answer.confidence,
                evidence: answer
                    .evidence
                    .into_iter()
                    .map(|evidence| ApiBubbleEvidence {
                        value: evidence.value,
                        region: evidence.region,
                        mean_gray: evidence.mean_gray,
                        threshold: evidence.threshold,
                        confidence: evidence.confidence,
                    })
                    .collect(),
            })
            .collect(),
        ocr_text: Vec::new(),
        quality: ApiRecognitionQuality {
            page_size: None,
            global_threshold: None,
            low_confidence_bubbles: 0,
            multi_marked_fields: Vec::new(),
            blank_fields: Vec::new(),
        },
        warnings: result.warnings,
    };

    RecognizeAnswerSheetApiEnvelope::success(api_version, request_id, status, api_result)
}
```

- [ ] **Step 5: Run targeted test to verify it passes**

Run:

```bash
rtk cargo test -p fusion-api --test compatibility runtime_success_maps_to_stable_api_result_json
```

Expected: PASS.

- [ ] **Step 6: Commit Task 3**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p fusion-api
rtk git status --short
rtk git add crates/fusion-api/Cargo.toml crates/fusion-api/src/answer_sheet.rs crates/fusion-api/tests/compatibility.rs
rtk git commit -m "feat: map runtime recognition to api result"
```

Expected: format passes, fusion-api tests pass, staged files are only Task 3 files, commit succeeds.


### Task 4: In-process answer-sheet API service shell

**Files:**
- Create: `crates/fusion-api/src/service.rs`
- Modify: `crates/fusion-api/src/lib.rs`
- Test: `crates/fusion-api/tests/service.rs`

- [ ] **Step 1: Write failing service tests**

Create `crates/fusion-api/tests/service.rs`:

```rust
use fusion_api::answer_sheet::{RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest};
use fusion_api::error::ApiErrorCode;
use fusion_api::service::AnswerSheetApiService;
use fusion_api::version::ApiVersion;
use fusion_api::TaskStatus;
use std::fs;
use std::path::PathBuf;

fn temp_path(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!("edufusion-phase19-{}-{}", std::process::id(), name));
    path
}

fn write_template() -> PathBuf {
    let path = temp_path("template.json");
    fs::write(
        &path,
        r#"{
          "template_id": "simple-choice-v1",
          "version": "1.0.0",
          "page": { "width": 40, "height": 20 },
          "defaults": { "bubble_width": 10.0, "bubble_height": 10.0, "empty_value": "" },
          "field_blocks": [{
            "block_id": "choice_block_1",
            "field_type": "single_choice",
            "field_labels": ["q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 15.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#,
    )
    .unwrap();
    path
}

fn write_png() -> PathBuf {
    let path = temp_path("sheet.png");
    let image = image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_fn(40, 20, |x, y| {
        if (5..15).contains(&x) && (5..15).contains(&y) {
            image::Luma([60])
        } else {
            image::Luma([220])
        }
    });
    image.save(&path).unwrap();
    path
}

fn request(template_path: &PathBuf, image_path: &PathBuf) -> RecognizeAnswerSheetApiRequest {
    RecognizeAnswerSheetApiRequest {
        api_version: ApiVersion::V1,
        request_id: "req-service".to_string(),
        template_ref: template_path.display().to_string(),
        image_ref: image_path.display().to_string(),
        options: RecognizeAnswerSheetApiOptions::default(),
    }
}

#[test]
fn file_service_recognizes_template_and_png() {
    let template_path = write_template();
    let image_path = write_png();

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_path, &image_path));

    fs::remove_file(template_path).unwrap();
    fs::remove_file(image_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Succeeded);
    assert!(envelope.error.is_none());
    let result = envelope.result.expect("result");
    assert_eq!(result.template_id, "simple-choice-v1");
    assert_eq!(result.answers[0].field_label, "q1");
    assert_eq!(result.answers[0].selected, vec!["A"]);
}

#[test]
fn file_service_maps_missing_template_to_template_not_found() {
    let image_path = write_png();
    let missing_template = temp_path("missing-template.json");

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&missing_template, &image_path));

    fs::remove_file(image_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::TemplateNotFound);
}

#[test]
fn file_service_maps_missing_image_to_image_not_found() {
    let template_path = write_template();
    let missing_image = temp_path("missing-image.png");

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_path, &missing_image));

    fs::remove_file(template_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::ImageNotFound);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p fusion-api --test service
```

Expected: FAIL because `AnswerSheetApiService` does not exist. If the test cannot import `image`, add `image = { workspace = true }` to `[dev-dependencies]` in `crates/fusion-api/Cargo.toml` during implementation.

- [ ] **Step 3: Implement local-file service shell**

Create `crates/fusion-api/src/service.rs`:

```rust
use crate::answer_sheet::{
    map_answer_sheet_runtime_result, RecognizeAnswerSheetApiEnvelope, RecognizeAnswerSheetApiRequest,
    RecognizeAnswerSheetOcrApiMode,
};
use crate::error::{map_runtime_error, ApiError, ApiErrorCode};
use exam_runtime::answer_sheet::{recognize_answer_sheet_files, RecognizeAnswerSheetFilesRequest};
use omr_engine::OmrOptions;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, Default)]
pub struct AnswerSheetApiService;

impl AnswerSheetApiService {
    pub fn local_files() -> Self {
        Self
    }

    pub fn recognize_answer_sheet(
        &self,
        request: RecognizeAnswerSheetApiRequest,
    ) -> RecognizeAnswerSheetApiEnvelope {
        if let Some(error) = validate_request(&request) {
            return RecognizeAnswerSheetApiEnvelope::failure(
                request.api_version,
                request.request_id,
                error,
            );
        }

        let template_ref = request.template_ref.clone();
        let image_ref = request.image_ref.clone();
        let runtime_request = RecognizeAnswerSheetFilesRequest {
            template_path: PathBuf::from(&request.template_ref),
            image_path: PathBuf::from(&request.image_ref),
            options: OmrOptions {
                review_confidence_threshold: request.options.review_confidence_threshold,
                save_marked_image: request.options.save_marked_image,
                save_normalized_image: request.options.save_normalized_image,
                ..Default::default()
            },
        };

        match recognize_answer_sheet_files(runtime_request) {
            Ok(result) => map_answer_sheet_runtime_result(request.api_version, request.request_id, result),
            Err(error) => RecognizeAnswerSheetApiEnvelope::failure(
                request.api_version,
                request.request_id,
                map_runtime_error(error, &template_ref, &image_ref),
            ),
        }
    }
}

fn validate_request(request: &RecognizeAnswerSheetApiRequest) -> Option<ApiError> {
    if request.request_id.trim().is_empty() {
        return Some(
            ApiError::new(ApiErrorCode::InvalidRequest, "request_id must not be empty")
                .with_detail("$.request_id", "must not be empty"),
        );
    }
    if request.template_ref.trim().is_empty() {
        return Some(
            ApiError::new(ApiErrorCode::InvalidRequest, "template_ref must not be empty")
                .with_detail("$.template_ref", "must not be empty"),
        );
    }
    if request.image_ref.trim().is_empty() {
        return Some(
            ApiError::new(ApiErrorCode::InvalidRequest, "image_ref must not be empty")
                .with_detail("$.image_ref", "must not be empty"),
        );
    }
    if !(0.0..=1.0).contains(&request.options.review_confidence_threshold) {
        return Some(
            ApiError::new(
                ApiErrorCode::InvalidRequest,
                "review_confidence_threshold must be between 0.0 and 1.0",
            )
            .with_detail("$.options.review_confidence_threshold", "must be between 0.0 and 1.0"),
        );
    }
    if request.options.ocr.mode != RecognizeAnswerSheetOcrApiMode::Disabled {
        return Some(
            ApiError::new(ApiErrorCode::InvalidRequest, "only disabled OCR mode is supported in Phase 1.9")
                .with_detail("$.options.ocr.mode", "expected disabled"),
        );
    }
    None
}
```

Add imports and dependencies if compile errors reveal exact existing type paths differ. Preserve the same public behavior and tests.

- [ ] **Step 4: Run service tests to verify they pass**

Run:

```bash
rtk cargo test -p fusion-api --test service
```

Expected: PASS.

- [ ] **Step 5: Commit Task 4**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p fusion-api
rtk git status --short
rtk git add crates/fusion-api/Cargo.toml crates/fusion-api/src/lib.rs crates/fusion-api/src/service.rs crates/fusion-api/tests/service.rs
rtk git commit -m "feat: add answer sheet api service shell"
```

Expected: format passes, fusion-api tests pass, staged files are only Task 4 files, commit succeeds.

---

### Task 5: SDK builder compatibility

**Files:**
- Modify: `crates/fusion-sdk/src/answer_sheet.rs`
- Test: `crates/fusion-sdk/tests/answer_sheet_builder.rs`

- [ ] **Step 1: Write failing SDK compatibility test**

Create `crates/fusion-sdk/tests/answer_sheet_builder.rs`:

```rust
use fusion_api::version::{ApiVersion, RECOGNIZE_ANSWER_SHEET_PATH};
use fusion_sdk::answer_sheet::RecognizeAnswerSheetBuilder;
use serde_json::json;

#[test]
fn sdk_builder_emits_canonical_api_request() {
    let request = RecognizeAnswerSheetBuilder::new("req-sdk", "template.json", "sheet.png")
        .review_confidence_threshold(0.72)
        .include_debug(true)
        .save_marked_image(false)
        .save_normalized_image(false)
        .build();

    assert_eq!(request.api_version, ApiVersion::V1);
    assert_eq!(request.request_id, "req-sdk");
    assert_eq!(fusion_sdk::answer_sheet::RECOGNIZE_ANSWER_SHEET_PATH, RECOGNIZE_ANSWER_SHEET_PATH);
    assert_eq!(
        serde_json::to_value(&request).unwrap(),
        json!({
            "api_version": "v1",
            "request_id": "req-sdk",
            "template_ref": "template.json",
            "image_ref": "sheet.png",
            "options": {
                "save_marked_image": false,
                "save_normalized_image": false,
                "include_debug": true,
                "review_confidence_threshold": 0.72,
                "ocr": { "mode": "disabled", "required": false, "regions": [] }
            }
        })
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p fusion-sdk --test answer_sheet_builder
```

Expected: FAIL because the builder still takes two arguments and emits the old request DTO.

- [ ] **Step 3: Update SDK builder**

Replace `crates/fusion-sdk/src/answer_sheet.rs` with:

```rust
use fusion_api::answer_sheet::{RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest};
use fusion_api::version::ApiVersion;

pub use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;

#[derive(Debug, Clone, PartialEq)]
pub struct RecognizeAnswerSheetBuilder {
    request_id: String,
    template_ref: String,
    image_ref: String,
    options: RecognizeAnswerSheetApiOptions,
}

impl RecognizeAnswerSheetBuilder {
    pub fn new(
        request_id: impl Into<String>,
        template_ref: impl Into<String>,
        image_ref: impl Into<String>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            template_ref: template_ref.into(),
            image_ref: image_ref.into(),
            options: RecognizeAnswerSheetApiOptions::default(),
        }
    }

    pub fn review_confidence_threshold(mut self, threshold: f32) -> Self {
        self.options.review_confidence_threshold = threshold;
        self
    }

    pub fn include_debug(mut self, include_debug: bool) -> Self {
        self.options.include_debug = include_debug;
        self
    }

    pub fn save_marked_image(mut self, save_marked_image: bool) -> Self {
        self.options.save_marked_image = save_marked_image;
        self
    }

    pub fn save_normalized_image(mut self, save_normalized_image: bool) -> Self {
        self.options.save_normalized_image = save_normalized_image;
        self
    }

    pub fn build(self) -> RecognizeAnswerSheetApiRequest {
        RecognizeAnswerSheetApiRequest {
            api_version: ApiVersion::V1,
            request_id: self.request_id,
            template_ref: self.template_ref,
            image_ref: self.image_ref,
            options: self.options,
        }
    }
}
```

Update the existing inline unit test in this file to use `RecognizeAnswerSheetBuilder::new("req-001", "template-v1", "file://sheet.png")` and assert `request.template_ref` instead of `request.template_id`.

- [ ] **Step 4: Run SDK tests to verify they pass**

Run:

```bash
rtk cargo test -p fusion-sdk
```

Expected: PASS.

- [ ] **Step 5: Commit Task 5**

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p fusion-sdk
rtk git status --short
rtk git add crates/fusion-sdk/src/answer_sheet.rs crates/fusion-sdk/tests/answer_sheet_builder.rs
rtk git commit -m "feat: update sdk answer sheet request builder"
```

Expected: format passes, fusion-sdk tests pass, staged files are only Task 5 files, commit succeeds.


### Task 6: In-process API example

**Files:**
- Create: `examples/api-recognize-answer-sheet.rs`
- Modify: root `Cargo.toml` only if workspace examples require an explicit example target

- [ ] **Step 1: Create a failing example compile/run expectation**

Run before creating the example:

```bash
rtk cargo run --example api-recognize-answer-sheet
```

Expected: FAIL with no example target named `api-recognize-answer-sheet`.

- [ ] **Step 2: Create example file**

Create `examples/api-recognize-answer-sheet.rs`:

```rust
use fusion_api::service::AnswerSheetApiService;
use fusion_sdk::answer_sheet::RecognizeAnswerSheetBuilder;

fn main() {
    let request = RecognizeAnswerSheetBuilder::new(
        "req-example-001",
        "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
        "fixtures/answer-sheets/real-samples/scans/real-answer-sheet.png",
    )
    .review_confidence_threshold(0.85)
    .build();

    let response = AnswerSheetApiService::local_files().recognize_answer_sheet(request);
    println!(
        "{}",
        serde_json::to_string_pretty(&response).expect("serialize API response")
    );
}
```

If the committed real fixture image path has a different file name, inspect `fixtures/answer-sheets/real-samples` and replace only the image path with the actual committed PNG/JPEG path. Keep the real template path unchanged if it exists.

- [ ] **Step 3: Run example to verify it works**

Run:

```bash
rtk cargo run --example api-recognize-answer-sheet
```

Expected: PASS and stdout contains all of these substrings:

```text
"api_version": "v1"
"request_id": "req-example-001"
"status": "succeeded"
"error": null
```

If the fixture recognition requires a lower threshold to avoid review status, set `.review_confidence_threshold(0.5)` and record the reason in the commit message body.

- [ ] **Step 4: Commit Task 6**

Run:

```bash
rtk cargo fmt --check
rtk cargo run --example api-recognize-answer-sheet
rtk git status --short
rtk git add examples/api-recognize-answer-sheet.rs Cargo.toml
rtk git commit -m "feat: add answer sheet api example"
```

Expected: format passes, example runs, staged files are only Task 6 files that actually changed, commit succeeds.

---

### Task 7: Module and phase documentation

**Files:**
- Create: `docs/20-modules/fusion-api/README.md`
- Create: `docs/20-modules/fusion-sdk/README.md`
- Create: `docs/30-phases/phase1-9-api-integration-shell/design.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Write fusion-api module docs**

Create `docs/20-modules/fusion-api/README.md`:

```markdown
# fusion-api

`fusion-api` owns EduFusion public API contracts and the Phase 1.9 in-process service shell.

## Scope

- Versioned public DTOs for answer-sheet recognition.
- Stable API task statuses and error codes.
- A local-file in-process service that delegates to `exam-runtime`.
- Transport-neutral endpoint constants for future HTTP/gRPC adapters.

## Current endpoint contract

```text
POST /v1/answer-sheets:recognize
```

Phase 1.9 does not start an HTTP server. The path is a compatibility constant used by SDKs, examples, and future transports.

## Required request fields

- `api_version`: currently `v1`.
- `request_id`: caller-provided trace id.
- `template_ref`: local template JSON path for the Phase 1.9 local-file service.
- `image_ref`: local PNG/JPEG path for the Phase 1.9 local-file service.
- `options`: recognition flags, threshold, and explicit OCR mode.

Unknown fields are rejected by public DTO deserialization.

## Stable error codes

- `invalid_request`
- `unsupported_api_version`
- `template_not_found`
- `template_invalid`
- `image_not_found`
- `image_invalid`
- `recognition_failed`
- `internal_error`

## Boundary rules

`fusion-api` may depend on `exam-runtime` because it is the integration shell. `omr-engine` must not depend on `fusion-api`, `fusion-sdk`, `answer-sheet-engine`, or `ocr-runtime`.
```

- [ ] **Step 2: Write fusion-sdk module docs**

Create `docs/20-modules/fusion-sdk/README.md`:

```markdown
# fusion-sdk

`fusion-sdk` provides lightweight client-side helpers for constructing EduFusion API DTOs.

## Phase 1.9 scope

- Expose the canonical answer-sheet recognition path constant.
- Build `RecognizeAnswerSheetApiRequest` values with safe defaults.
- Avoid HTTP, async runtime, storage, OCR, OMR, and image-processing dependencies.

## Example

```rust
use fusion_sdk::answer_sheet::RecognizeAnswerSheetBuilder;

let request = RecognizeAnswerSheetBuilder::new(
    "req-001",
    "template.json",
    "sheet.png",
)
.review_confidence_threshold(0.85)
.build();
```

The request can be passed to the Phase 1.9 in-process `fusion-api` service or serialized by a future transport adapter.
```

- [ ] **Step 3: Write phase summary docs**

Create directory `docs/30-phases/phase1-9-api-integration-shell/` and file `design.md`:

```markdown
# Phase 1.9 API Integration Shell

Phase 1.9 defines the production-integration shell for EduFusion answer-sheet recognition.

The detailed design is maintained at [Phase 1.9 API Integration Shell Design](../../superpowers/specs/2026-07-25-phase1-9-api-integration-shell-design.md).

The implementation plan is maintained at [Phase 1.9 API Integration Shell Implementation Plan](../../superpowers/plans/2026-07-25-phase1-9-api-integration-shell.md).

## Scope

- Versioned public API DTOs.
- Strict serde contracts.
- Stable public error codes.
- In-process local-file service shell.
- SDK request builder.
- Compatibility tests and a local example.

## Non-goals

- HTTP or gRPC hosting.
- Authentication.
- Database persistence.
- Object storage.
- Batch queues.
- Scoring or grading workflows.
- Teacher review UI.
- Production PDF ingestion.
- Real OCR model dependencies.
```

- [ ] **Step 4: Update docs index**

Add these docs/README-relative links under `docs/README.md` phase design links near Phase 1.8 and Phase 2:

```text
- link text: Phase 1.9 API Integration Shell Design
  target: superpowers/specs/2026-07-25-phase1-9-api-integration-shell-design.md
- link text: Phase 1.9 API Integration Shell Implementation Plan
  target: superpowers/plans/2026-07-25-phase1-9-api-integration-shell.md
- link text: Phase 1.9 API Integration Shell Phase Summary
  target: 30-phases/phase1-9-api-integration-shell/design.md
```

Add these docs/README-relative links under module design links:

```text
- link text: fusion-api
  target: 20-modules/fusion-api/README.md
- link text: fusion-sdk
  target: 20-modules/fusion-sdk/README.md
```

- [ ] **Step 5: Verify docs links**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re, sys
root = Path('docs')
missing = []
for md in root.rglob('*.md'):
    text = md.read_text()
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path = (md.parent / target.split('#', 1)[0]).resolve()
        if target.split('#', 1)[0] and not path.exists():
            missing.append((md, target))
if missing:
    for md, target in missing:
        print(f'missing link in {md}: {target}')
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 6: Commit Task 7**

Run:

```bash
rtk git status --short
rtk git add docs/20-modules/fusion-api/README.md docs/20-modules/fusion-sdk/README.md docs/30-phases/phase1-9-api-integration-shell/design.md docs/README.md
rtk git commit -m "docs: document api integration shell"
```

Expected: staged files are only Task 7 docs, commit succeeds.

---

### Task 8: Final boundary, compatibility, and review gate

**Files:**
- No production files unless tests reveal a blocking issue.
- Use review findings to create focused follow-up commits if needed.

- [ ] **Step 1: Run full formatting and tests**

Run:

```bash
rtk cargo fmt --check
rtk cargo test --workspace
```

Expected: format passes and all workspace tests pass.

- [ ] **Step 2: Run canonical example**

Run:

```bash
rtk cargo run --example api-recognize-answer-sheet
```

Expected: response JSON contains `"api_version": "v1"`, `"request_id": "req-example-001"`, a terminal `status`, and an `error` field.

- [ ] **Step 3: Verify OMR dependency boundary**

Run:

```bash
python3 - <<'PY'
import json, subprocess, sys
metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version', '1', '--no-deps']))
packages = {p['name']: p for p in metadata['packages']}
omr = packages['omr-engine']
forbidden = {'answer-sheet-engine', 'ocr-runtime', 'fusion-api', 'fusion-sdk', 'template-tools'}
actual = {dep['name'] for dep in omr['dependencies']}
violations = sorted(actual & forbidden)
if violations:
    print('omr_dependency_boundary_failed=' + ','.join(violations))
    sys.exit(1)
print('omr_dependency_boundary=ok')
PY
```

Expected: `omr_dependency_boundary=ok`.

- [ ] **Step 4: Verify SDK remains runtime-light**

Run:

```bash
python3 - <<'PY'
import json, subprocess, sys
metadata = json.loads(subprocess.check_output(['cargo', 'metadata', '--format-version', '1', '--no-deps']))
packages = {p['name']: p for p in metadata['packages']}
sdk = packages['fusion-sdk']
forbidden = {'exam-runtime', 'omr-engine', 'answer-sheet-engine', 'ocr-runtime', 'image'}
actual = {dep['name'] for dep in sdk['dependencies']}
violations = sorted(actual & forbidden)
if violations:
    print('sdk_dependency_boundary_failed=' + ','.join(violations))
    sys.exit(1)
print('sdk_dependency_boundary=ok')
PY
```

Expected: `sdk_dependency_boundary=ok`.

- [ ] **Step 5: Verify docs links**

Run the markdown link checker from Task 7 again.

Expected: `markdown_links=ok`.

- [ ] **Step 6: Request two-stage review**

Request independent review with this scope:

```text
Review Phase 1.9 API Integration Shell at HEAD.

Spec compliance review:
- Versioned DTOs are strict and stable.
- Error codes match the design and compatibility tests.
- In-process service delegates to exam-runtime without adding HTTP/storage/business/PDF/real OCR scope.
- SDK remains DTO-only and runtime-light.
- OMR/OCR dependency boundaries remain preserved.

Code quality review:
- DTO names and module boundaries are maintainable.
- Error mapping is deterministic and not overfitted to unstable debug strings where avoidable.
- Tests are meaningful and not brittle beyond intentional compatibility checks.
- Example and docs are accurate.
```

Do not proceed until both review stages approve or findings are fixed with TDD.

- [ ] **Step 7: Fix review findings with RED/GREEN cycles**

For each review finding:

1. Add or adjust a failing test that proves the issue.
2. Run the targeted test and record the failure.
3. Implement the minimal fix.
4. Run the targeted test and full relevant crate tests.
5. Commit with a focused message such as `fix: harden api error mapping`.

- [ ] **Step 8: Final clean status**

Run:

```bash
rtk git status --short
```

Expected: no output.

## Self-review checklist for this plan

- Spec coverage: Tasks 1-3 cover versioned DTOs, strict serde, success envelopes, and error envelopes. Task 4 covers the in-process service shell. Task 5 covers SDK compatibility. Task 6 covers the demo. Task 7 covers docs. Task 8 covers final verification and review gates.
- Placeholder scan: the plan contains no implementation placeholders. Any notes about inspecting existing paths give exact resolution rules and preserve expected behavior.
- Type consistency: names introduced in tests are implemented in later steps with matching module paths.
- Boundary check: no task adds HTTP hosting, database, storage, production PDF ingestion, OpenCV, Tesseract, VLM, LLM, or real OCR dependencies.
- TDD check: every implementation task starts with a failing test or failing example command, then adds minimal implementation, then verifies GREEN, then commits.

