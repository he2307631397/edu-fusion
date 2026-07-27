use fusion_api::answer_sheet::{
    RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest,
    RecognizeAnswerSheetOcrApiOptions,
};
use fusion_api::version::ApiVersion;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrReadinessResponse {
    pub enabled: bool,
    pub backend: String,
    pub warmup: String,
    pub model_loaded: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReadinessResponse {
    pub status: String,
    pub service: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ocr: Option<OcrReadinessResponse>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetHttpRequest {
    pub request_id: String,
    pub template_ref: String,
    pub image_ref: String,
    pub options: RecognizeAnswerSheetHttpOptions,
}

impl RecognizeAnswerSheetHttpRequest {
    pub fn into_api_request(self) -> RecognizeAnswerSheetApiRequest {
        RecognizeAnswerSheetApiRequest {
            api_version: ApiVersion::V1,
            request_id: self.request_id,
            template_ref: self.template_ref,
            image_ref: self.image_ref,
            options: self.options.into_api_options(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetHttpOptions {
    pub save_marked_image: bool,
    pub save_normalized_image: bool,
    pub include_debug: bool,
    pub review_confidence_threshold: f64,
    pub ocr: RecognizeAnswerSheetOcrApiOptions,
}

impl RecognizeAnswerSheetHttpOptions {
    fn into_api_options(self) -> RecognizeAnswerSheetApiOptions {
        RecognizeAnswerSheetApiOptions {
            save_marked_image: self.save_marked_image,
            save_normalized_image: self.save_normalized_image,
            include_debug: self.include_debug,
            review_confidence_threshold: self.review_confidence_threshold,
            ocr: self.ocr,
        }
    }
}
