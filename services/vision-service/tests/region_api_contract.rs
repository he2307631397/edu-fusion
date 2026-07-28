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
                    "pageDimensions": { "width": 595.28, "height": 841.89 },
                    "bubbleDimensions": { "width": 12.0, "height": 12.0 },
                    "fieldBlocks": [{
                        "method": "omr",
                        "fieldType": "single_choice",
                        "fieldLabels": ["q1"],
                        "bubbleValues": ["A", "B", "C", "D"],
                        "origin": { "x": 24.0, "y": 18.0 },
                        "bubblesGap": { "x": 36.0, "y": 0.0 },
                        "labelsGap": { "x": 0.0, "y": 0.0 },
                        "direction": "horizontal"
                    }],
                    "outputColumns": ["q1"]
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
    value
        .as_object_mut()
        .unwrap()
        .insert("secret_id".into(), serde_json::json!("bad"));

    let error = serde_json::from_value::<RegionBatchRequest>(value).unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn unknown_nested_rule_field_is_rejected() {
    let mut value = canonical_request_json();
    value["recognition_rules"]["student_name"]["secret_key"] = serde_json::json!("bad");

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
fn empty_sheets_is_rejected_before_processing() {
    let mut request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    request.sheets.clear();

    let error = validate_region_batch_request(&request, RegionBatchLimits::default()).unwrap_err();

    assert_eq!(error.code(), "empty_sheets");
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
        RegionBatchLimits {
            max_sheets_per_request: 0,
            max_regions_per_sheet: 100,
        },
    )
    .unwrap_err();

    assert_eq!(error.code(), "too_many_sheets");
}

#[test]
fn request_rule_method_must_match_nested_rule_method() {
    let mut request: RegionBatchRequest = serde_json::from_value(canonical_request_json()).unwrap();
    request
        .recognition_rules
        .as_mut()
        .unwrap()
        .get_mut("student_name")
        .unwrap()
        .method = RegionMethod::Omr;

    let error = validate_region_batch_request(&request, RegionBatchLimits::default()).unwrap_err();

    assert_eq!(error.code(), "rule_method_mismatch");
}
