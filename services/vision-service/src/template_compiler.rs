use std::collections::BTreeMap;

use fusion_core::{FusionError, FusionResult};
use serde_json::Value;

use crate::region_api::{
    OmrBubbleDimensions, OmrCoordinate, OmrDirection, OmrFieldBlock, OmrFieldType, OmrGap,
    OmrLayoutRule, OmrPageDimensions, OmrPoint, RegionBatchRegion, RegionBatchRequest,
    RegionBatchSheet, RegionMethod, RegionRect, RegionRule,
};
use crate::template_api::TemplateRecognitionRequest;

pub fn compile_template_recognition_request(
    request: TemplateRecognitionRequest,
) -> FusionResult<RegionBatchRequest> {
    let spec = request.template_spec;
    let spec_template_id = string_at(&spec, &["template", "templateId"])?;
    if request.template_id != spec_template_id {
        return Err(FusionError::invalid_input(format!(
            "template_id {} does not match template_spec.template.templateId {}",
            request.template_id, spec_template_id
        )));
    }

    let regions = array_at(&spec, &["regions"])?;
    let recognition_rules = regions
        .iter()
        .map(|region| {
            let region_id = string_at(region, &["regionId"])?;
            compile_region_rule(&spec, region).map(|rule| (region_id, rule))
        })
        .collect::<FusionResult<BTreeMap<_, _>>>()?;

    let sheets = request
        .sheets
        .into_iter()
        .map(|sheet| {
            Ok(RegionBatchSheet {
                sheet_id: sheet.sheet_id,
                business_id: sheet.business_id,
                oss_key: sheet.oss_key,
                regions: regions
                    .iter()
                    .map(compile_batch_region)
                    .collect::<FusionResult<_>>()?,
            })
        })
        .collect::<FusionResult<_>>()?;

    Ok(RegionBatchRequest {
        request_id: request.request_id,
        template_id: request.template_id,
        recognition_rules: Some(recognition_rules),
        sheets,
    })
}

fn compile_batch_region(region: &Value) -> FusionResult<RegionBatchRegion> {
    let region_id = string_at(region, &["regionId"])?;
    let geometry = object_at(region, &["geometry"])?;
    Ok(RegionBatchRegion {
        region_id: region_id.clone(),
        region_type: region_id,
        method: region_method(region)?,
        region: RegionRect {
            x: f32_at(geometry, &["x"])?,
            y: f32_at(geometry, &["y"])?,
            width: f32_at(geometry, &["width"])?,
            height: f32_at(geometry, &["height"])?,
        },
    })
}

fn compile_region_rule(spec: &Value, region: &Value) -> FusionResult<RegionRule> {
    match string_at(region, &["recognition", "engine"])?.as_str() {
        "OCR" | "MIXED" => Ok(RegionRule::ocr(
            optional_string_at(region, &["recognition", "profile"])?
                .unwrap_or_else(|| "HANDWRITING".to_string()),
        )),
        "OMR" => Ok(RegionRule {
            method: RegionMethod::Omr,
            ocr_profile: None,
            layout: Some(compile_omr_layout(spec, region)?),
        }),
        engine => Err(FusionError::invalid_input(format!(
            "unsupported recognition engine: {engine}"
        ))),
    }
}

fn compile_omr_layout(spec: &Value, region: &Value) -> FusionResult<OmrLayoutRule> {
    let region_id = string_at(region, &["regionId"])?;
    let field = object_at(region, &["field"])?;
    let grid = object_at(field, &["grid"])?;
    let bubble = object_at(grid, &["bubble"])?;
    let layout = object_at(grid, &["layout"])?;
    let field_type = string_at(field, &["fieldType"])?;

    let field_blocks = match field_type.as_str() {
        "STUDENT_ID" => compile_student_id_blocks(field, grid, layout)?,
        "QUESTION" => compile_question_blocks(field, grid, layout)?,
        _ => {
            return Err(FusionError::invalid_input(format!(
                "OMR region {region_id} must use STUDENT_ID or QUESTION field"
            )));
        }
    };

    Ok(OmrLayoutRule {
        page_dimensions: Some(OmrPageDimensions {
            width: f32_at(spec, &["document", "pageSize", "width"])?,
            height: f32_at(spec, &["document", "pageSize", "height"])?,
        }),
        bubble_dimensions: OmrBubbleDimensions {
            width: f32_at(bubble, &["width"])?,
            height: f32_at(bubble, &["height"])?,
        },
        field_blocks,
        output_columns: output_columns(field)?,
    })
}

