use fusion_api::answer_sheet::{
    RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest, RecognizeAnswerSheetOcrApiMode,
    RecognizeAnswerSheetOcrApiOptions,
};
use fusion_api::version::{ApiVersion, RECOGNIZE_ANSWER_SHEET_PATH};
use serde_json::json;

#[test]
fn api_version_serializes_as_v1() {
    assert_eq!(serde_json::to_value(ApiVersion::V1).unwrap(), json!("v1"));
    assert_eq!(RECOGNIZE_ANSWER_SHEET_PATH, "/v1/answer-sheets:recognize");
}

#[test]
fn api_version_remains_available_at_crate_root() {
    assert_eq!(
        serde_json::to_value(fusion_api::ApiVersion::V1).unwrap(),
        json!("v1")
    );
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

use fusion_api::TaskStatus;

#[test]
fn task_status_public_surface_serializes_as_snake_case() {
    assert_eq!(
        serde_json::to_value(TaskStatus::Pending).unwrap(),
        json!("pending")
    );
    assert_eq!(
        serde_json::to_value(TaskStatus::Running).unwrap(),
        json!("running")
    );
    assert_eq!(
        serde_json::to_value(TaskStatus::Succeeded).unwrap(),
        json!("succeeded")
    );
    assert_eq!(
        serde_json::to_value(TaskStatus::Failed).unwrap(),
        json!("failed")
    );
    assert_eq!(
        serde_json::to_value(TaskStatus::NeedsReview).unwrap(),
        json!("needs_review")
    );
}
