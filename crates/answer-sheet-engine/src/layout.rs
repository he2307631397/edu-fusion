use crate::template::{
    AnswerSheetTemplate, BubbleDirection, BubbleSpec, CoordinateType, FieldSpec, FieldType,
    GridLayoutSpec, OmrGridSpec, QuestionField, RecognitionEngine, RegionSpec, SelectionMode,
    StudentIdField,
};
use fusion_core::{FusionError, FusionResult, Region};
use std::collections::HashSet;

pub fn expand_template_bubbles(template: &AnswerSheetTemplate) -> FusionResult<Vec<BubbleSpec>> {
    validate_template_identity(template)?;
    let mut seen_question_labels = HashSet::new();
    let mut bubbles = Vec::new();

    for region in &template.regions {
        if region.recognition.engine != RecognitionEngine::Omr {
            continue;
        }

        match &region.field {
            FieldSpec::StudentId(field) => {
                expand_student_id_region(template, region, field, &mut bubbles)?;
            }
            FieldSpec::Question(field) => {
                expand_question_region(
                    template,
                    region,
                    field,
                    &mut seen_question_labels,
                    &mut bubbles,
                )?;
            }
            _ => {
                return Err(FusionError::template_invalid(format!(
                    "OMR region {} must use STUDENT_ID or QUESTION field",
                    region.region_id
                )));
            }
        }
    }

    Ok(bubbles)
}

fn validate_template_identity(template: &AnswerSheetTemplate) -> FusionResult<()> {
    if template.schema_version.trim() != "1.1" {
        return Err(FusionError::template_invalid(
            "schemaVersion must be 1.1 for ASTS template recognition",
        ));
    }
    if template.template.template_id.trim().is_empty() {
        return Err(FusionError::template_invalid(
            "template.templateId must not be empty",
        ));
    }
    if !is_positive_finite(template.document.page_size.width)
        || !is_positive_finite(template.document.page_size.height)
    {
        return Err(FusionError::template_invalid(
            "document.pageSize width and height must be greater than zero",
        ));
    }
    Ok(())
}

fn expand_student_id_region(
    template: &AnswerSheetTemplate,
    region: &RegionSpec,
    field: &StudentIdField,
    bubbles: &mut Vec<BubbleSpec>,
) -> FusionResult<()> {
    let grid = field.grid.as_ref().ok_or_else(|| {
        FusionError::template_invalid(format!(
            "student ID region {} must define grid",
            region.region_id
        ))
    })?;
    let GridLayoutSpec::Matrix { columns, rows } = &grid.layout else {
        return Err(FusionError::template_invalid(format!(
            "student ID region {} must use MATRIX grid layout",
            region.region_id
        )));
    };

    if columns.count != field.length {
        return Err(FusionError::template_invalid(format!(
            "student ID grid columns {} must equal length {}",
            columns.count, field.length
        )));
    }
    if rows.count == 0 || columns.count == 0 {
        return Err(FusionError::template_invalid(
            "student ID matrix rows and columns must be greater than zero",
        ));
    }

    for column_index in 0..columns.count {
        let field_label = format!("{}[{column_index}]", field.name);
        for row_index in 0..rows.count {
            let center_x =
                grid.origin.x + columns.gap.x * column_index as f32 + rows.gap.x * row_index as f32;
            let center_y =
                grid.origin.y + columns.gap.y * column_index as f32 + rows.gap.y * row_index as f32;
            bubbles.push(BubbleSpec {
                field_label: field_label.clone(),
                field_type: FieldType::DigitBubbles,
                value: row_index.to_string(),
                region: bubble_region_from_center(template, region, grid, center_x, center_y)?,
                threshold: grid.threshold,
            });
        }
    }

    Ok(())
}