fn compile_student_id_blocks(
    field: &Value,
    grid: &Value,
    layout: &Value,
) -> FusionResult<Vec<OmrFieldBlock>> {
    let rows = object_at(layout, &["rows"])?;
    let columns = object_at(layout, &["columns"])?;
    let length = u32_at(field, &["length"])?;
    let name = string_at(field, &["name"])?;
    Ok(vec![OmrFieldBlock {
        field_type: OmrFieldType::DigitBubbles,
        field_labels: (0..length)
            .map(|column| format!("{name}[{column}]"))
            .collect(),
        bubble_values: (0..u32_at(rows, &["count"])?)
            .map(|row| row.to_string())
            .collect(),
        origin: omr_origin(grid)?,
        bubbles_gap: gap_at(rows, &["gap"])?,
        labels_gap: gap_at(columns, &["gap"])?,
        direction: OmrDirection::Vertical,
        method: Some(RegionMethod::Omr),
    }])
}

fn compile_question_blocks(
    field: &Value,
    grid: &Value,
    layout: &Value,
) -> FusionResult<Vec<OmrFieldBlock>> {
    let question_layout = object_at(layout, &["questionLayout"])?;
    let bubble_layout = object_at(layout, &["bubbleLayout"])?;
    let options = array_at(field, &["options"])?;
    let bubble_values = options
        .iter()
        .map(|option| string_at(option, &["code"]))
        .collect::<FusionResult<Vec<_>>>()?;
    let mut question_no = u32_at(field, &["startNo"])?;
    let field_type = match string_at(field, &["selection", "mode"])?.as_str() {
        "MULTIPLE" => OmrFieldType::MultipleChoice,
        _ => OmrFieldType::SingleChoice,
    };
    let direction = match string_at(bubble_layout, &["direction"])?.as_str() {
        "VERTICAL" => OmrDirection::Vertical,
        _ => OmrDirection::Horizontal,
    };

    array_at(question_layout, &["rows"])?
        .iter()
        .map(|row| {
            let count = u32_at(row, &["count"])?;
            let start = question_no;
            question_no += count;
            let offset = gap_at(row, &["offset"])?;
            let origin = omr_origin(grid)?;
            Ok(OmrFieldBlock {
                field_type: field_type.clone(),
                field_labels: (start..question_no)
                    .map(|number| format!("q{number}"))
                    .collect(),
                bubble_values: bubble_values.clone(),
                origin: OmrPoint {
                    coordinate: origin.coordinate,
                    x: origin.x + offset.x,
                    y: origin.y + offset.y,
                },
                bubbles_gap: gap_at(bubble_layout, &["gap"])?,
                labels_gap: gap_at(row, &["gap"])?,
                direction,
                method: Some(RegionMethod::Omr),
            })
        })
        .collect()
}

fn output_columns(field: &Value) -> FusionResult<Vec<String>> {
    match string_at(field, &["fieldType"])?.as_str() {
        "STUDENT_ID" => {
            let name = string_at(field, &["name"])?;
            Ok((0..u32_at(field, &["length"])?)
                .map(|column| format!("{name}[{column}]"))
                .collect())
        }
        "QUESTION" => Ok((u32_at(field, &["startNo"])?..=u32_at(field, &["endNo"])?)
            .map(|number| format!("q{number}"))
            .collect()),
        _ => Ok(Vec::new()),
    }
}

fn region_method(region: &Value) -> FusionResult<RegionMethod> {
    match string_at(region, &["recognition", "engine"])?.as_str() {
        "OCR" | "MIXED" => Ok(RegionMethod::Ocr),
        "OMR" => Ok(RegionMethod::Omr),
        engine => Err(FusionError::invalid_input(format!(
            "unsupported recognition engine: {engine}"
        ))),
    }
}

fn omr_origin(grid: &Value) -> FusionResult<OmrPoint> {
    let origin = object_at(grid, &["origin"])?;
    Ok(OmrPoint {
        coordinate: Some(omr_coordinate_at(origin, &["coordinate"])?),
        x: f32_at(origin, &["x"])?,
        y: f32_at(origin, &["y"])?,
    })
}

