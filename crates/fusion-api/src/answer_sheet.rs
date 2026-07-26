#[cfg(feature = "service")]
use fusion_core::{Confidence, EvidenceMetric};
use fusion_core::{ImageArtifact, ImageArtifactType, ImageSize, Region};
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
pub struct RecognizedImageRefs {
    pub source: String,
    pub normalized_image: Option<ApiImageArtifact>,
    pub marked_image: Option<ApiImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiImageArtifact {
    pub artifact_ref: String,
    pub artifact_type: ApiImageArtifactType,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ApiImageArtifactType {
    Source,
    Normalized,
    MarkedReview,
    Debug,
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
    pub region: ApiRegion,
    pub mean_gray: Option<f32>,
    pub threshold: Option<f32>,
    pub confidence: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ApiRegion {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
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

/// Maps the in-process answer-sheet runtime result into the versioned public API envelope.
///
/// This adapter belongs to the API integration shell. It intentionally depends on the
/// runtime crate here so transport layers can share one stable JSON projection without
/// adding runtime dependencies to `fusion-sdk`.
#[cfg(feature = "service")]
pub fn map_answer_sheet_runtime_result(
    api_version: ApiVersion,
    request_id: impl Into<String>,
    result: exam_runtime::answer_sheet::AnswerSheetRecognitionResult,
) -> RecognizeAnswerSheetApiEnvelope {
    let (status, recognition_status) = map_runtime_status(result.status);

    let api_result = RecognizeAnswerSheetApiResult {
        recognition_status: recognition_status.to_string(),
        template_id: result.template_id,
        image: RecognizedImageRefs {
            source: result
                .source_image
                .as_ref()
                .map(|artifact| artifact.artifact_ref.clone())
                .unwrap_or_default(),
            normalized_image: result.normalized_image.map(ApiImageArtifact::from),
            marked_image: result.marked_image.map(ApiImageArtifact::from),
        },
        answers: result
            .answers
            .into_iter()
            .map(|answer| ApiFieldAnswer {
                field_label: answer.field_label,
                selected: answer.selected,
                status: map_field_answer_status(answer.status).to_string(),
                confidence: confidence_value(answer.confidence),
                evidence: answer
                    .evidence
                    .into_iter()
                    .map(|evidence| ApiBubbleEvidence {
                        value: None,
                        region: ApiRegion::from(evidence.region),
                        mean_gray: metric_value(&evidence.metrics, "mean_gray"),
                        threshold: metric_value(&evidence.metrics, "threshold"),
                        confidence: confidence_value(evidence.confidence),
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

#[cfg(feature = "service")]
fn map_runtime_status(
    status: exam_runtime::answer_sheet::AnswerSheetRecognitionStatus,
) -> (TaskStatus, &'static str) {
    match status {
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::Recognized => {
            (TaskStatus::Succeeded, "recognized")
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::RecognizedWithWarnings => {
            (TaskStatus::Succeeded, "recognized_with_warnings")
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::NeedsReview => {
            (TaskStatus::NeedsReview, "needs_review")
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::TemplateMismatch => {
            (TaskStatus::Failed, "template_mismatch")
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::MarkerNotFound => {
            (TaskStatus::Failed, "marker_not_found")
        }
        exam_runtime::answer_sheet::AnswerSheetRecognitionStatus::Failed => {
            (TaskStatus::Failed, "failed")
        }
    }
}

#[cfg(feature = "service")]
fn map_field_answer_status(
    status: answer_sheet_engine::aggregate::FieldAnswerStatus,
) -> &'static str {
    match status {
        answer_sheet_engine::aggregate::FieldAnswerStatus::Recognized => "recognized",
        answer_sheet_engine::aggregate::FieldAnswerStatus::Blank => "blank",
        answer_sheet_engine::aggregate::FieldAnswerStatus::MultipleMarked => "multiple_marked",
        answer_sheet_engine::aggregate::FieldAnswerStatus::Ambiguous => "ambiguous",
        answer_sheet_engine::aggregate::FieldAnswerStatus::NeedsReview => "needs_review",
    }
}

#[cfg(feature = "service")]
fn metric_value(metrics: &[EvidenceMetric], name: &str) -> Option<f32> {
    metrics
        .iter()
        .find(|metric| metric.name == name)
        .map(|metric| metric.value)
}

#[cfg(feature = "service")]
fn confidence_value(confidence: Confidence) -> f32 {
    confidence.value()
}

impl From<ImageArtifact> for ApiImageArtifact {
    fn from(artifact: ImageArtifact) -> Self {
        Self {
            artifact_ref: artifact.artifact_ref,
            artifact_type: ApiImageArtifactType::from(artifact.artifact_type),
        }
    }
}

impl From<ImageArtifactType> for ApiImageArtifactType {
    fn from(artifact_type: ImageArtifactType) -> Self {
        match artifact_type {
            ImageArtifactType::Source => Self::Source,
            ImageArtifactType::Normalized => Self::Normalized,
            ImageArtifactType::MarkedReview => Self::MarkedReview,
            ImageArtifactType::Debug => Self::Debug,
        }
    }
}

impl From<Region> for ApiRegion {
    fn from(region: Region) -> Self {
        Self {
            x: region.x,
            y: region.y,
            width: region.width,
            height: region.height,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(feature = "service")]
    use answer_sheet_engine::aggregate::FieldAnswerStatus;
    #[cfg(feature = "service")]
    use exam_runtime::answer_sheet::AnswerSheetRecognitionStatus;
    #[cfg(feature = "service")]
    use fusion_core::{Confidence, EvidenceMetric};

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

    #[cfg(feature = "service")]
    #[test]
    fn runtime_status_mapping_is_explicit_and_stable() {
        assert_eq!(
            map_runtime_status(AnswerSheetRecognitionStatus::Recognized),
            (TaskStatus::Succeeded, "recognized")
        );
        assert_eq!(
            map_runtime_status(AnswerSheetRecognitionStatus::RecognizedWithWarnings),
            (TaskStatus::Succeeded, "recognized_with_warnings")
        );
        assert_eq!(
            map_runtime_status(AnswerSheetRecognitionStatus::NeedsReview),
            (TaskStatus::NeedsReview, "needs_review")
        );
        assert_eq!(
            map_runtime_status(AnswerSheetRecognitionStatus::TemplateMismatch),
            (TaskStatus::Failed, "template_mismatch")
        );
        assert_eq!(
            map_runtime_status(AnswerSheetRecognitionStatus::MarkerNotFound),
            (TaskStatus::Failed, "marker_not_found")
        );
        assert_eq!(
            map_runtime_status(AnswerSheetRecognitionStatus::Failed),
            (TaskStatus::Failed, "failed")
        );
    }

    #[cfg(feature = "service")]
    #[test]
    fn field_answer_status_mapping_is_explicit_and_stable() {
        assert_eq!(
            map_field_answer_status(FieldAnswerStatus::Recognized),
            "recognized"
        );
        assert_eq!(map_field_answer_status(FieldAnswerStatus::Blank), "blank");
        assert_eq!(
            map_field_answer_status(FieldAnswerStatus::MultipleMarked),
            "multiple_marked"
        );
        assert_eq!(
            map_field_answer_status(FieldAnswerStatus::Ambiguous),
            "ambiguous"
        );
        assert_eq!(
            map_field_answer_status(FieldAnswerStatus::NeedsReview),
            "needs_review"
        );
    }

    #[cfg(feature = "service")]
    #[test]
    fn evidence_metric_mapping_uses_named_metrics_only() {
        let metrics = vec![
            EvidenceMetric {
                name: "distance_from_threshold".to_string(),
                value: 8.0,
            },
            EvidenceMetric {
                name: "mean_gray".to_string(),
                value: 42.0,
            },
            EvidenceMetric {
                name: "threshold".to_string(),
                value: 100.0,
            },
        ];

        assert_eq!(metric_value(&metrics, "mean_gray"), Some(42.0));
        assert_eq!(metric_value(&metrics, "threshold"), Some(100.0));
        assert_eq!(metric_value(&metrics, "missing"), None);
    }

    #[cfg(feature = "service")]
    #[test]
    fn confidence_mapping_uses_core_confidence_value() {
        assert_eq!(confidence_value(Confidence::new(0.42).unwrap()), 0.42);
    }
}