fn expand_question_region(
    template: &AnswerSheetTemplate,
    region: &RegionSpec,
    field: &QuestionField,
    seen_question_labels: &mut HashSet<String>,
    bubbles: &mut Vec<BubbleSpec>,
) -> FusionResult<()> {
    let grid = field.grid.as_ref().ok_or_else(|| {
        FusionError::template_invalid(format!(
            "question region {} must define grid",
            region.region_id
        ))
    })?;
    let GridLayoutSpec::CustomRow {
        question_layout,
        bubble_layout,
    } = &grid.layout
    else {
        return Err(FusionError::template_invalid(format!(
            "question region {} must use CUSTOM_ROW grid layout",
            region.region_id
        )));
    };

    if field.start_no == 0 || field.end_no < field.start_no {
        return Err(FusionError::template_invalid(format!(
            "question region {} has invalid question range",
            region.region_id
        )));
    }
    if field.options.is_empty() {
        return Err(FusionError::template_invalid(format!(
            "question region {} must define options",
            region.region_id
        )));
    }
    if bubble_layout.count != field.options.len() as u32 {
        return Err(FusionError::template_invalid(format!(
            "question region {} bubble count must equal option count",
            region.region_id
        )));
    }

    let mut question_no = field.start_no;
    for row in &question_layout.rows {
        for question_index in 0..row.count {
            if question_no > field.end_no {
                return Err(FusionError::template_invalid(format!(
                    "question region {} layout defines more questions than endNo",
                    region.region_id
                )));
            }
            let field_label = format!("q{question_no}");
            if !seen_question_labels.insert(field_label.clone()) {
                return Err(FusionError::template_invalid(format!(
                    "duplicate field label: {field_label}"
                )));
            }
            let question_center_x =
                grid.origin.x + row.offset.x + row.gap.x * question_index as f32;
            let question_center_y =
                grid.origin.y + row.offset.y + row.gap.y * question_index as f32;
            for (option_index, option) in field.options.iter().enumerate() {
                let (option_x, option_y) = match bubble_layout.direction {
                    BubbleDirection::Horizontal | BubbleDirection::Vertical => (
                        bubble_layout.gap.x * option_index as f32,
                        bubble_layout.gap.y * option_index as f32,
                    ),
                };
                bubbles.push(BubbleSpec {
                    field_label: field_label.clone(),
                    field_type: match field.selection.mode {
                        SelectionMode::Single => FieldType::SingleChoice,
                        SelectionMode::Multiple => FieldType::MultipleChoice,
                    },
                    value: option.code.clone(),
                    region: bubble_region_from_center(
                        template,
                        region,
                        grid,
                        question_center_x + option_x,
                        question_center_y + option_y,
                    )?,
                    threshold: grid.threshold,
                });
            }
            question_no += 1;
        }
    }

    if question_no <= field.end_no {
        return Err(FusionError::template_invalid(format!(
            "question region {} layout defines fewer questions than endNo",
            region.region_id
        )));
    }

    Ok(())
}

fn bubble_region_from_center(
    template: &AnswerSheetTemplate,
    region: &RegionSpec,
    grid: &OmrGridSpec,
    center_x: f32,
    center_y: f32,
) -> FusionResult<Region> {
    if grid.bubble.width <= 0.0
        || grid.bubble.height <= 0.0
        || !grid.bubble.width.is_finite()
        || !grid.bubble.height.is_finite()
    {
        return Err(FusionError::template_invalid(
            "bubble dimensions must be finite and greater than zero",
        ));
    }
    if matches!(grid.origin.coordinate, Some(CoordinateType::Region)) {
        return Err(FusionError::template_invalid(
            "REGION grid origins are not supported by this expansion path yet",
        ));
    }

    let region_roi = Region::new(
        center_x - grid.bubble.width / 2.0,
        center_y - grid.bubble.height / 2.0,
        grid.bubble.width,
        grid.bubble.height,
    )?;
    let page = template.document.page_size;
    if region_roi.x < 0.0
        || region_roi.y < 0.0
        || region_roi.x + region_roi.width > page.width
        || region_roi.y + region_roi.height > page.height
    {
        return Err(FusionError::template_invalid(format!(
            "bubble ROI for region {} is outside template page",
            region.region_id
        )));
    }
    Ok(region_roi)
}