fn omr_coordinate_at(value: &Value, path: &[&str]) -> FusionResult<OmrCoordinate> {
    match optional_string_at(value, path)?.as_deref() {
        Some("PAGE") => Ok(OmrCoordinate::Page),
        Some("REGION") | None => Ok(OmrCoordinate::Region),
        Some(coordinate) => Err(FusionError::invalid_input(format!(
            "template_spec.regions[].field.grid.origin.{} has unsupported coordinate system: {coordinate}",
            path.join(".")
        ))),
    }
}

fn gap_at(value: &Value, path: &[&str]) -> FusionResult<OmrGap> {
    let gap = object_at(value, path)?;
    Ok(OmrGap {
        x: f32_at(gap, &["x"])?,
        y: f32_at(gap, &["y"])?,
    })
}

fn object_at<'a>(value: &'a Value, path: &[&str]) -> FusionResult<&'a Value> {
    let found = value_at(value, path)?;
    if found.is_object() {
        Ok(found)
    } else {
        Err(invalid_path(path, "object"))
    }
}

fn array_at<'a>(value: &'a Value, path: &[&str]) -> FusionResult<&'a Vec<Value>> {
    value_at(value, path)?
        .as_array()
        .ok_or_else(|| invalid_path(path, "array"))
}

fn string_at(value: &Value, path: &[&str]) -> FusionResult<String> {
    value_at(value, path)?
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| invalid_path(path, "string"))
}

fn optional_string_at(value: &Value, path: &[&str]) -> FusionResult<Option<String>> {
    match optional_value_at(value, path) {
        Some(Value::Null) | None => Ok(None),
        Some(value) => value
            .as_str()
            .map(|value| Some(value.to_string()))
            .ok_or_else(|| invalid_path(path, "string")),
    }
}

fn u32_at(value: &Value, path: &[&str]) -> FusionResult<u32> {
    let value = value_at(value, path)?
        .as_u64()
        .ok_or_else(|| invalid_path(path, "u32"))?;
    u32::try_from(value).map_err(|_| invalid_path(path, "u32"))
}

fn f32_at(value: &Value, path: &[&str]) -> FusionResult<f32> {
    let value = value_at(value, path)?
        .as_f64()
        .ok_or_else(|| invalid_path(path, "number"))?;
    if value.is_finite() {
        Ok(value as f32)
    } else {
        Err(invalid_path(path, "finite number"))
    }
}

fn value_at<'a>(value: &'a Value, path: &[&str]) -> FusionResult<&'a Value> {
    optional_value_at(value, path).ok_or_else(|| invalid_path(path, "present value"))
}

fn optional_value_at<'a>(value: &'a Value, path: &[&str]) -> Option<&'a Value> {
    path.iter()
        .try_fold(value, |current, key| current.get(*key))
}

