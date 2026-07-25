use crate::field_range::expand_field_labels;
use crate::template::{AnswerSheetTemplate, BubbleDirection, BubbleSize, FieldBlock, FieldType};
use fusion_core::Region;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLintSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLintCode {
    EmptyTemplateId,
    EmptyVersion,
    InvalidPageSize,
    InvalidDefaultBubbleSize,
    EmptyFieldBlockId,
    DuplicateFieldBlockId,
    EmptyFieldLabels,
    EmptyFieldLabel,
    DuplicateFieldLabel,
    EmptyBubbleValues,
    EmptyBubbleValue,
    DuplicateBubbleValue,
    InvalidGap,
    InvalidBubbleSize,
    InvalidBubbleRegion,
    BubbleRegionOutOfBounds,
    InvalidRange,
    InconsistentChoiceDefinition,
    UnusedOutputColumn,
    MissingOutputColumn,
    DigitFieldNonDigitValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateLintDiagnostic {
    pub code: TemplateLintCode,
    pub severity: TemplateLintSeverity,
    pub path: String,
    pub message: String,
}

impl TemplateLintDiagnostic {
    fn error(code: TemplateLintCode, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            severity: TemplateLintSeverity::Error,
            path: path.into(),
            message: message.into(),
        }
    }

    fn warning(
        code: TemplateLintCode,
        path: impl Into<String>,
        message: impl Into<String>,
    ) -> Self {
        Self {
            code,
            severity: TemplateLintSeverity::Warning,
            path: path.into(),
            message: message.into(),
        }
    }
}

pub fn lint_template(template: &AnswerSheetTemplate) -> Vec<TemplateLintDiagnostic> {
    let mut diagnostics = Vec::new();
    lint_template_identity(template, &mut diagnostics);
    lint_blocks(template, &mut diagnostics);
    lint_output_columns(template, &mut diagnostics);
    diagnostics
}

pub fn lint_errors(diagnostics: &[TemplateLintDiagnostic]) -> Vec<&TemplateLintDiagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == TemplateLintSeverity::Error)
        .collect()
}

fn lint_template_identity(
    template: &AnswerSheetTemplate,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    if template.template_id.trim().is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyTemplateId,
            "/template_id",
            "template_id must not be empty",
        ));
    }
    if template.version.trim().is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyVersion,
            "/version",
            "version must not be empty",
        ));
    }
    if template.page.width == 0 || template.page.height == 0 {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidPageSize,
            "/page",
            "page width and height must be greater than zero",
        ));
    }
    if !template.defaults.bubble_width.is_finite()
        || !template.defaults.bubble_height.is_finite()
        || template.defaults.bubble_width <= 0.0
        || template.defaults.bubble_height <= 0.0
    {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidDefaultBubbleSize,
            "/defaults",
            "default bubble dimensions must be finite and greater than zero",
        ));
    }
}

fn lint_blocks(template: &AnswerSheetTemplate, diagnostics: &mut Vec<TemplateLintDiagnostic>) {
    let mut block_ids = HashSet::new();
    let mut global_labels: HashMap<String, String> = HashMap::new();

    for (block_index, block) in template.field_blocks.iter().enumerate() {
        let block_path = format!("/field_blocks/{block_index}");
        lint_block_id(block, block_index, &mut block_ids, diagnostics);
        lint_labels(block, block_index, &mut global_labels, diagnostics);
        lint_values(block, block_index, diagnostics);
        lint_gaps(block, block_index, diagnostics);
        lint_block_choice_definition(block, block_index, diagnostics);
        lint_bubble_regions(template, block, &block_path, diagnostics);
    }
}

fn lint_block_id(
    block: &FieldBlock,
    block_index: usize,
    seen: &mut HashSet<String>,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    let path = format!("/field_blocks/{block_index}/block_id");
    let trimmed = block.block_id.trim();
    if trimmed.is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyFieldBlockId,
            path,
            "field block id must not be empty",
        ));
        return;
    }
    if !seen.insert(trimmed.to_string()) {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::DuplicateFieldBlockId,
            path,
            format!("duplicate field block id: {trimmed}"),
        ));
    }
}

