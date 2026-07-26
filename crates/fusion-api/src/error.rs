use fusion_core::{FusionError, FusionErrorKind};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiErrorCode {
    InvalidRequest,
    UnsupportedApiVersion,
    TemplateNotFound,
    TemplateInvalid,
    ImageNotFound,
    ImageInvalid,
    RecognitionFailed,
    InternalError,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiErrorDetail {
    pub path: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiError {
    pub code: ApiErrorCode,
    pub message: String,
    pub details: Vec<ApiErrorDetail>,
}

impl ApiError {
    pub fn new(code: ApiErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            details: Vec::new(),
        }
    }

    pub fn with_detail(mut self, path: impl Into<String>, message: impl Into<String>) -> Self {
        self.details.push(ApiErrorDetail {
            path: path.into(),
            message: message.into(),
        });
        self
    }
}

pub fn map_runtime_error(error: FusionError, template_ref: &str, image_ref: &str) -> ApiError {
    let message = error.message().to_string();
    let code = match error.kind() {
        FusionErrorKind::InvalidInput if message.contains(template_ref) => {
            ApiErrorCode::TemplateNotFound
        }
        FusionErrorKind::InvalidInput if message.contains(image_ref) => ApiErrorCode::ImageNotFound,
        FusionErrorKind::TemplateInvalid | FusionErrorKind::TemplateMismatch => {
            ApiErrorCode::TemplateInvalid
        }
        FusionErrorKind::ImageDecode | FusionErrorKind::MarkerNotFound => {
            ApiErrorCode::ImageInvalid
        }
        FusionErrorKind::RecognitionFailed | FusionErrorKind::LowConfidence => {
            ApiErrorCode::RecognitionFailed
        }
        FusionErrorKind::InvalidInput => ApiErrorCode::InvalidRequest,
        FusionErrorKind::Unsupported | FusionErrorKind::BackendFailure => {
            ApiErrorCode::InternalError
        }
    };

    ApiError::new(code, message)
}
