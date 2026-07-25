use answer_sheet_engine::template::{
    AnswerSheetTemplate, BubbleDirection, BubbleSize, FieldBlock, FieldType, Gap, TemplateDefaults,
};
use answer_sheet_engine::template_lint::{lint_template, TemplateLintCode, TemplateLintSeverity};
use fusion_core::{ImageSize, Point};

fn valid_template() -> AnswerSheetTemplate {
    AnswerSheetTemplate {
        template_id: "lint-valid-v1".to_string(),
        version: "1.0.0".to_string(),
        page: ImageSize {
            width: 120,
            height: 100,
        },
        defaults: TemplateDefaults {
            bubble_width: 10.0,
            bubble_height: 10.0,
            empty_value: "".to_string(),
        },
        field_blocks: vec![FieldBlock {
            block_id: "choice_block".to_string(),
            field_type: FieldType::SingleChoice,
            field_labels: vec!["q1..2".to_string()],
            bubble_values: vec![
                "A".to_string(),
                "B".to_string(),
                "C".to_string(),
                "D".to_string(),
            ],
            origin: Point { x: 10.0, y: 10.0 },
            bubble_gap: Gap { x: 12.0, y: 0.0 },
            label_gap: Gap { x: 0.0, y: 20.0 },
            direction: BubbleDirection::Horizontal,
            bubble_size: Some(BubbleSize {
                width: 8.0,
                height: 8.0,
            }),
        }],
        output_columns: vec!["q1".to_string(), "q2".to_string()],
    }
}

#[test]
fn valid_template_has_no_lint_diagnostics() {
    let diagnostics = lint_template(&valid_template());
    assert!(
        diagnostics.is_empty(),
        "unexpected diagnostics: {diagnostics:?}"
    );
}

#[test]
fn duplicate_field_labels_are_reported_with_stable_code_and_path() {
    let mut template = valid_template();
    template.field_blocks[0].field_labels = vec!["q1".to_string(), "q1".to_string()];

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::DuplicateFieldLabel
                && diagnostic.severity == TemplateLintSeverity::Error
                && diagnostic.path == "/field_blocks/0/field_labels/1"
                && diagnostic.message.contains("q1")
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn invalid_geometry_is_reported_without_panicking() {
    let mut template = valid_template();
    template.field_blocks[0].bubble_size = Some(BubbleSize {
        width: 0.0,
        height: 8.0,
    });

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::InvalidBubbleSize
                && diagnostic.path == "/field_blocks/0/bubble_size"
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn out_of_bounds_expanded_bubbles_are_reported() {
    let mut template = valid_template();
    template.field_blocks[0].origin.x = 118.0;

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::BubbleRegionOutOfBounds
                && diagnostic.path == "/field_blocks/0"
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn invalid_ranges_are_reported() {
    let mut template = valid_template();
    template.field_blocks[0].field_labels = vec!["q5..3".to_string()];

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::InvalidRange
                && diagnostic.path == "/field_blocks/0/field_labels/0"
        }),
        "diagnostics: {diagnostics:?}"
    );
}

#[test]
fn output_column_ranges_match_expanded_field_labels() {
    let mut template = valid_template();
    template.field_blocks[0].field_labels = vec!["q1..2".to_string()];
    template.output_columns = vec!["q1..2".to_string()];

    let diagnostics = lint_template(&template);

    assert!(diagnostics.is_empty(), "diagnostics: {diagnostics:?}");
}

#[test]
fn output_column_mismatches_are_warnings() {
    let mut template = valid_template();
    template.output_columns = vec!["q1".to_string(), "ghost".to_string()];

    let diagnostics = lint_template(&template);

    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::UnusedOutputColumn
                && diagnostic.severity == TemplateLintSeverity::Warning
                && diagnostic.path == "/output_columns/1"
        }),
        "diagnostics: {diagnostics:?}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.code == TemplateLintCode::MissingOutputColumn
                && diagnostic.severity == TemplateLintSeverity::Warning
                && diagnostic.path == "/output_columns"
        }),
        "diagnostics: {diagnostics:?}"
    );
}
