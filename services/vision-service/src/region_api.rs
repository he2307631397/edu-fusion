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
    pub question_count: u32,
    pub options: Vec<String>,
    pub orientation: OmrOrientation,
    pub multi_select: bool,
    pub question_order: QuestionOrder,
    pub option_order: OptionOrder,
    pub threshold_policy: ThresholdPolicy,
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
    if layout.question_count == 0 {
        return Err(RegionApiValidationError::new(
            "invalid_omr_layout",
            format!("OMR rule {region_type} question_count must be greater than zero"),
        ));
    }
    if layout.options.is_empty() || layout.options.iter().any(|option| option.trim().is_empty()) {
        return Err(RegionApiValidationError::new(
            "invalid_omr_layout",
            format!("OMR rule {region_type} options must be non-empty"),
        ));
    }
    Ok(())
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
