use fusion_core::{Confidence, ImageSize, Region};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrImage {
    pub image_id: String,
    pub size: ImageSize,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrRequest {
    pub image: OcrImage,
    pub regions: Vec<OcrRegion>,
    pub options: OcrOptions,
    pub source_image: Option<OcrImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrOptions {
    pub low_confidence_threshold: f32,
    pub expected_language: Option<String>,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            low_confidence_threshold: 0.85,
            expected_language: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrRegion {
    pub region_id: String,
    pub label: String,
    pub kind: OcrRegionKind,
    pub rect: Region,
    pub expected_language: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrRegionKind {
    StudentName,
    SchoolName,
    ClassName,
    SubjectiveAnswer,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrTextResult {
    pub region_id: String,
    pub text: String,
    pub confidence: Confidence,
    pub backend: String,
    pub evidence: OcrEvidence,
    pub warnings: Vec<OcrWarning>,
    pub status: OcrTextStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrTextStatus {
    Recognized,
    Blank,
    LowConfidence,
    BackendUnavailable,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrImageArtifact {
    pub artifact_ref: String,
    pub artifact_type: OcrImageArtifactType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrImageArtifactType {
    Source,
    Normalized,
    MarkedReview,
    Debug,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OcrEvidence {
    pub region: Region,
    pub source_image: Option<OcrImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum OcrWarning {
    NoBackendConfigured {
        region_id: String,
    },
    NoFixtureText {
        region_id: String,
    },
    LowConfidence {
        region_id: String,
        confidence: Confidence,
        threshold: f32,
    },
    BackendMessage {
        region_id: String,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrError {
    EmptyImageId,
    EmptyImageData,
    PixelCountMismatch { expected: usize, actual: usize },
    EmptyRegionId,
    DuplicateRegionId { region_id: String },
    RegionOutOfBounds { region_id: String },
    InvalidLowConfidenceThreshold,
    BackendUnavailable { backend: String },
    BackendFailed { backend: String, message: String },
}
