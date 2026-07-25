use fusion_core::{ImageArtifact, ImageSize, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizeAnswerSheetApiRequest {
    pub template_id: String,
    pub image_ref: String,
    pub options: RecognizeAnswerSheetApiOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizeAnswerSheetApiOptions {
    pub save_marked_image: bool,
    pub save_normalized_image: bool,
    pub include_debug: bool,
    pub review_confidence_threshold: f32,
}

impl Default for RecognizeAnswerSheetApiOptions {
    fn default() -> Self {
        Self {
            save_marked_image: true,
            save_normalized_image: true,
            include_debug: false,
            review_confidence_threshold: 0.85,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizeAnswerSheetApiResponse {
    pub status: String,
    pub template_id: String,
    pub image: RecognizedImageRefs,
    pub answers: Vec<ApiFieldAnswer>,
    pub quality: ApiRecognitionQuality,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizedImageRefs {
    pub source: String,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiFieldAnswer {
    pub field_label: String,
    pub selected: Vec<String>,
    pub status: String,
    pub confidence: f32,
    pub evidence: Vec<ApiBubbleEvidence>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiBubbleEvidence {
    pub value: Option<String>,
    pub region: Region,
    pub mean_gray: Option<f32>,
    pub threshold: Option<f32>,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiRecognitionQuality {
    pub page_size: Option<ImageSize>,
    pub global_threshold: Option<f32>,
    pub low_confidence_bubbles: usize,
    pub multi_marked_fields: Vec<String>,
    pub blank_fields: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_foundational_request_contract() {
        let request = RecognizeAnswerSheetApiRequest {
            template_id: "standard-choice-sheet-v1".to_string(),
            image_ref: "file://sheet.png".to_string(),
            options: RecognizeAnswerSheetApiOptions::default(),
        };
        let json = serde_json::to_string(&request).expect("serialize request");
        assert!(json.contains("standard-choice-sheet-v1"));
        assert!(json.contains("review_confidence_threshold"));
    }
}