fn lint_labels(
    block: &FieldBlock,
    block_index: usize,
    global_labels: &mut HashMap<String, String>,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    if block.field_labels.is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyFieldLabels,
            format!("/field_blocks/{block_index}/field_labels"),
            "field block must define field labels",
        ));
        return;
    }

    let mut label_paths = Vec::new();
    for (label_index, label) in block.field_labels.iter().enumerate() {
        let path = format!("/field_blocks/{block_index}/field_labels/{label_index}");
        if label.trim().is_empty() {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::EmptyFieldLabel,
                path.clone(),
                "field label must not be empty",
            ));
        }
        label_paths.push(path);
    }

    let expanded = match expand_field_labels(&block.field_labels) {
        Ok(labels) => labels,
        Err(error) => {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::InvalidRange,
                label_paths
                    .first()
                    .cloned()
                    .unwrap_or_else(|| format!("/field_blocks/{block_index}/field_labels")),
                error.message().to_string(),
            ));
            return;
        }
    };

    let mut local_label_paths = expanded_label_paths(block, block_index, &expanded);
    for label in expanded {
        let path = local_label_paths
            .get_mut(&label)
            .and_then(VecDeque::pop_front)
            .unwrap_or_else(|| format!("/field_blocks/{block_index}/field_labels"));
        if let Some(first_path) = global_labels.get(&label) {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::DuplicateFieldLabel,
                path,
                format!("duplicate field label {label}; first seen at {first_path}"),
            ));
        } else {
            global_labels.insert(label, path);
        }
    }
}

fn expanded_label_paths(
    block: &FieldBlock,
    block_index: usize,
    expanded: &[String],
) -> HashMap<String, VecDeque<String>> {
    let mut paths = HashMap::new();
    let mut expanded_index = 0usize;
    for (source_index, source_label) in block.field_labels.iter().enumerate() {
        let source_path = format!("/field_blocks/{block_index}/field_labels/{source_index}");
        let Ok(source_expanded) = expand_field_labels(std::slice::from_ref(source_label)) else {
            continue;
        };
        for label in source_expanded {
            if expanded.get(expanded_index) == Some(&label) {
                paths
                    .entry(label)
                    .or_insert_with(VecDeque::new)
                    .push_back(source_path.clone());
            }
            expanded_index += 1;
        }
    }
    paths
}

fn lint_values(
    block: &FieldBlock,
    block_index: usize,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    if block.bubble_values.is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyBubbleValues,
            format!("/field_blocks/{block_index}/bubble_values"),
            "field block must define bubble values",
        ));
        return;
    }

    let mut seen = HashSet::new();
    for (value_index, value) in block.bubble_values.iter().enumerate() {
        let path = format!("/field_blocks/{block_index}/bubble_values/{value_index}");
        let trimmed = value.trim();
        if trimmed.is_empty() {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::EmptyBubbleValue,
                path.clone(),
                "bubble value must not be empty",
            ));
            continue;
        }
        if !seen.insert(trimmed.to_string()) {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::DuplicateBubbleValue,
                path.clone(),
                format!("duplicate bubble value: {trimmed}"),
            ));
        }
        if block.field_type == FieldType::DigitBubbles
            && !(trimmed.len() == 1 && trimmed.as_bytes()[0].is_ascii_digit())
        {
            diagnostics.push(TemplateLintDiagnostic::warning(
                TemplateLintCode::DigitFieldNonDigitValue,
                path,
                format!("digit bubble value should be one ASCII digit: {trimmed}"),
            ));
        }
    }
}

fn lint_gaps(
    block: &FieldBlock,
    block_index: usize,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    if !block.bubble_gap.x.is_finite()
        || !block.bubble_gap.y.is_finite()
        || block.bubble_gap.x < 0.0
        || block.bubble_gap.y < 0.0
    {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidGap,
            format!("/field_blocks/{block_index}/bubble_gap"),
            "bubble gap values must be finite and non-negative",
        ));
    }
    if !block.label_gap.x.is_finite()
        || !block.label_gap.y.is_finite()
        || block.label_gap.x < 0.0
        || block.label_gap.y < 0.0
    {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidGap,
            format!("/field_blocks/{block_index}/label_gap"),
            "label gap values must be finite and non-negative",
        ));
    }
}