fn is_positive_finite(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::*;

    fn template_with_regions(regions: Vec<RegionSpec>) -> AnswerSheetTemplate {
        AnswerSheetTemplate {
            schema_version: "1.1".to_string(),
            template: TemplateMetadata {
                template_id: "standard-answer-sheet-v1".to_string(),
                name: "Standard".to_string(),
                version: "1.1.0".to_string(),
                status: Some(TemplateStatus::Active),
                owner: None,
                created_at: None,
                updated_at: None,
            },
            document: DocumentSpec {
                page_count: 1,
                page_size: PageSize {
                    width: 300.0,
                    height: 300.0,
                    unit: Some(PageUnit::Pt),
                },
                scan: None,
            },
            render: Some(RenderSpec {
                dpi: 300,
                format: "PNG".to_string(),
                grayscale: true,
            }),
            calibration: None,
            regions,
            output_schema: None,
        }
    }

    fn omr_bubble() -> OmrBubbleSpec {
        OmrBubbleSpec {
            width: 10.0,
            height: 10.0,
            shape: Some("CIRCLE".to_string()),
            color: Some("BLACK_GRAY".to_string()),
            anchor: BubbleAnchor::Center,
        }
    }

    fn student_id_region() -> RegionSpec {
        RegionSpec {
            region_id: "student_id_omr".to_string(),
            page: 1,
            region_type: RegionType::StudentId,
            geometry: GeometrySpec {
                x: 48.0,
                y: 48.0,
                width: 180.0,
                height: 240.0,
                coordinate: CoordinateType::Page,
            },
            recognition: RecognitionSpec {
                engine: RecognitionEngine::Omr,
                profile: None,
            },
            field: FieldSpec::StudentId(StudentIdField {
                name: "studentId".to_string(),
                student_id_type: StudentIdType::OmrNumber,
                length: 2,
                grid: Some(OmrGridSpec {
                    origin: PointSpec {
                        x: 56.0,
                        y: 72.0,
                        coordinate: Some(CoordinateType::Page),
                        anchor: Some(BubbleAnchor::Center),
                    },
                    bubble: omr_bubble(),
                    layout: GridLayoutSpec::Matrix {
                        columns: MatrixAxisSpec {
                            count: 2,
                            gap: GapSpec { x: 16.0, y: 0.0 },
                        },
                        rows: MatrixAxisSpec {
                            count: 10,
                            gap: GapSpec { x: 0.0, y: 18.0 },
                        },
                    },
                    threshold: Some(ThresholdSpec {
                        filled: 0.5,
                        empty: 0.2,
                    }),
                }),
            }),
        }
    }

    fn choice_region() -> RegionSpec {
        RegionSpec {
            region_id: "choice_1_3".to_string(),
            page: 1,
            region_type: RegionType::QuestionBlock,
            geometry: GeometrySpec {
                x: 48.0,
                y: 150.0,
                width: 220.0,
                height: 100.0,
                coordinate: CoordinateType::Page,
            },
            recognition: RecognitionSpec {
                engine: RecognitionEngine::Omr,
                profile: None,
            },
            field: FieldSpec::Question(QuestionField {
                name: "choiceQuestions".to_string(),
                question_type: QuestionType::Choice,
                selection: SelectionSpec {
                    mode: SelectionMode::Single,
                    min: 1,
                    max: 1,
                },
                start_no: 1,
                end_no: 3,
                options: vec![
                    OptionSpec {
                        code: "A".to_string(),
                        value: "A".to_string(),
                    },
                    OptionSpec {
                        code: "B".to_string(),
                        value: "B".to_string(),
                    },
                    OptionSpec {
                        code: "C".to_string(),
                        value: "C".to_string(),
                    },
                    OptionSpec {
                        code: "D".to_string(),
                        value: "D".to_string(),
                    },
                ],
                grid: Some(OmrGridSpec {
                    origin: PointSpec {
                        x: 56.0,
                        y: 166.0,
                        coordinate: Some(CoordinateType::Page),
                        anchor: Some(BubbleAnchor::Center),
                    },
                    bubble: OmrBubbleSpec {
                        width: 12.0,
                        height: 12.0,
                        ..omr_bubble()
                    },
                    layout: GridLayoutSpec::CustomRow {
                        question_layout: QuestionLayoutSpec {
                            layout_type: QuestionLayoutType::Row,
                            rows: vec![
                                QuestionRowSpec {
                                    count: 2,
                                    offset: GapSpec { x: 0.0, y: 0.0 },
                                    gap: GapSpec { x: 80.0, y: 0.0 },
                                },
                                QuestionRowSpec {
                                    count: 1,
                                    offset: GapSpec { x: 0.0, y: 40.0 },
                                    gap: GapSpec { x: 80.0, y: 0.0 },
                                },
                            ],
                        },
                        bubble_layout: BubbleLayoutSpec {
                            direction: BubbleDirection::Horizontal,
                            count: 4,
                            gap: GapSpec { x: 28.0, y: 0.0 },
                        },
                    },
                    threshold: Some(ThresholdSpec {
                        filled: 0.6,
                        empty: 0.25,
                    }),
                }),
            }),
        }
    }

    #[test]
    fn expands_student_id_matrix_center_anchored_bubbles() {
        let template = template_with_regions(vec![student_id_region()]);
        let bubbles = expand_template_bubbles(&template).unwrap();
        assert_eq!(bubbles.len(), 20);
        assert_eq!(bubbles[0].field_label, "studentId[0]");
        assert_eq!(bubbles[0].value, "0");
        assert_eq!(bubbles[0].region.x, 51.0);
        assert_eq!(bubbles[0].region.y, 67.0);
        assert_eq!(bubbles[10].field_label, "studentId[1]");
        assert_eq!(bubbles[10].region.x, 67.0);
        assert_eq!(bubbles[0].threshold.unwrap().filled, 0.5);
    }

    #[test]
    fn expands_choice_custom_rows() {
        let template = template_with_regions(vec![choice_region()]);
        let bubbles = expand_template_bubbles(&template).unwrap();
        assert_eq!(bubbles.len(), 12);
        assert_eq!(bubbles[0].field_label, "q1");
        assert_eq!(bubbles[0].region.x, 50.0);
        assert_eq!(bubbles[3].value, "D");
        assert_eq!(bubbles[4].field_label, "q2");
        assert_eq!(bubbles[8].field_label, "q3");
        assert_eq!(bubbles[8].region.y, 200.0);
    }

    #[test]
    fn rejects_out_of_bounds_bubble() {
        let mut region = student_id_region();
        if let FieldSpec::StudentId(field) = &mut region.field {
            field.grid.as_mut().unwrap().origin.x = 298.0;
        }
        let template = template_with_regions(vec![region]);
        let error = expand_template_bubbles(&template).expect_err("out of bounds is invalid");
        assert!(error.message().contains("outside template page"));
    }
}
