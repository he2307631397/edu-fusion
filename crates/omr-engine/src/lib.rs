//! OMR recognition engine boundary for answer-sheet recognition.

pub mod classify;
pub mod config;
pub mod image_buffer;
pub mod image_io;
pub mod normalize;
#[cfg(feature = "pdf")]
pub mod pdf_render;
pub mod sampling;
#[cfg(feature = "opencv")]
pub mod template_detect;
pub mod threshold;

use crate::classify::{classify_bubble, BubbleMeasurement, BubbleResult};
use crate::config::ThresholdConfig;
pub use crate::image_buffer::GrayImageBuffer;
use crate::sampling::mean_gray;
use crate::threshold::{global_threshold, local_threshold};
use fusion_core::{FusionResult, ImageArtifact};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Phase 1 OMR engine facade.
#[derive(Debug, Default, Clone, Copy)]
pub struct OmrEngine;

impl OmrEngine {
    /// Creates a new OMR engine facade.
    pub fn new() -> Self {
        Self
    }

    /// Returns the capability owned by this crate.
    pub fn capability(&self) -> &'static str {
        "answer-sheet-omr"
    }

    /// Recognizes bubble measurements from an image that already matches template coordinates.
    pub fn recognize_normalized(&self, input: OmrInput) -> FusionResult<OmrOutput> {
        let mut means_by_field: BTreeMap<String, Vec<(usize, f32)>> = BTreeMap::new();
        let mut raw_means = Vec::new();

        for (index, bubble) in input.bubbles.iter().enumerate() {
            let mean = mean_gray(&input.image, bubble.region)?;
            raw_means.push(mean);
            means_by_field
                .entry(bubble.field_label.clone())
                .or_default()
                .push((index, mean));
        }

        let global = global_threshold(&raw_means, input.options.thresholds)?;
        let mut thresholds = vec![global.threshold; input.bubbles.len()];

        for values in means_by_field.values() {
            let local_values: Vec<f32> = values.iter().map(|(_, mean)| *mean).collect();
            let local = local_threshold(&local_values, global.threshold, input.options.thresholds)?;
            for (index, _) in values {
                thresholds[*index] = local.threshold;
            }
        }

        let mut bubble_results = Vec::with_capacity(input.bubbles.len());
        for (index, bubble) in input.bubbles.iter().enumerate() {
            bubble_results.push(classify_bubble(BubbleMeasurement {
                field_label: bubble.field_label.clone(),
                value: bubble.value.clone(),
                region: bubble.region,
                mean_gray: raw_means[index],
                threshold: thresholds[index],
            })?);
        }

        let low_confidence_count = bubble_results
            .iter()
            .filter(|result| result.confidence.value() < input.options.review_confidence_threshold)
            .count();

        Ok(OmrOutput {
            status: if low_confidence_count == 0 {
                OmrStatus::Recognized
            } else {
                OmrStatus::RecognizedWithWarnings
            },
            normalized_image: input.normalized_image_ref,
            marked_image: None,
            bubble_results,
            quality: RecognitionQuality {
                global_threshold: global.threshold,
                low_confidence_bubbles: low_confidence_count,
            },
            warnings: if low_confidence_count == 0 {
                Vec::new()
            } else {
                vec![OmrWarning::LowConfidenceBubbles {
                    count: low_confidence_count,
                }]
            },
        })
    }
}

/// Input metadata for a future answer-sheet recognition request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmrRequest {
    pub template_id: String,
    pub image_ref: String,
}

/// Minimal OMR result envelope kept for compatibility with the initial scaffold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmrResult {
    pub template_id: String,
    pub status: OmrStatus,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OmrInput {
    pub image: GrayImageBuffer,
    pub bubbles: Vec<answer_sheet_engine_types::BubbleSpec>,
    pub options: OmrOptions,
    pub normalized_image_ref: Option<ImageArtifact>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OmrOptions {
    pub thresholds: ThresholdConfig,
    pub review_confidence_threshold: f32,
}

impl Default for OmrOptions {
    fn default() -> Self {
        Self {
            thresholds: ThresholdConfig::default(),
            review_confidence_threshold: 0.85,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OmrOutput {
    pub status: OmrStatus,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
    pub bubble_results: Vec<BubbleResult>,
    pub quality: RecognitionQuality,
    pub warnings: Vec<OmrWarning>,
}

/// High-level recognition status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrStatus {
    Recognized,
    RecognizedWithWarnings,
    MarkerNotFound,
    TemplateMismatch,
    ImageQualityLow,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognitionQuality {
    pub global_threshold: f32,
    pub low_confidence_bubbles: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrWarning {
    LowConfidenceBubbles { count: usize },
}

pub mod answer_sheet_engine_types {
    pub use fusion_core::Region;

    #[derive(Debug, Clone, PartialEq)]
    pub struct BubbleSpec {
        pub field_label: String,
        pub value: String,
        pub region: Region,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omr_engine_reports_phase_one_scope() {
        let engine = OmrEngine::new();
        assert_eq!(engine.capability(), "answer-sheet-omr");
    }
}

#[cfg(test)]
mod pipeline_tests {
    use super::*;
    use fusion_core::Region;

    #[test]
    fn recognizes_marked_bubble_from_synthetic_normalized_image() {
        let mut image = GrayImageBuffer::filled(40, 20, 220).expect("image");
        for y in 5..15 {
            for x in 5..15 {
                image.set(x, y, 60).expect("set marked bubble");
            }
        }

        let input = OmrInput {
            image,
            bubbles: vec![
                answer_sheet_engine_types::BubbleSpec {
                    field_label: "q1".to_string(),
                    value: "A".to_string(),
                    region: Region::new(5.0, 5.0, 10.0, 10.0).expect("region"),
                },
                answer_sheet_engine_types::BubbleSpec {
                    field_label: "q1".to_string(),
                    value: "B".to_string(),
                    region: Region::new(20.0, 5.0, 10.0, 10.0).expect("region"),
                },
            ],
            options: OmrOptions {
                review_confidence_threshold: 0.5,
                ..OmrOptions::default()
            },
            normalized_image_ref: None,
        };

        let output = OmrEngine::new()
            .recognize_normalized(input)
            .expect("recognized");
        assert_eq!(output.status, OmrStatus::Recognized);
        assert!(output.bubble_results[0].marked);
        assert!(!output.bubble_results[1].marked);
    }
}
