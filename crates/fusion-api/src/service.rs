use crate::answer_sheet::{
    map_answer_sheet_runtime_result, RecognizeAnswerSheetApiEnvelope,
    RecognizeAnswerSheetApiRequest, RecognizeAnswerSheetOcrApiMode,
};
use crate::error::{map_runtime_error, ApiError, ApiErrorCode};
use exam_runtime::answer_sheet::{recognize_answer_sheet_files, RecognizeAnswerSheetFilesRequest};
use omr_engine::OmrOptions;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default)]
pub struct AnswerSheetApiService;

impl AnswerSheetApiService {
    pub fn local_files() -> Self {
        Self
    }

    pub fn recognize_answer_sheet(
        &self,
        request: RecognizeAnswerSheetApiRequest,
    ) -> RecognizeAnswerSheetApiEnvelope {
        if let Some(error) = validate_request(&request) {
            return RecognizeAnswerSheetApiEnvelope::failure(
                request.api_version,
                request.request_id,
                error,
            );
        }

        if let Some(error) = validate_local_file_refs(&request) {
            return RecognizeAnswerSheetApiEnvelope::failure(
                request.api_version,
                request.request_id,
                error,
            );
        }

        let runtime_request = RecognizeAnswerSheetFilesRequest {
            template_path: PathBuf::from(&request.template_ref),
            image_path: PathBuf::from(&request.image_ref),
            options: OmrOptions {
                review_confidence_threshold: request.options.review_confidence_threshold as f32,
                ..Default::default()
            },
        };

        match recognize_answer_sheet_files(runtime_request) {
            Ok(result) => {
                map_answer_sheet_runtime_result(request.api_version, request.request_id, result)
            }
            Err(error) => RecognizeAnswerSheetApiEnvelope::failure(
                request.api_version,
                request.request_id,
                map_runtime_error(error),
            ),
        }
    }
}

fn validate_request(request: &RecognizeAnswerSheetApiRequest) -> Option<ApiError> {
    if request.request_id.trim().is_empty() {
        return Some(
            ApiError::new(ApiErrorCode::InvalidRequest, "request_id must not be empty")
                .with_detail("$.request_id", "must not be empty"),
        );
    }
    if request.template_ref.trim().is_empty() {
        return Some(
            ApiError::new(
                ApiErrorCode::InvalidRequest,
                "template_ref must not be empty",
            )
            .with_detail("$.template_ref", "must not be empty"),
        );
    }
    if request.image_ref.trim().is_empty() {
        return Some(
            ApiError::new(ApiErrorCode::InvalidRequest, "image_ref must not be empty")
                .with_detail("$.image_ref", "must not be empty"),
        );
    }
    if !(0.0..=1.0).contains(&request.options.review_confidence_threshold) {
        return Some(
            ApiError::new(
                ApiErrorCode::InvalidRequest,
                "review_confidence_threshold must be between 0.0 and 1.0",
            )
            .with_detail(
                "$.options.review_confidence_threshold",
                "must be between 0.0 and 1.0",
            ),
        );
    }
    if request.options.ocr.mode != RecognizeAnswerSheetOcrApiMode::Disabled {
        return Some(
            ApiError::new(
                ApiErrorCode::InvalidRequest,
                "only disabled OCR mode is supported in Phase 1.9",
            )
            .with_detail("$.options.ocr.mode", "expected disabled"),
        );
    }
    None
}

fn validate_local_file_refs(request: &RecognizeAnswerSheetApiRequest) -> Option<ApiError> {
    if !Path::new(&request.template_ref)
        .try_exists()
        .unwrap_or(false)
    {
        return Some(
            ApiError::new(ApiErrorCode::TemplateNotFound, "template_ref was not found")
                .with_detail("$.template_ref", "file does not exist"),
        );
    }
    if !Path::new(&request.image_ref).try_exists().unwrap_or(false) {
        return Some(
            ApiError::new(ApiErrorCode::ImageNotFound, "image_ref was not found")
                .with_detail("$.image_ref", "file does not exist"),
        );
    }
    None
}
