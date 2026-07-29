use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRecognitionRequest {
    pub request_id: String,
    pub template_id: String,
    #[serde(alias = "templateSpec")]
    pub template_spec: serde_json::Value,
    pub sheets: Vec<TemplateRecognitionSheet>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRecognitionSheet {
    pub sheet_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_id: Option<String>,
    pub oss_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum RegionRecognitionHttpRequest {
    TemplateFirst(TemplateRecognitionRequest),
    Legacy(crate::region_api::RegionBatchRequest),
}
