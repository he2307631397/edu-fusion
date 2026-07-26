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
    assert_eq!(
        fusion_sdk::answer_sheet::RECOGNIZE_ANSWER_SHEET_PATH,
        RECOGNIZE_ANSWER_SHEET_PATH
    );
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
