use serde_json::Value;

fn schema() -> Value {
    let text = include_str!(
        "../../../docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json"
    );
    serde_json::from_str(text).expect("schema is valid JSON")
}

#[test]
fn answer_sheet_template_schema_declares_root_contract() {
    let schema = schema();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
    assert_eq!(schema["title"], "EduFusion AnswerSheetTemplate");

    let required = schema["required"].as_array().expect("required array");
    for key in [
        "template_id",
        "version",
        "page",
        "defaults",
        "field_blocks",
        "output_columns",
    ] {
        assert!(
            required.iter().any(|value| value == key),
            "missing required key {key}"
        );
    }
}

#[test]
fn answer_sheet_template_schema_keeps_public_enums_stable() {
    let schema = schema();
    let field_type_enum = schema["$defs"]["fieldBlock"]["properties"]["field_type"]["enum"]
        .as_array()
        .expect("field_type enum");
    for variant in [
        "single_choice",
        "multiple_choice",
        "digit_bubbles",
        "custom_bubbles",
    ] {
        assert!(
            field_type_enum.iter().any(|value| value == variant),
            "missing field_type variant {variant}"
        );
    }

    let direction_enum = schema["$defs"]["fieldBlock"]["properties"]["direction"]["enum"]
        .as_array()
        .expect("direction enum");
    for variant in ["horizontal", "vertical"] {
        assert!(
            direction_enum.iter().any(|value| value == variant),
            "missing direction variant {variant}"
        );
    }
}
