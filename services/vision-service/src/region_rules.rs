use crate::region_api::{
    OmrBubbleDimensions, OmrDirection, OmrFieldBlock, OmrFieldType, OmrGap, OmrLayoutRule,
    OmrOrientation, OmrPoint, OptionOrder, QuestionOrder, RegionMethod, RegionRule,
    ThresholdPolicy,
};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Default)]
pub struct RegionRuleRegistry {
    templates: HashMap<String, HashMap<String, RegionRule>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleSource {
    Request,
    Registry,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedRegionRule {
    pub rule: RegionRule,
    pub source: RuleSource,
}

#[derive(Debug, thiserror::Error)]
pub enum RegionRuleError {
    #[error("invalid rule registry TOML: {0}")]
    Parse(#[from] toml::de::Error),
    #[error(
        "missing recognition rule for template_id '{template_id}' region_type '{region_type}'"
    )]
    MissingRule {
        template_id: String,
        region_type: String,
    },
}

impl RegionRuleError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Parse(_) => "invalid_rule_registry",
            Self::MissingRule { .. } => "missing_rule",
        }
    }
}

impl RegionRuleRegistry {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_toml_str(text: &str) -> Result<Self, RegionRuleError> {
        let file: RegistryFile = toml::from_str(text)?;
        let mut templates = HashMap::new();
        for template in file.templates {
            let rules = template
                .rules
                .into_iter()
                .map(|(region_type, rule)| (region_type, rule.into()))
                .collect();
            templates.insert(template.template_id, rules);
        }
        Ok(Self { templates })
    }

    pub fn get(&self, template_id: &str, region_type: &str) -> Option<&RegionRule> {
        self.templates
            .get(template_id)
            .and_then(|rules| rules.get(region_type))
    }
}

pub fn resolve_region_rule(
    template_id: &str,
    region_type: &str,
    request_rule: Option<&RegionRule>,
    registry: &RegionRuleRegistry,
    allow_request_rules: bool,
    prefer_request_rules: bool,
) -> Result<ResolvedRegionRule, RegionRuleError> {
    if allow_request_rules && prefer_request_rules {
        if let Some(rule) = request_rule {
            return Ok(ResolvedRegionRule {
                rule: rule.clone(),
                source: RuleSource::Request,
            });
        }
    }

    if let Some(rule) = registry.get(template_id, region_type) {
        return Ok(ResolvedRegionRule {
            rule: rule.clone(),
            source: RuleSource::Registry,
        });
    }

    if allow_request_rules && !prefer_request_rules {
        if let Some(rule) = request_rule {
            return Ok(ResolvedRegionRule {
                rule: rule.clone(),
                source: RuleSource::Request,
            });
        }
    }

    Err(RegionRuleError::MissingRule {
        template_id: template_id.to_string(),
        region_type: region_type.to_string(),
    })
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryFile {
    #[serde(default)]
    templates: Vec<RegistryTemplate>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryTemplate {
    template_id: String,
    #[serde(default)]
    rules: HashMap<String, RegistryRule>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RegistryRule {
    method: RegionMethod,
    ocr_profile: Option<String>,
    question_count: Option<usize>,
    options: Option<Vec<String>>,
    orientation: Option<OmrOrientation>,
    multi_select: Option<bool>,
    question_order: Option<QuestionOrder>,
    option_order: Option<OptionOrder>,
    threshold_policy: Option<ThresholdPolicy>,
}

impl From<RegistryRule> for RegionRule {
    fn from(value: RegistryRule) -> Self {
        let layout = match value.method {
            RegionMethod::Omr => Some(OmrLayoutRule {
                page_dimensions: None,
                bubble_dimensions: OmrBubbleDimensions {
                    width: 1.0,
                    height: 1.0,
                },
                field_blocks: legacy_field_blocks(&value),
                output_columns: (1..=value.question_count.unwrap_or(0))
                    .map(|number| format!("q{number}"))
                    .collect(),
            }),
            RegionMethod::Ocr => None,
        };

        Self {
            method: value.method,
            ocr_profile: value.ocr_profile,
            layout,
        }
    }
}

fn legacy_field_blocks(value: &RegistryRule) -> Vec<OmrFieldBlock> {
    let question_count = value.question_count.unwrap_or(0);
    let _legacy_ordering = (
        value.question_order,
        value.option_order,
        value.threshold_policy,
    );
    if question_count == 0 {
        return Vec::new();
    }

    vec![OmrFieldBlock {
        field_type: if value.multi_select.unwrap_or(false) {
            OmrFieldType::MultipleChoice
        } else {
            OmrFieldType::SingleChoice
        },
        field_labels: (1..=question_count)
            .map(|number| format!("q{number}"))
            .collect(),
        bubble_values: value.options.clone().unwrap_or_default(),
        origin: OmrPoint {
            coordinate: None,
            x: 0.0,
            y: 0.0,
        },
        bubbles_gap: OmrGap { x: 0.0, y: 0.0 },
        labels_gap: OmrGap { x: 0.0, y: 0.0 },
        direction: match value.orientation.unwrap_or(OmrOrientation::Vertical) {
            OmrOrientation::Horizontal => OmrDirection::Horizontal,
            OmrOrientation::Vertical => OmrDirection::Vertical,
        },
        method: None,
    }]
}
