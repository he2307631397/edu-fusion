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
          "schemaVersion": "1.1",
          "template": {
            "templateId": "simple-choice-v1",
            "name": "Simple Choice",
            "version": "1.1.0",
            "status": "ACTIVE"
          },
          "document": {
            "pageCount": 1,
            "pageSize": { "width": 120.0, "height": 80.0, "unit": "pt" }
          },
          "render": { "dpi": 300, "format": "PNG", "grayscale": true },
          "calibration": { "enabled": false, "markers": [] },
          "regions": [{
            "regionId": "choice_1",
            "page": 1,
            "type": "QUESTION_BLOCK",
            "geometry": { "x": 0.0, "y": 0.0, "width": 120.0, "height": 80.0, "coordinate": "PAGE" },
            "recognition": { "engine": "OMR" },
            "field": {
              "name": "choiceQuestions",
              "fieldType": "QUESTION",
              "questionType": "CHOICE",
              "selection": { "mode": "SINGLE", "min": 1, "max": 1 },
              "startNo": 1,
              "endNo": 1,
              "options": [
                { "code": "A", "value": "A" },
                { "code": "B", "value": "B" }
              ],
              "grid": {
                "origin": { "x": 10.0, "y": 10.0, "coordinate": "PAGE", "anchor": "CENTER" },
                "bubble": { "width": 10.0, "height": 10.0, "shape": "CIRCLE", "color": "BLACK_GRAY", "anchor": "CENTER" },
                "layout": {
                  "type": "CUSTOM_ROW",
                  "questionLayout": {
                    "type": "ROW",
                    "rows": [{ "count": 1, "offset": { "x": 0.0, "y": 0.0 }, "gap": { "x": 20.0, "y": 0.0 } }]
                  },
                  "bubbleLayout": { "direction": "HORIZONTAL", "count": 2, "gap": { "x": 15.0, "y": 0.0 } }
                },
                "threshold": { "filled": 0.5, "empty": 0.2 }
              }
            }
          }],
          "outputSchema": { "fields": [{ "name": "q1", "type": "choice" }] }
        }"#
    }

    #[test]
    fn loads_valid_template_json_string() {
        let template = load_template_json_str(valid_template_json()).expect("template loads");
        assert_eq!(template.template.template_id, "simple-choice-v1");
        assert_eq!(template.schema_version, "1.1");
        let bubbles = crate::layout::expand_template_bubbles(&template).unwrap();
        assert_eq!(bubbles.len(), 2);
        assert_eq!(bubbles[0].threshold.unwrap().empty, 0.2);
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
            "\"outputSchema\": { \"fields\": [{ \"name\": \"q1\", \"type\": \"choice\" }] }",
            "\"outputSchema\": { \"fields\": [{ \"name\": \"q1\", \"type\": \"choice\" }] }, \"text_regions\": []",
        );

        let error = load_template_json_str(&invalid).expect_err("unknown top-level field fails");

        assert!(error.message().contains("unknown field"));
        assert!(error.message().contains("text_regions"));
    }

    #[test]
    fn rejects_template_with_unknown_nested_field() {
        let invalid = valid_template_json().replace(
            "\"pageSize\": { \"width\": 120.0, \"height\": 80.0, \"unit\": \"pt\" }",
            "\"pageSize\": { \"width\": 120.0, \"height\": 80.0, \"unit\": \"pt\", \"dpi\": 300 }",
        );

        let error = load_template_json_str(&invalid).expect_err("unknown nested field fails");

        assert!(error.message().contains("unknown field"));
        assert!(error.message().contains("dpi"));
    }

    #[test]
    fn rejects_template_with_unknown_origin_field() {
        let invalid = valid_template_json().replace(
            "\"origin\": { \"x\": 10.0, \"y\": 10.0, \"coordinate\": \"PAGE\", \"anchor\": \"CENTER\" }",
            "\"origin\": { \"x\": 10.0, \"y\": 10.0, \"coordinate\": \"PAGE\", \"anchor\": \"CENTER\", \"z\": 0.0 }",
        );

        let error = load_template_json_str(&invalid).expect_err("unknown origin field fails");

        assert!(error.message().contains("unknown field"));
        assert!(error.message().contains("z"));
    }

    #[test]
    fn rejects_template_with_out_of_bounds_roi() {
        let invalid = valid_template_json().replace(
            "\"origin\": { \"x\": 10.0, \"y\": 10.0, \"coordinate\": \"PAGE\", \"anchor\": \"CENTER\" }",
            "\"origin\": { \"x\": 118.0, \"y\": 10.0, \"coordinate\": \"PAGE\", \"anchor\": \"CENTER\" }",
        );
        let error = load_template_json_str(&invalid).expect_err("invalid ROI fails");
        assert!(error.message().contains("outside template page"));
    }

    #[test]
    fn rejects_template_with_lint_error_code() {
        let invalid = valid_template_json().replace(
            "\"threshold\": { \"filled\": 0.5, \"empty\": 0.2 }",
            "\"threshold\": { \"filled\": 0.1, \"empty\": 0.9 }",
        );

        let error = load_template_json_str(&invalid).expect_err("invalid threshold fails loading");

        assert!(error.message().contains("invalid_threshold"));
        assert!(error.message().contains("/regions/0/field/grid/threshold"));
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
        assert_eq!(template.template.template_id, "simple-choice-v1");
    }
}
