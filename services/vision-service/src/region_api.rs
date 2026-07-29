use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionBatchRequest {
    pub request_id: String,
    pub template_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recognition_rules: Option<BTreeMap<String, RegionRule>>,
    pub sheets: Vec<RegionBatchSheet>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionBatchSheet {
    pub sheet_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_id: Option<String>,
    pub oss_key: String,
    pub regions: Vec<RegionBatchRegion>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionBatchRegion {
    pub region_id: String,
    pub region_type: String,
    pub method: RegionMethod,
    pub region: RegionRect,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionRule {
    pub method: RegionMethod,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ocr_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub layout: Option<OmrLayoutRule>,
}

impl RegionRule {
    pub fn ocr(profile: impl Into<String>) -> Self {
        Self {
            method: RegionMethod::Ocr,
            ocr_profile: Some(profile.into()),
            layout: None,
        }
    }

    pub fn method(&self) -> RegionMethod {
        self.method
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmrLayoutRule {
    #[serde(
        rename = "pageDimensions",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub page_dimensions: Option<OmrPageDimensions>,
    #[serde(rename = "bubbleDimensions")]
    pub bubble_dimensions: OmrBubbleDimensions,
    #[serde(rename = "fieldBlocks")]
    pub field_blocks: Vec<OmrFieldBlock>,
    #[serde(
        rename = "outputColumns",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub output_columns: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmrPageDimensions {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmrBubbleDimensions {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmrFieldBlock {
    #[serde(rename = "fieldType")]
    pub field_type: OmrFieldType,
    #[serde(rename = "fieldLabels")]
    pub field_labels: Vec<String>,
    #[serde(rename = "bubbleValues")]
    pub bubble_values: Vec<String>,
    pub origin: OmrPoint,
    #[serde(rename = "bubblesGap")]
    pub bubbles_gap: OmrGap,
    #[serde(rename = "labelsGap")]
    pub labels_gap: OmrGap,
    pub direction: OmrDirection,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub method: Option<RegionMethod>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrFieldType {
    SingleChoice,
    MultipleChoice,
    DigitBubbles,
    CustomBubbles,
}

impl OmrFieldType {
    pub fn allows_multiple(&self) -> bool {
        matches!(self, Self::MultipleChoice | Self::CustomBubbles)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmrPoint {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub coordinate: Option<OmrCoordinate>,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrCoordinate {
    Page,
    Region,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OmrGap {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegionMethod {
    Ocr,
    Omr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrOrientation {
    Vertical,
    Horizontal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestionOrder {
    TopToBottom,
    LeftToRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OptionOrder {
    LeftToRight,
    TopToBottom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThresholdPolicy {
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RegionRect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl RegionRect {
    pub fn is_valid(self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
            && self.width > 0.0
            && self.height > 0.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RegionBatchLimits {
    pub max_sheets_per_request: usize,
    pub max_regions_per_sheet: usize,
}

impl Default for RegionBatchLimits {
    fn default() -> Self {
        Self {
            max_sheets_per_request: 50,
            max_regions_per_sheet: 100,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionApiValidationError {
    code: &'static str,
    message: String,
}

impl RegionApiValidationError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }

    pub fn code(&self) -> &'static str {
        self.code
    }
}

impl std::fmt::Display for RegionApiValidationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for RegionApiValidationError {}

pub fn validate_region_batch_request(
    request: &RegionBatchRequest,
    limits: RegionBatchLimits,
) -> Result<(), RegionApiValidationError> {
    require_non_empty("empty_request_id", "request_id", &request.request_id)?;
    require_non_empty("empty_template_id", "template_id", &request.template_id)?;

    if request.sheets.len() > limits.max_sheets_per_request {
        return Err(RegionApiValidationError::new(
            "too_many_sheets",
            format!(
                "request contains {} sheets, limit is {}",
                request.sheets.len(),
                limits.max_sheets_per_request
            ),
        ));
    }
    if request.sheets.is_empty() {
        return Err(RegionApiValidationError::new(
            "empty_sheets",
            "request must include at least one sheet",
        ));
    }

    validate_rules(request.recognition_rules.as_ref())?;

    let mut sheet_ids = BTreeSet::new();
    for sheet in &request.sheets {
        require_non_empty("empty_sheet_id", "sheet_id", &sheet.sheet_id)?;
        require_non_empty("empty_oss_key", "oss_key", &sheet.oss_key)?;
        if !sheet_ids.insert(sheet.sheet_id.as_str()) {
            return Err(RegionApiValidationError::new(
                "duplicate_sheet_id",
                format!("duplicate sheet_id: {}", sheet.sheet_id),
            ));
        }
        if sheet.regions.is_empty() {
            return Err(RegionApiValidationError::new(
                "empty_regions",
                format!("sheet {} must include at least one region", sheet.sheet_id),
            ));
        }
        if sheet.regions.len() > limits.max_regions_per_sheet {
            return Err(RegionApiValidationError::new(
                "too_many_regions",
                format!(
                    "sheet {} contains {} regions, limit is {}",
                    sheet.sheet_id,
                    sheet.regions.len(),
                    limits.max_regions_per_sheet
                ),
            ));
        }

        let mut region_ids = BTreeSet::new();
        for region in &sheet.regions {
            require_non_empty("empty_region_id", "region_id", &region.region_id)?;
            require_non_empty("empty_region_type", "region_type", &region.region_type)?;
            if !region_ids.insert(region.region_id.as_str()) {
                return Err(RegionApiValidationError::new(
                    "duplicate_region_id",
                    format!(
                        "duplicate region_id {} in sheet {}",
                        region.region_id, sheet.sheet_id
                    ),
                ));
            }
            if !region.region.is_valid() {
                return Err(RegionApiValidationError::new(
                    "invalid_region_geometry",
                    format!(
                        "region {} coordinates must be finite with positive width and height",
                        region.region_id
                    ),
                ));
            }
        }
    }

    Ok(())
}

fn validate_rules(
    rules: Option<&BTreeMap<String, RegionRule>>,
) -> Result<(), RegionApiValidationError> {
    let Some(rules) = rules else {
        return Ok(());
    };

    for (region_type, rule) in rules {
        require_non_empty("empty_region_type", "recognition_rules key", region_type)?;
        match rule.method {
            RegionMethod::Ocr => {
                if rule.layout.is_some() {
                    return Err(RegionApiValidationError::new(
                        "rule_method_mismatch",
                        format!("OCR rule {region_type} must not include OMR layout"),
                    ));
                }
            }
            RegionMethod::Omr => {
                if rule.ocr_profile.is_some() {
                    return Err(RegionApiValidationError::new(
                        "rule_method_mismatch",
                        format!("OMR rule {region_type} must not include OCR profile"),
                    ));
                }
                let Some(layout) = rule.layout.as_ref() else {
                    return Err(RegionApiValidationError::new(
                        "rule_method_mismatch",
                        format!("OMR rule {region_type} must include layout"),
                    ));
                };
                validate_omr_layout(region_type, layout)?;
            }
        }
    }

    Ok(())
}

fn validate_omr_layout(
    region_type: &str,
    layout: &OmrLayoutRule,
) -> Result<(), RegionApiValidationError> {
    if !is_positive(layout.bubble_dimensions.width) || !is_positive(layout.bubble_dimensions.height)
    {
        return Err(RegionApiValidationError::new(
            "invalid_omr_layout",
            format!("OMR rule {region_type} bubbleDimensions must be positive"),
        ));
    }
    if let Some(page_dimensions) = layout.page_dimensions {
        if !is_positive(page_dimensions.width) || !is_positive(page_dimensions.height) {
            return Err(RegionApiValidationError::new(
                "invalid_omr_layout",
                format!("OMR rule {region_type} pageDimensions must be positive"),
            ));
        }
    }
    if layout.field_blocks.is_empty() {
        return Err(RegionApiValidationError::new(
            "invalid_omr_layout",
            format!("OMR rule {region_type} fieldBlocks must be non-empty"),
        ));
    }
    for (index, block) in layout.field_blocks.iter().enumerate() {
        if block.field_labels.is_empty()
            || block
                .field_labels
                .iter()
                .any(|label| label.trim().is_empty())
        {
            return Err(RegionApiValidationError::new(
                "invalid_omr_layout",
                format!(
                    "OMR rule {region_type} fieldBlocks[{index}].fieldLabels must be non-empty"
                ),
            ));
        }
        if block.bubble_values.is_empty()
            || block
                .bubble_values
                .iter()
                .any(|value| value.trim().is_empty())
        {
            return Err(RegionApiValidationError::new(
                "invalid_omr_layout",
                format!(
                    "OMR rule {region_type} fieldBlocks[{index}].bubbleValues must be non-empty"
                ),
            ));
        }
        if !block.origin.x.is_finite()
            || !block.origin.y.is_finite()
            || !block.bubbles_gap.x.is_finite()
            || !block.bubbles_gap.y.is_finite()
            || !block.labels_gap.x.is_finite()
            || !block.labels_gap.y.is_finite()
        {
            return Err(RegionApiValidationError::new(
                "invalid_omr_layout",
                format!("OMR rule {region_type} fieldBlocks[{index}] geometry must be finite"),
            ));
        }
        if matches!(block.method, Some(method) if method != RegionMethod::Omr) {
            return Err(RegionApiValidationError::new(
                "rule_method_mismatch",
                format!("OMR rule {region_type} fieldBlocks[{index}].method must be omr"),
            ));
        }
    }
    Ok(())
}

fn is_positive(value: f32) -> bool {
    value.is_finite() && value > 0.0
}

fn require_non_empty(
    code: &'static str,
    field: &str,
    value: &str,
) -> Result<(), RegionApiValidationError> {
    if value.trim().is_empty() {
        return Err(RegionApiValidationError::new(
            code,
            format!("{field} must not be empty"),
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omr_rule_accepts_omrchecker_style_layout() {
        let request: RegionBatchRequest = serde_json::from_value(serde_json::json!({
            "request_id": "req-omr-layout",
            "template_id": "template-omr-layout",
            "recognition_rules": {
                "objective_bubble": {
                    "method": "omr",
                    "layout": {
                        "pageDimensions": { "width": 595.28, "height": 841.89 },
                        "bubbleDimensions": { "width": 12.0, "height": 12.0 },
                        "fieldBlocks": [{
                            "fieldType": "single_choice",
                            "fieldLabels": ["q1"],
                            "bubbleValues": ["A", "B", "C", "D"],
                            "origin": { "x": 24.0, "y": 18.0 },
                            "bubblesGap": { "x": 36.0, "y": 0.0 },
                            "labelsGap": { "x": 0.0, "y": 0.0 },
                            "direction": "horizontal"
                        }],
                        "outputColumns": ["q1"]
                    }
                }
            },
            "sheets": [{
                "sheet_id": "sheet-001",
                "oss_key": "sheets/sheet-001.pdf",
                "regions": [{
                    "region_id": "region-q1",
                    "region_type": "objective_bubble",
                    "method": "omr",
                    "region": { "x": 34.0, "y": 327.0, "width": 527.0, "height": 98.0 }
                }]
            }]
        }))
        .expect("OMRChecker-style layout should deserialize");

        validate_region_batch_request(&request, RegionBatchLimits::default())
            .expect("OMRChecker-style layout should validate");
    }

    #[test]
    fn omr_rule_rejects_empty_field_blocks() {
        let request: RegionBatchRequest = serde_json::from_value(serde_json::json!({
            "request_id": "req-omr-layout",
            "template_id": "template-omr-layout",
            "recognition_rules": {
                "objective_bubble": {
                    "method": "omr",
                    "layout": {
                        "bubbleDimensions": { "width": 12.0, "height": 12.0 },
                        "fieldBlocks": [],
                        "outputColumns": []
                    }
                }
            },
            "sheets": [{
                "sheet_id": "sheet-001",
                "oss_key": "sheets/sheet-001.pdf",
                "regions": [{
                    "region_id": "region-q1",
                    "region_type": "objective_bubble",
                    "method": "omr",
                    "region": { "x": 34.0, "y": 327.0, "width": 527.0, "height": 98.0 }
                }]
            }]
        }))
        .expect("empty fieldBlocks still deserialize");

        let error = validate_region_batch_request(&request, RegionBatchLimits::default())
            .expect_err("empty fieldBlocks should be invalid");

        assert_eq!(error.code(), "invalid_omr_layout");
        assert!(error.to_string().contains("fieldBlocks"));
    }

    #[test]
    fn region_recognition_example_json_is_valid_omrchecker_style_pt_template() {
        let request: RegionBatchRequest =
            serde_json::from_str(include_str!("../examples/region-recognition-request.json"))
                .expect("example request should parse");

        validate_region_batch_request(&request, RegionBatchLimits::default())
            .expect("example request should validate");

        assert_eq!(request.template_id, "ASTS-A4-001");

        let objective_rule = request
            .recognition_rules
            .as_ref()
            .and_then(|rules| rules.get("single_choice"))
            .expect("example includes single_choice rule");
        let layout = objective_rule
            .layout
            .as_ref()
            .expect("objective_bubble is an OMR rule");
        assert_eq!(layout.bubble_dimensions.width, 15.0);
        assert_eq!(layout.bubble_dimensions.height, 9.0);
        assert_eq!(
            layout.field_blocks[0].field_labels,
            vec![
                "q1".to_string(),
                "q2".to_string(),
                "q3".to_string(),
                "q4".to_string(),
                "q5".to_string(),
            ]
        );
        assert_eq!(layout.field_blocks[0].bubbles_gap.x, 19.96);
        assert_eq!(layout.field_blocks[0].labels_gap.x, 101.0);
        assert_eq!(layout.field_blocks[0].origin.x, 72.92);
        assert_eq!(layout.field_blocks[0].origin.y, 385.11);
        assert_eq!(layout.field_blocks[0].method, Some(RegionMethod::Omr));

        let first_region = &request.sheets[0].regions[0].region;
        assert_eq!(first_region.x, 34.76);
        assert_eq!(first_region.y, 99.75);

        let student_id_region = &request.sheets[0].regions[1].region;
        assert_eq!(student_id_region.x, 384.54);
        assert_eq!(student_id_region.y, 154.74);
        assert_eq!(student_id_region.height, 181.72);

        let single_choice_region = &request.sheets[0].regions[2].region;
        assert_eq!(single_choice_region.x, 34.01);
        assert_eq!(single_choice_region.y, 367.21);
        assert_eq!(single_choice_region.width, 527.52);
        assert_eq!(single_choice_region.height, 59.4);

        let multiple_choice_rule = request
            .recognition_rules
            .as_ref()
            .and_then(|rules| rules.get("multiple_choice"))
            .expect("example includes multiple_choice rule");
        let multiple_choice_layout = multiple_choice_rule
            .layout
            .as_ref()
            .expect("multiple_choice is an OMR rule");
        assert_eq!(multiple_choice_layout.field_blocks[0].origin.x, 72.65);
        assert_eq!(multiple_choice_layout.field_blocks[0].origin.y, 468.08);
        assert_eq!(multiple_choice_layout.field_blocks[0].bubbles_gap.x, 19.83);
        assert_eq!(multiple_choice_layout.field_blocks[0].labels_gap.x, 100.47);

        let multiple_choice_region = &request.sheets[0].regions[3].region;
        assert_eq!(multiple_choice_region.x, 34.01);
        assert_eq!(multiple_choice_region.y, 445.93);
        assert_eq!(multiple_choice_region.width, 527.76);
        assert_eq!(multiple_choice_region.height, 36.72);
    }
}
