use answer_sheet_engine::template::*;
use answer_sheet_engine::template_lint::{lint_template, TemplateLintCode, TemplateLintSeverity};

fn valid_template() -> AnswerSheetTemplate {
    AnswerSheetTemplate {
        schema_version: "1.1".to_string(),
        template: TemplateMetadata {
            template_id: "lint-valid-v1".to_string(),
            name: "Lint Valid".to_string(),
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
        calibration: Some(CalibrationSpec {
            enabled: false,
            markers: vec![],
            transform: None,
        }),
        regions: vec![choice_region()],
        output_schema: Some(OutputSchema {
            fields: vec![OutputFieldSpec {
                name: "q1".to_string(),
                field_type: Some("choice".to_string()),
            }],
        }),
    }
}

fn choice_region() -> RegionSpec {
    RegionSpec {
        region_id: "choice_1_2".to_string(),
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
            end_no: 2,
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
                    shape: Some("CIRCLE".to_string()),
                    color: Some("BLACK_GRAY".to_string()),
                    anchor: BubbleAnchor::Center,
                },
                layout: GridLayoutSpec::CustomRow {
                    question_layout: QuestionLayoutSpec {
                        layout_type: QuestionLayoutType::Row,
                        rows: vec![QuestionRowSpec {
                            count: 2,
                            offset: GapSpec { x: 0.0, y: 0.0 },
                            gap: GapSpec { x: 80.0, y: 0.0 },
                        }],
                    },
                    bubble_layout: BubbleLayoutSpec {
                        direction: BubbleDirection::Horizontal,
                        count: 4,
                        gap: GapSpec { x: 28.0, y: 0.0 },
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

#[test]
fn valid_asts_1_1_template_has_no_lint_diagnostics() {
    let diagnostics = lint_template(&valid_template());
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
}

#[test]
fn omr_question_without_grid_is_reported() {
    let mut template = valid_template();
    if let FieldSpec::Question(field) = &mut template.regions[0].field {
        field.grid = None;
    }

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::MissingOmrGrid
                && diagnostic.severity == TemplateLintSeverity::Error
                && diagnostic.path == "/regions/0/field/grid"
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn threshold_empty_above_filled_is_reported() {
    let mut template = valid_template();
    if let FieldSpec::Question(field) = &mut template.regions[0].field {
        field.grid.as_mut().unwrap().threshold = Some(ThresholdSpec {
            filled: 0.3,
            empty: 0.7,
        });
    }

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::InvalidThreshold
                && diagnostic.path == "/regions/0/field/grid/threshold"
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn bubble_region_out_of_bounds_is_reported() {
    let mut template = valid_template();
    if let FieldSpec::Question(field) = &mut template.regions[0].field {
        field.grid.as_mut().unwrap().origin.x = 298.0;
    }

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::BubbleRegionOutOfBounds
                && diagnostic.message.contains("outside template page")
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn invalid_field_engine_pairing_is_reported() {
    let mut template = valid_template();
    template.regions[0].recognition.engine = RecognitionEngine::Ocr;

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::FieldEngineMismatch
                && diagnostic.path == "/regions/0/recognition/engine"
        }),
        "diagnostics: {diagnostics:?}"
    );
}
