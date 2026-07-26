use fusion_core::{ImageArtifact, ImageSize, Region};
use serde::{Deserialize, Serialize};

use crate::error::ApiError;
use crate::version::ApiVersion;
use crate::TaskStatus;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiRequest {
    pub api_version: ApiVersion,
    pub request_id: String,
    pub template_ref: String,
    pub image_ref: String,
    pub options: RecognizeAnswerSheetApiOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiOptions {
    pub save_marked_image: bool,
    pub save_normalized_image: bool,
    pub include_debug: bool,
    pub review_confidence_threshold: f64,
    pub ocr: RecognizeAnswerSheetOcrApiOptions,
}

impl Default for RecognizeAnswerSheetApiOptions {
    fn default() -> Self {
        Self {
            save_marked_image: true,
            save_normalized_image: true,
            include_debug: false,
            review_confidence_threshold: 0.85,
            ocr: RecognizeAnswerSheetOcrApiOptions::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetOcrApiOptions {
    pub mode: RecognizeAnswerSheetOcrApiMode,
    pub required: bool,
    pub regions: Vec<String>,
}

impl Default for RecognizeAnswerSheetOcrApiOptions {
    fn default() -> Self {
        Self {
            mode: RecognizeAnswerSheetOcrApiMode::Disabled,
            required: false,
            regions: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecognizeAnswerSheetOcrApiMode {
    Disabled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiResponse {
    pub status: String,
    pub template_id: String,
    pub image: RecognizedImageRefs,
    pub answers: Vec<ApiFieldAnswer>,
    pub quality: ApiRecognitionQuality,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizedImageRefs {
    pub source: String,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiFieldAnswer {
    pub field_label: String,
    pub selected: Vec<String>,
    pub status: String,
    pub confidence: f32,
    pub evidence: Vec<ApiBubbleEvidence>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiBubbleEvidence {
    pub value: Option<String>,
    pub region: Region,
    pub mean_gray: Option<f32>,
    pub threshold: Option<f32>,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiRecognitionQuality {
    pub page_size: Option<ImageSize>,
    pub global_threshold: Option<f32>,
    pub low_confidence_bubbles: usize,
    pub multi_marked_fields: Vec<String>,
    pub blank_fields: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiEnvelope {
    pub api_version: ApiVersion,
    pub request_id: String,
    pub status: TaskStatus,
    pub result: Option<RecognizeAnswerSheetApiResult>,
    pub error: Option<ApiError>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetApiResult {
    pub recognition_status: String,
    pub template_id: String,
    pub image: RecognizedImageRefs,
    pub answers: Vec<ApiFieldAnswer>,
    pub ocr_text: Vec<serde_json::Value>,
    pub quality: ApiRecognitionQuality,
    pub warnings: Vec<String>,
}

impl RecognizeAnswerSheetApiEnvelope {
    pub fn success(
        api_version: ApiVersion,
        request_id: impl Into<String>,
        status: TaskStatus,
        result: RecognizeAnswerSheetApiResult,
    ) -> Self {
        Self {
            api_version,
            request_id: request_id.into(),
            status,
            result: Some(result),
            error: None,
        }
    }

    pub fn failure(
        api_version: ApiVersion,
        request_id: impl Into<String>,
        error: ApiError,
    ) -> Self {
        Self {
            api_version,
            request_id: request_id.into(),
            status: TaskStatus::Failed,
            result: None,
            error: Some(error),
        }
    }
}

pub fn map_answer_sheet_runtime_result(
    api_version: ApiVersion,
    request_id: impl Into<String>,
    result: exam_runtime::answer_sheet::AnswerSheetRecognitionResult,
) -> RecognizeAnswerSheetApiEnvelope {
    let status = match result.status {
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::Recognized
        | exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::RecognizedWithWarnings => {
            TaskStatus::Succeeded
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::NeedsReview => {
            TaskStatus::NeedsReview
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::Failed
        | exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::TemplateMismatch
        | exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::MarkerNotFound => {
            TaskStatus::Failed
        }
    };

    let recognition_status = serde_json::to_value(&result.status)
        .ok()
        .and_then(|value| value.as_str().map(str::to_string))
        .unwrap_or_else(|| "failed".to_string());

    let api_result = RecognizeAnswerSheetApiResult {
        recognition_status,
        template_id: result.template_id,
        image: RecognizedImageRefs {
            source: result
                .source_image
                .as_ref()
                .map(|artifact| artifact.artifact_ref.clone())
                .unwrap_or_default(),
            normalized_image: result.normalized_image,
            marked_image: result.marked_image,
        },
        answers: result
            .answers
            .into_iter()
            .map(|answer| ApiFieldAnswer {
                field_label: answer.field_label,
                selected: answer.selected,
                status: serde_json::to_value(&answer.status)
                    .ok()
                    .and_then(|value| value.as_str().map(str::to_string))
                    .unwrap_or_else(|| "needs_review".to_string()),
                confidence: answer.confidence.value(),
                evidence: answer
                    .evidence
                    .into_iter()
                    .map(|evidence| ApiBubbleEvidence {
                        value: None,
                        region: evidence.region,
                        mean_gray: evidence
                            .metrics
                            .iter()
                            .find(|metric| metric.name == "mean_gray")
                            .map(|metric| metric.value),
                        threshold: evidence
                            .metrics
                            .iter()
                            .find(|metric| metric.name == "threshold")
                            .map(|metric| metric.value),
                        confidence: evidence.confidence.value(),
                    })
                    .collect(),
            })
            .collect(),
        ocr_text: Vec::new(),
        quality: ApiRecognitionQuality {
            page_size: None,
            global_threshold: None,
            low_confidence_bubbles: 0,
            multi_marked_fields: Vec::new(),
            blank_fields: Vec::new(),
        },
        warnings: result.warnings,
    };

    RecognizeAnswerSheetApiEnvelope::success(api_version, request_id, status, api_result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_foundational_request_contract() {
        let request = RecognizeAnswerSheetApiRequest {
            api_version: ApiVersion::V1,
            request_id: "req-001".to_string(),
            template_ref: "standard-choice-sheet-v1".to_string(),
            image_ref: "file://sheet.png".to_string(),
            options: RecognizeAnswerSheetApiOptions::default(),
        };
        let json = serde_json::to_string(&request).expect("serialize request");
        assert!(json.contains("standard-choice-sheet-v1"));
        assert!(json.contains("review_confidence_threshold"));
    }
}
