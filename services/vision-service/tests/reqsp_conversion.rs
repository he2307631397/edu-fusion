use fusion_api::version::ApiVersion;
use vision_service::server::reqsp::RecognizeAnswerSheetHttpRequest;

#[test]
fn recognize_http_request_converts_to_v1_api_request() {
    let http: RecognizeAnswerSheetHttpRequest = serde_json::from_value(serde_json::json!({
        "request_id": "req-001",
        "template_ref": "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
        "image_ref": "fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png",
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
    }))
    .unwrap();

    let api = http.into_api_request();

    assert_eq!(api.api_version, ApiVersion::V1);
    assert_eq!(api.request_id, "req-001");
    assert_eq!(
        api.template_ref,
        "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json"
    );
    assert_eq!(
        api.image_ref,
        "fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png"
    );
    assert!(api.options.save_marked_image);
    assert!(api.options.save_normalized_image);
    assert!(!api.options.include_debug);
    assert_eq!(api.options.review_confidence_threshold, 0.85);
}

#[test]
fn recognize_http_request_rejects_unknown_fields() {
    let error = serde_json::from_value::<RecognizeAnswerSheetHttpRequest>(serde_json::json!({
        "request_id": "req-001",
        "template_ref": "template.json",
        "image_ref": "sheet.png",
        "api_version": "v1",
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
    }))
    .unwrap_err();

    assert!(error.to_string().contains("unknown field `api_version`"));
}
