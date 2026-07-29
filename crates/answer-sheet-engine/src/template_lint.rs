use crate::layout::expand_template_bubbles;
use crate::template::{
    AnswerSheetTemplate, FieldSpec, GridLayoutSpec, RecognitionEngine, RegionSpec,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLintSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLintCode {
    UnsupportedSchemaVersion,
    EmptyTemplateId,
    EmptyTemplateVersion,
    InvalidPageSize,
    EmptyRegionId,
    DuplicateRegionId,
    InvalidRegionGeometry,
    UnsupportedRegionCoordinate,
    FieldEngineMismatch,
    MissingOmrGrid,
    InvalidGridLayout,
    InvalidBubbleSize,
    InvalidThreshold,
    InvalidQuestionRange,
    InvalidQuestionOptions,
    BubbleRegionOutOfBounds,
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
}

pub fn lint_template(template: &AnswerSheetTemplate) -> Vec<TemplateLintDiagnostic> {
    let mut diagnostics = Vec::new();
    lint_template_identity(template, &mut diagnostics);
    lint_regions(template, &mut diagnostics);
    if diagnostics
        .iter()
        .all(|diagnostic| diagnostic.severity != TemplateLintSeverity::Error)
    {
        if let Err(error) = expand_template_bubbles(template) {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::BubbleRegionOutOfBounds,
                "/regions",
                error.message().to_string(),
            ));
        }
    }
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
    if template.schema_version.trim() != "1.1" {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::UnsupportedSchemaVersion,
            "/schemaVersion",
            "schemaVersion must be 1.1",
        ));
    }
    if template.template.template_id.trim().is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyTemplateId,
            "/template/templateId",
            "template.templateId must not be empty",
        ));
    }
    if template.template.version.trim().is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyTemplateVersion,
            "/template/version",
            "template.version must not be empty",
        ));
    }
    let page = template.document.page_size;
    if !positive(page.width) || !positive(page.height) {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidPageSize,
            "/document/pageSize",
            "page width and height must be finite and greater than zero",
        ));
    }
}

fn lint_regions(template: &AnswerSheetTemplate, diagnostics: &mut Vec<TemplateLintDiagnostic>) {
    let mut region_ids = HashSet::new();
    for (index, region) in template.regions.iter().enumerate() {
        let path = format!("/regions/{index}");
        lint_region_id(region, &path, &mut region_ids, diagnostics);
        lint_region_geometry(region, &path, diagnostics);
        lint_field_engine(region, &path, diagnostics);
    }
}

fn lint_region_id(
    region: &RegionSpec,
    path: &str,
    seen: &mut HashSet<String>,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    let trimmed = region.region_id.trim();
    if trimmed.is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyRegionId,
            format!("{path}/regionId"),
            "regionId must not be empty",
        ));
    } else if !seen.insert(trimmed.to_string()) {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::DuplicateRegionId,
            format!("{path}/regionId"),
            format!("duplicate regionId: {trimmed}"),
        ));
    }
}

fn lint_region_geometry(
    region: &RegionSpec,
    path: &str,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    let geometry = region.geometry;
    if !positive(geometry.width)
        || !positive(geometry.height)
        || !geometry.x.is_finite()
        || !geometry.y.is_finite()
    {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidRegionGeometry,
            format!("{path}/geometry"),
            "region geometry must have finite coordinates and positive size",
        ));
    }
}

fn lint_field_engine(
    region: &RegionSpec,
    path: &str,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    match (&region.field, &region.recognition.engine) {
        (FieldSpec::StudentId(field), RecognitionEngine::Omr) => {
            let Some(grid) = &field.grid else {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::MissingOmrGrid,
                    format!("{path}/field/grid"),
                    "OMR student ID field must define grid",
                ));
                return;
            };
            if !matches!(grid.layout, GridLayoutSpec::Matrix { .. }) {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::InvalidGridLayout,
                    format!("{path}/field/grid/layout"),
                    "STUDENT_ID OMR_NUMBER field must use MATRIX layout",
                ));
            }
            lint_grid(grid, path, diagnostics);
        }
        (FieldSpec::Question(field), RecognitionEngine::Omr) => {
            if field.start_no == 0 || field.end_no < field.start_no {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::InvalidQuestionRange,
                    format!("{path}/field"),
                    "question startNo/endNo range is invalid",
                ));
            }
            if field.options.is_empty() {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::InvalidQuestionOptions,
                    format!("{path}/field/options"),
                    "choice question must define options",
                ));
            }
            let Some(grid) = &field.grid else {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::MissingOmrGrid,
                    format!("{path}/field/grid"),
                    "OMR question field must define grid",
                ));
                return;
            };
            if !matches!(grid.layout, GridLayoutSpec::CustomRow { .. }) {
                diagnostics.push(TemplateLintDiagnostic::error(
                    TemplateLintCode::InvalidGridLayout,
                    format!("{path}/field/grid/layout"),
                    "QUESTION CHOICE field must use CUSTOM_ROW layout",
                ));
            }
            lint_grid(grid, path, diagnostics);
        }
        (FieldSpec::StudentId(_) | FieldSpec::Question(_), _) => {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::FieldEngineMismatch,
                format!("{path}/recognition/engine"),
                "STUDENT_ID and QUESTION fields require OMR recognition",
            ));
        }
        (_, RecognitionEngine::Omr) => diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::FieldEngineMismatch,
            format!("{path}/field"),
            "OMR recognition requires STUDENT_ID or QUESTION field",
        )),
        _ => {}
    }
}

fn lint_grid(
    grid: &crate::template::OmrGridSpec,
    path: &str,
    diagnostics: &mut Vec<TemplateLintDiagnostic>,
) {
    if !positive(grid.bubble.width) || !positive(grid.bubble.height) {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidBubbleSize,
            format!("{path}/field/grid/bubble"),
            "bubble width and height must be finite and greater than zero",
        ));
    }
    if let Some(threshold) = grid.threshold {
        if !threshold.filled.is_finite()
            || !threshold.empty.is_finite()
            || threshold.empty > threshold.filled
        {
            diagnostics.push(TemplateLintDiagnostic::error(
                TemplateLintCode::InvalidThreshold,
                format!("{path}/field/grid/threshold"),
                "threshold empty must be less than or equal to filled",
            ));
        }
    }
}

fn positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}