fn invalid_path(path: &[&str], expected: &str) -> FusionError {
    FusionError::invalid_input(format!(
        "template_spec.{} must be a {expected}",
        path.join(".")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template_api::{TemplateRecognitionRequest, TemplateRecognitionSheet};

    fn example_template_spec() -> Value {
        let envelope: Value =
            serde_json::from_str(include_str!("../examples/template-spec.json")).unwrap();
        envelope
            .get("data")
            .and_then(|data| data.get("spec"))
            .cloned()
            .unwrap_or(envelope)
    }

    fn tuned_region_request() -> RegionBatchRequest {
        serde_json::from_str(include_str!("../examples/region-recognition-request.json")).unwrap()
    }

    #[test]
    fn compiles_current_template_spec_into_region_batch_request() {
        let template_spec = example_template_spec();
        let request = TemplateRecognitionRequest {
            request_id: "req-template-asts-a4-001".to_string(),
            template_id: "ASTS-A4-001".to_string(),
            template_spec,
            sheets: vec![TemplateRecognitionSheet {
                sheet_id: "sheet-001".to_string(),
                business_id: Some("biz-001".to_string()),
                oss_key: "private/example.pdf".to_string(),
            }],
        };

        let compiled = compile_template_recognition_request(request).unwrap();
        let tuned_request = tuned_region_request();
        let tuned_sheet = tuned_request.sheets.first().unwrap();
        let rules = compiled.recognition_rules.as_ref().unwrap();
        let single_choice = rules.get("single_choice").unwrap().layout.as_ref().unwrap();

        assert_eq!(compiled.template_id, "ASTS-A4-001");
        assert_eq!(compiled.sheets[0].regions.len(), 5);
        assert_eq!(compiled.sheets[0].regions[1].region_type, "student_id_area");
        assert_eq!(compiled.sheets[0].regions, tuned_sheet.regions);
        assert_eq!(single_choice.bubble_dimensions.width, 15.0);
        assert_eq!(single_choice.bubble_dimensions.height, 9.0);
        assert_eq!(
            single_choice.field_blocks[0].field_labels,
            vec![
                "q1".to_string(),
                "q2".to_string(),
                "q3".to_string(),
                "q4".to_string(),
                "q5".to_string(),
            ]
        );
        assert_eq!(single_choice.field_blocks[0].bubbles_gap.x, 19.96);
        assert_eq!(single_choice.field_blocks[0].labels_gap.x, 101.0);
        assert_eq!(single_choice.field_blocks[0].origin.x, 72.92);
        assert_eq!(single_choice.field_blocks[0].origin.y, 385.11);
        assert_eq!(single_choice.field_blocks[1].origin.y, 406.11);
        assert_eq!(
            single_choice.field_blocks[1].field_labels,
            vec!["q6".to_string(), "q7".to_string(), "q8".to_string()]
        );
    }

    #[test]
    fn template_spec_matches_tuned_region_recognition_request_parameters() {
        let template_spec = example_template_spec();
        let tuned_request = tuned_region_request();
        let tuned_sheet = tuned_request.sheets.first().unwrap();
        let compiled = compile_template_recognition_request(TemplateRecognitionRequest {
            request_id: tuned_request.request_id.clone(),
            template_id: tuned_request.template_id.clone(),
            template_spec,
            sheets: vec![TemplateRecognitionSheet {
                sheet_id: tuned_sheet.sheet_id.clone(),
                business_id: tuned_sheet.business_id.clone(),
                oss_key: tuned_sheet.oss_key.clone(),
            }],
        })
        .unwrap();

        assert_eq!(compiled.template_id, tuned_request.template_id);
        assert_eq!(compiled.sheets.len(), 1);
        assert_eq!(compiled.sheets[0].sheet_id, tuned_sheet.sheet_id);
        assert_eq!(compiled.sheets[0].business_id, tuned_sheet.business_id);
        assert_eq!(compiled.sheets[0].oss_key, tuned_sheet.oss_key);
        assert_eq!(compiled.sheets[0].regions, tuned_sheet.regions);
        assert_eq!(compiled.recognition_rules, tuned_request.recognition_rules);
    }

    #[test]
    fn complete_template_recognition_request_example_compiles_to_tuned_request() {
        let request: TemplateRecognitionRequest = serde_json::from_str(include_str!(
            "../examples/template-recognition-request.json"
        ))
        .unwrap();
        let tuned_request = tuned_region_request();

        let compiled = compile_template_recognition_request(request).unwrap();

        assert_eq!(compiled, tuned_request);
    }

    #[test]
    fn preserves_template_omr_origin_coordinate_system() {
        let template_spec = example_template_spec();

        let student_region = template_spec
            .get("regions")
            .and_then(Value::as_array)
            .unwrap()
            .iter()
            .find(|region| {
                region.get("regionId").and_then(Value::as_str) == Some("student_id_area")
            })
            .unwrap();

        let layout = compile_omr_layout(&template_spec, student_region).unwrap();
        let first_block = &layout.field_blocks[0];

        assert_eq!(first_block.origin.coordinate, Some(OmrCoordinate::Page));
        assert_eq!(first_block.origin.x, 392.22);
        assert_eq!(first_block.origin.y, 199.86);
        assert_eq!(first_block.bubbles_gap.y, 14.4);
        assert_eq!(first_block.labels_gap.x, 20.64);
    }

    #[test]
    fn rejects_unknown_omr_origin_coordinate_with_clear_path() {
        let mut template_spec = example_template_spec();
        let student_region = template_spec
            .get_mut("regions")
            .and_then(Value::as_array_mut)
            .unwrap()
            .iter_mut()
            .find(|region| {
                region.get("regionId").and_then(Value::as_str) == Some("student_id_area")
            })
            .unwrap();
        student_region["field"]["grid"]["origin"]["coordinate"] = Value::String("SHEET".into());
        let student_region = student_region.clone();

        let error = compile_omr_layout(&template_spec, &student_region)
            .expect_err("unknown OMR origin coordinate should be rejected");

        assert!(
            error
                .to_string()
                .contains("template_spec.regions[].field.grid.origin.coordinate"),
            "{error}"
        );
    }
}
