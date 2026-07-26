#[cfg(feature = "service")]
use answer_sheet_engine::aggregate::{FieldAnswer, FieldAnswerStatus};
#[cfg(feature = "service")]
use exam_runtime::answer_sheet::{AnswerSheetRecognitionResult, AnswerSheetRecognitionStatus};
#[cfg(feature = "service")]
use fusion_api::answer_sheet::map_answer_sheet_runtime_result;
use fusion_api::answer_sheet::{
    ApiBubbleEvidence, RecognizeAnswerSheetApiEnvelope, RecognizeAnswerSheetApiOptions,
    RecognizeAnswerSheetApiRequest, RecognizeAnswerSheetApiResult, RecognizeAnswerSheetOcrApiMode,
    RecognizeAnswerSheetOcrApiOptions, RecognizedImageRefs,
};
use fusion_api::error::{ApiError, ApiErrorCode, ApiErrorDetail};
use fusion_api::version::{ApiVersion, RECOGNIZE_ANSWER_SHEET_PATH};
use fusion_api::TaskStatus;
#[cfg(feature = "service")]
use fusion_core::{
    Confidence, Evidence, EvidenceMetric, EvidenceType, ImageArtifact, ImageArtifactType, Region,
};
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

#[test]
fn unknown_nested_response_region_fields_are_rejected() {
    let json = r#"{
      "value": null,
      "region": { "x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0, "unexpected": true },
      "mean_gray": 42.0,
      "threshold": 100.0,
      "confidence": 0.75
    }"#;

    let error = serde_json::from_str::<ApiBubbleEvidence>(json)
        .expect_err("unknown nested region field should fail");

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn unknown_nested_response_artifact_fields_are_rejected() {
    let json = r#"{
      "source": "sheet.png",
      "normalized_image": {
        "artifact_ref": "normalized.png",
        "artifact_type": "normalized",
        "unexpected": true
      },
      "marked_image": null
    }"#;

    let error = serde_json::from_str::<RecognizedImageRefs>(json)
        .expect_err("unknown nested artifact field should fail");

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn api_result_is_the_only_public_result_shape_for_success_payloads() {
    let result = RecognizeAnswerSheetApiResult {
        recognition_status: "recognized".to_string(),
        template_id: "template-v1".to_string(),
        image: RecognizedImageRefs {
            source: "sheet.png".to_string(),
            normalized_image: None,
            marked_image: None,
        },
        answers: Vec::new(),
        ocr_text: Vec::new(),
        quality: fusion_api::answer_sheet::ApiRecognitionQuality {
            page_size: None,
            global_threshold: None,
            low_confidence_bubbles: 0,
            multi_marked_fields: Vec::new(),
            blank_fields: Vec::new(),
        },
        warnings: Vec::new(),
    };

    let value = serde_json::to_value(result).unwrap();

    assert_eq!(value["recognition_status"], json!("recognized"));
    assert!(value.get("api_version").is_none());
    assert!(value.get("request_id").is_none());
}

#[cfg(feature = "service")]
#[test]
fn runtime_success_maps_to_stable_api_result_json() {
    let runtime = AnswerSheetRecognitionResult {
        status: AnswerSheetRecognitionStatus::Recognized,
        template_id: "template-v1".to_string(),
        answers: vec![FieldAnswer {
            field_label: "q1".to_string(),
            selected: vec!["A".to_string()],
            status: FieldAnswerStatus::Recognized,
            confidence: Confidence::new(0.97).unwrap(),
            evidence: vec![Evidence {
                page: 1,
                region: Region {
                    x: 1.0,
                    y: 2.0,
                    width: 3.0,
                    height: 4.0,
                },
                confidence: Confidence::new(0.97).unwrap(),
                evidence_type: EvidenceType::BubbleRoi,
                metrics: Vec::new(),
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

#[cfg(feature = "service")]
#[test]
fn runtime_mapper_locks_status_defaults_warnings_and_metrics_json() {
    let runtime = AnswerSheetRecognitionResult {
        status: AnswerSheetRecognitionStatus::NeedsReview,
        template_id: "template-v1".to_string(),
        answers: vec![FieldAnswer {
            field_label: "q2".to_string(),
            selected: Vec::new(),
            status: FieldAnswerStatus::MultipleMarked,
            confidence: Confidence::new(0.5).unwrap(),
            evidence: vec![Evidence {
                page: 1,
                region: Region {
                    x: 10.0,
                    y: 20.0,
                    width: 30.0,
                    height: 40.0,
                },
                confidence: Confidence::new(0.75).unwrap(),
                evidence_type: EvidenceType::BubbleRoi,
                metrics: vec![
                    EvidenceMetric {
                        name: "mean_gray".to_string(),
                        value: 42.0,
                    },
                    EvidenceMetric {
                        name: "threshold".to_string(),
                        value: 100.0,
                    },
                ],
            }],
        }],
        source_image: None,
        normalized_image: None,
        marked_image: None,
        warnings: vec!["low confidence bubble".to_string()],
    };

    let envelope = map_answer_sheet_runtime_result(ApiVersion::V1, "req-review", runtime);
    let value = serde_json::to_value(&envelope).unwrap();

    assert_eq!(value["status"], json!("needs_review"));
    assert_eq!(value["result"]["recognition_status"], json!("needs_review"));
    assert_eq!(value["result"]["image"]["source"], json!(""));
    assert_eq!(
        value["result"]["answers"][0]["status"],
        json!("multiple_marked")
    );
    assert_eq!(value["result"]["answers"][0]["confidence"], json!(0.5));
    assert_eq!(
        value["result"]["answers"][0]["evidence"][0]["mean_gray"],
        json!(42.0)
    );
    assert_eq!(
        value["result"]["answers"][0]["evidence"][0]["threshold"],
        json!(100.0)
    );
    assert_eq!(
        value["result"]["answers"][0]["evidence"][0]["confidence"],
        json!(0.75)
    );
    assert_eq!(
        value["result"]["answers"][0]["evidence"][0]["value"],
        json!(null)
    );
    assert_eq!(value["result"]["ocr_text"], json!([]));
    assert_eq!(
        value["result"]["warnings"],
        json!(["low confidence bubble"])
    );
    assert_eq!(
        value["result"]["quality"],
        json!({
            "page_size": null,
            "global_threshold": null,
            "low_confidence_bubbles": 0,
            "multi_marked_fields": [],
            "blank_fields": []
        })
    );
}
