use crate::layout::expand_template_bubbles;
use crate::template::AnswerSheetTemplate;
use crate::template_lint::{lint_errors, lint_template, TemplateLintCode, TemplateLintDiagnostic};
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
    let diagnostics = lint_template(&template);
    let errors = lint_errors(&diagnostics);
    if let Some(error) = errors.first() {
        return Err(FusionError::template_invalid(format_lint_error(error)));
    }

    expand_template_bubbles(&template)?;
    Ok(template)
}

fn format_lint_error(diagnostic: &TemplateLintDiagnostic) -> String {
    format!(
        "template lint error [{}] at {}: {}",
        lint_code_name(&diagnostic.code),
        diagnostic.path,
        diagnostic.message
    )
}

fn lint_code_name(code: &TemplateLintCode) -> String {
    serde_json::to_string(code)
        .expect("template lint code serializes")
        .trim_matches('"')
        .to_string()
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
    fn rejects_template_with_unknown_top_level_field() {
        let invalid = valid_template_json().replace(
            "\"output_columns\": [\"q1\"]",
            "\"output_columns\": [\"q1\"], \"text_regions\": []",
        );

        let error = load_template_json_str(&invalid).expect_err("unknown top-level field fails");

        assert!(error.message().contains("unknown field"));
        assert!(error.message().contains("text_regions"));
    }

    #[test]
    fn rejects_template_with_unknown_nested_field() {
        let invalid = valid_template_json().replace(
            "\"page\": { \"width\": 40, \"height\": 20 }",
            "\"page\": { \"width\": 40, \"height\": 20, \"dpi\": 300 }",
        );

        let error = load_template_json_str(&invalid).expect_err("unknown nested field fails");

        assert!(error.message().contains("unknown field"));
        assert!(error.message().contains("dpi"));
    }

    #[test]
    fn rejects_template_with_unknown_origin_field() {
        let invalid = valid_template_json().replace(
            "\"origin\": { \"x\": 5.0, \"y\": 5.0 }",
            "\"origin\": { \"x\": 5.0, \"y\": 5.0, \"z\": 0.0 }",
        );

        let error = load_template_json_str(&invalid).expect_err("unknown origin field fails");

        assert!(error.message().contains("unknown field"));
        assert!(error.message().contains("z"));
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
    fn loads_template_with_warning_only_lint_diagnostics() {
        let warning_only = valid_template_json().replace(
            "\"output_columns\": [\"q1\"]",
            "\"output_columns\": [\"q1\", \"ghost\"]",
        );

        let template = load_template_json_str(&warning_only)
            .expect("warning-only lint diagnostics should not fail loading");

        assert_eq!(template.output_columns, vec!["q1", "ghost"]);
    }

    #[test]
    fn rejects_template_with_lint_error_code() {
        let invalid = valid_template_json().replace(
            "\"field_labels\": [\"q1\"]",
            "\"field_labels\": [\"q1\", \"q1\"]",
        );

        let error =
            load_template_json_str(&invalid).expect_err("duplicate field labels fail loading");

        assert!(error.message().contains("duplicate_field_label"));
        assert!(error.message().contains("/field_blocks/0/field_labels/1"));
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
