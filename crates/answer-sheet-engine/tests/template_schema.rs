use serde_json::Value;

fn schema() -> Value {
    let text = include_str!(
        "../../../docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json"
    );
    serde_json::from_str(text).expect("schema is valid JSON")
}

#[test]
fn answer_sheet_template_schema_declares_asts_1_1_root_contract() {
    let schema = schema();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["title"], "EduFusion ASTS 1.1 AnswerSheetTemplate");

    let required = schema["required"].as_array().expect("required array");
    for key in ["schemaVersion", "template", "document", "regions"] {
        assert!(
            required.iter().any(|value| value == key),
            "missing required key {key}"
        );
    }
}

#[test]
fn answer_sheet_template_schema_keeps_asts_1_1_enums_stable() {
    let schema = schema();
    let region_type_enum = schema["$defs"]["regionSpec"]["properties"]["type"]["enum"]
        .as_array()
        .expect("region type enum");
    for variant in ["STUDENT_ID", "QUESTION_BLOCK", "SUBJECTIVE", "SCORE"] {
        assert!(
            region_type_enum.iter().any(|value| value == variant),
            "missing region type variant {variant}"
        );
    }

    let field_type_enum = schema["$defs"]["fieldSpec"]["oneOf"][0]["properties"]["fieldType"]
        ["const"]
        .as_str()
        .expect("student id field type");
    assert_eq!(field_type_enum, "STUDENT_ID");

    let layout_type_enum = schema["$defs"]["gridLayoutSpec"]["oneOf"][0]["properties"]["type"]
        ["const"]
        .as_str()
        .expect("matrix layout type");
    assert_eq!(layout_type_enum, "MATRIX");

    let custom_row_type = schema["$defs"]["gridLayoutSpec"]["oneOf"][1]["properties"]["type"]
        ["const"]
        .as_str()
        .expect("custom row layout type");
    assert_eq!(custom_row_type, "CUSTOM_ROW");
}
