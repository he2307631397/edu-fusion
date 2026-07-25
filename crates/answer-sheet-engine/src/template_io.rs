use crate::layout::expand_template_bubbles;
use crate::template::AnswerSheetTemplate;
use fusion_core::{FusionError, FusionResult};
use std::fs;
use std::path::Path;

pub fn load_template_json_str(json: &str) -> FusionResult<AnswerSheetTemplate> {
    let template: AnswerSheetTemplate = serde_json::from_str(json).map_err(|error| {
        FusionError::template_invalid(format!("template JSON could not be parsed: {error}"))
    })?;
    validate_loaded_template(template)
}

pub fn load_template_json_file(path: impl AsRef<Path>) -> FusionResult<AnswerSheetTemplate> {
    let path = path.as_ref();
    let json = fs::read_to_string(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "template file {} could not be read: {error}",
            path.display()
        ))
    })?;
    load_template_json_str(&json)
}

fn validate_loaded_template(template: AnswerSheetTemplate) -> FusionResult<AnswerSheetTemplate> {
    expand_template_bubbles(&template)?;
    Ok(template)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn valid_template_json() -> &'static str {
        r#"{
          "template_id": "simple-choice-v1",
          "version": "1.0.0",
          "page": { "width": 40, "height": 20 },
          "defaults": {
            "bubble_width": 10.0,
            "bubble_height": 10.0,
            "empty_value": ""
          },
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
        }"#
    }

    #[test]
    fn loads_valid_template_json_string() {
        let template = load_template_json_str(valid_template_json()).expect("template loads");
        assert_eq!(template.template_id, "simple-choice-v1");
        assert_eq!(template.field_blocks[0].bubble_values, vec!["A", "B"]);
    }

    #[test]
    fn rejects_malformed_template_json() {
        let error = load_template_json_str("{ not-json").expect_err("malformed JSON fails");
        assert!(error
            .message()
            .contains("template JSON could not be parsed"));
    }

    #[test]
    fn rejects_template_with_out_of_bounds_roi() {
        let invalid = valid_template_json().replace(
            "\"origin\": { \"x\": 5.0, \"y\": 5.0 }",
            "\"origin\": { \"x\": 35.0, \"y\": 5.0 }",
        );
        let error = load_template_json_str(&invalid).expect_err("invalid ROI fails");
        assert!(error.message().contains("outside template page"));
    }

    #[test]
    fn loads_valid_template_json_file() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-template-{}-{}.json",
            std::process::id(),
            "simple-choice"
        ));
        fs::write(&path, valid_template_json()).expect("write template fixture");

        let template = load_template_json_file(&path).expect("template file loads");

        fs::remove_file(&path).expect("remove template fixture");
        assert_eq!(template.template_id, "simple-choice-v1");
    }

    #[test]
    fn loads_real_answer_sheet_template_fixture() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
        );
        let template = load_template_json_file(path).expect("load real answer sheet template");
        let bubbles = crate::layout::expand_template_bubbles(&template).expect("expand template");

        assert_eq!(template.template_id, "real-answer-sheet-v1");
        assert_eq!(template.page.width, 1654);
        assert_eq!(template.page.height, 2339);
        assert_eq!(bubbles.len(), 186);
        assert!(bubbles
            .iter()
            .any(|bubble| bubble.field_label == "admission_digit_1" && bubble.value == "0"));
        assert!(bubbles
            .iter()
            .any(|bubble| bubble.field_label == "q15" && bubble.value == "D"));
        assert!(bubbles
            .iter()
            .any(|bubble| bubble.field_label == "mq9" && bubble.value == "D"));
    }
}
