use crate::region_api::{
    OmrLayoutRule, OmrOrientation, OptionOrder, QuestionOrder, RegionMethod, RegionRule,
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
                question_count: value.question_count.unwrap_or(0) as u32,
                options: value.options.unwrap_or_default(),
                orientation: value.orientation.unwrap_or(OmrOrientation::Vertical),
                multi_select: value.multi_select.unwrap_or(false),
                question_order: value.question_order.unwrap_or(QuestionOrder::TopToBottom),
                option_order: value.option_order.unwrap_or(OptionOrder::LeftToRight),
                threshold_policy: value.threshold_policy.unwrap_or(ThresholdPolicy::Auto),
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