fn lint_block_choice_definition(
    block: &FieldBlock,
    block_index: usize,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    if matches!(
        block.field_type,
        FieldType::SingleChoice | FieldType::MultipleChoice
    ) {
        let unique_values = block
            .bubble_values
            .iter()
            .map(|value| value.trim())
            .filter(|value| !value.is_empty())
            .collect::<HashSet<_>>();
        if unique_values.len() < 2 {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::InconsistentChoiceDefinition,
                format!("/field_blocks/{block_index}/bubble_values"),
                "choice fields must define at least two unique bubble values",
            ));
        }
    }
}

fn lint_bubble_regions(
    template: &AnswerSheetTemplate,
    block: &FieldBlock,
    block_path: &str,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    let Some(labels) = expand_field_labels(&block.field_labels).ok() else {
        return;
    };
    let bubble_size = block.bubble_size.unwrap_or(BubbleSize {
        width: template.defaults.bubble_width,
        height: template.defaults.bubble_height,
    });
    if !bubble_size.width.is_finite()
        || !bubble_size.height.is_finite()
        || bubble_size.width <= 0.0
        || bubble_size.height <= 0.0
    {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidBubbleSize,
            format!("{block_path}/bubble_size"),
            "bubble dimensions must be finite and greater than zero",
        ));
        return;
    }

    for label_index in 0..labels.len() {
        for value_index in 0..block.bubble_values.len() {
            let label_offset_x = block.label_gap.x * label_index as f32;
            let label_offset_y = block.label_gap.y * label_index as f32;
            let (value_offset_x, value_offset_y) = match block.direction {
                BubbleDirection::Horizontal | BubbleDirection::Vertical => (
                    block.bubble_gap.x * value_index as f32,
                    block.bubble_gap.y * value_index as f32,
                ),
            };
            let region = match Region::new(
                block.origin.x + label_offset_x + value_offset_x,
                block.origin.y + label_offset_y + value_offset_y,
                bubble_size.width,
                bubble_size.height,
            ) {
                Ok(region) => region,
                Err(error) => {
                    diagnostics.push(TemplateLintDiagnostic::error(
                        TemplateLintCode::InvalidBubbleRegion,
                        block_path.to_string(),
                        error.message().to_string(),
                    ));
                    return;
                }
            };
            if !region.fits_in(template.page) {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::BubbleRegionOutOfBounds,
                    block_path.to_string(),
                    format!(
                        "bubble region is outside template page for block {}",
                        block.block_id
                    ),
                ));
                return;
            }
        }
    }
}

fn lint_output_columns(
    template: &AnswerSheetTemplate,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    let mut expanded_labels = HashSet::new();
    for block in &template.field_blocks {
        if let Ok(labels) = expand_field_labels(&block.field_labels) {
            expanded_labels.extend(labels);
        }
    }

    let output_columns = template
        .output_columns
        .iter()
        .flat_map(|column| {
            expand_field_labels(std::slice::from_ref(column))
                .unwrap_or_else(|_| vec![column.to_string()])
        })
        .collect::<HashSet<_>>();

    for (index, column) in template.output_columns.iter().enumerate() {
        let column_labels = expand_field_labels(std::slice::from_ref(column))
            .unwrap_or_else(|_| vec![column.to_string()]);
        if column_labels
            .iter()
            .any(|column_label| !expanded_labels.contains(column_label))
        {
            diagnostics.push(TemplateLintDiagnostic::warning(
                TemplateLintCode::UnusedOutputColumn,
                format!("/output_columns/{index}"),
                format!("output column is not produced by any field label: {column}"),
            ));
        }
    }

    let mut missing = expanded_labels
        .iter()
        .filter(|label| !output_columns.contains(label.as_str()))
        .cloned()
        .collect::<Vec<_>>();
    missing.sort();
    if !missing.is_empty() {
        diagnostics.push(TemplateLintDiagnostic::warning(
            TemplateLintCode::MissingOutputColumn,
            "/output_columns",
            format!(
                "expanded field labels missing from output_columns: {}",
                missing.join(", ")
            ),
        ));
    }
}
