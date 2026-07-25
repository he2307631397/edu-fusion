use answer_sheet_engine::aggregate::{aggregate_answers, AggregationBubble, FieldAnswer};
use answer_sheet_engine::layout::expand_template_bubbles;
use answer_sheet_engine::template::AnswerSheetTemplate;
use answer_sheet_engine::template_io::load_template_json_file;
use fusion_core::{FusionResult, ImageArtifact};
use omr_engine::answer_sheet_engine_types;
use omr_engine::image_buffer::GrayImageBuffer;
use omr_engine::image_io::decode_gray_image_file;
use omr_engine::normalize::resize_nearest_gray;
use omr_engine::{OmrEngine, OmrInput, OmrOptions, OmrStatus};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetRequest {
    pub template: AnswerSheetTemplate,
    pub normalized_image: GrayImageBuffer,
    pub source_image: Option<ImageArtifact>,
    pub options: OmrOptions,
}

#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetFilesRequest {
    pub template_path: PathBuf,
    pub image_path: PathBuf,
    pub options: OmrOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetRecognitionResult {
    pub status: AnswerSheetRecognitionStatus,
    pub template_id: String,
    pub answers: Vec<FieldAnswer>,
    pub source_image: Option<ImageArtifact>,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerSheetRecognitionStatus {
    Recognized,
    RecognizedWithWarnings,
    NeedsReview,
    TemplateMismatch,
    MarkerNotFound,
    Failed,
}

pub fn recognize_answer_sheet_files(
    request: RecognizeAnswerSheetFilesRequest,
) -> FusionResult<AnswerSheetRecognitionResult> {
    let template = load_template_json_file(&request.template_path)?;
    let raw_image = decode_gray_image_file(&request.image_path)?;
    let normalized_image = resize_nearest_gray(&raw_image, template.page)?;

    recognize_answer_sheet(RecognizeAnswerSheetRequest {
        template,
        normalized_image,
        source_image: Some(ImageArtifact {
            artifact_ref: request.image_path.display().to_string(),
            artifact_type: fusion_core::ImageArtifactType::Source,
        }),
        options: request.options,
    })
}

pub fn recognize_answer_sheet(
    request: RecognizeAnswerSheetRequest,
) -> FusionResult<AnswerSheetRecognitionResult> {
    let expanded = expand_template_bubbles(&request.template)?;
    let omr_bubbles: Vec<answer_sheet_engine_types::BubbleSpec> = expanded
        .iter()
        .map(|bubble| answer_sheet_engine_types::BubbleSpec {
            field_label: bubble.field_label.clone(),
            value: bubble.value.clone(),
            region: bubble.region,
        })
        .collect();

    let output = OmrEngine::new().recognize_normalized(OmrInput {
        image: request.normalized_image,
        bubbles: omr_bubbles,
        options: request.options,
        normalized_image_ref: None,
    })?;

    let aggregation_bubbles = output
        .bubble_results
        .iter()
        .zip(expanded.iter())
        .map(|(result, spec)| AggregationBubble {
            field_label: result.field_label.clone(),
            field_type: spec.field_type.clone(),
            value: result.value.clone(),
            marked: result.marked,
            confidence: result.confidence,
            evidence: result.evidence.clone(),
        })
        .collect();
    let answers = aggregate_answers(
        aggregation_bubbles,
        request.options.review_confidence_threshold,
    );
    let needs_review = answers.iter().any(|answer| {
        !matches!(
            answer.status,
            answer_sheet_engine::aggregate::FieldAnswerStatus::Recognized
                | answer_sheet_engine::aggregate::FieldAnswerStatus::Blank
        )
    });

    Ok(AnswerSheetRecognitionResult {
        status: map_status(output.status, needs_review),
        template_id: request.template.template_id,
        answers,
        source_image: request.source_image,
        normalized_image: output.normalized_image,
        marked_image: output.marked_image,
        warnings: output
            .warnings
            .iter()
            .map(|warning| format!("{warning:?}"))
            .collect(),
    })
}

fn map_status(status: OmrStatus, needs_review: bool) -> AnswerSheetRecognitionStatus {
    match status {
        OmrStatus::Recognized => {
            if needs_review {
                AnswerSheetRecognitionStatus::NeedsReview
            } else {
                AnswerSheetRecognitionStatus::Recognized
            }
        }
        OmrStatus::RecognizedWithWarnings => {
            if needs_review {
                AnswerSheetRecognitionStatus::NeedsReview
            } else {
                AnswerSheetRecognitionStatus::RecognizedWithWarnings
            }
        }
        OmrStatus::MarkerNotFound => AnswerSheetRecognitionStatus::MarkerNotFound,
        OmrStatus::TemplateMismatch => AnswerSheetRecognitionStatus::TemplateMismatch,
        OmrStatus::ImageQualityLow | OmrStatus::Failed => AnswerSheetRecognitionStatus::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use answer_sheet_engine::template::{
        BubbleDirection, FieldBlock, FieldType, Gap, TemplateDefaults,
    };
    use fusion_core::{ImageSize, Point};

    fn sample_template() -> AnswerSheetTemplate {
        AnswerSheetTemplate {
            template_id: "standard-choice-sheet-v1".to_string(),
            version: "1.0.0".to_string(),
            page: ImageSize {
                width: 40,
                height: 20,
            },
            defaults: TemplateDefaults {
                bubble_width: 10.0,
                bubble_height: 10.0,
                empty_value: "".to_string(),
            },
            field_blocks: vec![FieldBlock {
                block_id: "choice_block_1".to_string(),
                field_type: FieldType::SingleChoice,
                field_labels: vec!["q1".to_string()],
                bubble_values: vec!["A".to_string(), "B".to_string()],
                origin: Point { x: 5.0, y: 5.0 },
                bubble_gap: Gap { x: 15.0, y: 0.0 },
                label_gap: Gap { x: 0.0, y: 20.0 },
                direction: BubbleDirection::Horizontal,
                bubble_size: None,
            }],
            output_columns: vec!["q1".to_string()],
        }
    }

    fn write_temp_template_file() -> std::path::PathBuf {
        let template_json = r#"{
          "template_id": "simple-choice-v1",
          "version": "1.0.0",
          "page": { "width": 40, "height": 20 },
          "defaults": {
            "bubble_width": 10.0,
            "bubble_height": 10.0,
            "empty_value": ""
          },
          "field_blocks": [{
            "block_id": "choice_block_1",
            "field_type": "single_choice",
            "field_labels": ["q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 15.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#;
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-runtime-template-{}.json",
            std::process::id()
        ));
        std::fs::write(&path, template_json).expect("write template file");
        path
    }

    fn write_temp_png_file() -> std::path::PathBuf {
        let image = image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_fn(40, 20, |x, y| {
            if (5..15).contains(&x) && (5..15).contains(&y) {
                image::Luma([60])
            } else {
                image::Luma([220])
            }
        });
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-runtime-sheet-{}.png",
            std::process::id()
        ));
        image.save(&path).expect("write png file");
        path
    }

    #[test]
    fn recognizes_answer_sheet_from_template_and_image_files() {
        let template_path = write_temp_template_file();
        let image_path = write_temp_png_file();

        let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
            template_path: template_path.clone(),
            image_path: image_path.clone(),
            options: OmrOptions {
                review_confidence_threshold: 0.5,
                ..Default::default()
            },
        })
        .expect("recognize files");

        std::fs::remove_file(template_path).expect("remove template file");
        std::fs::remove_file(image_path).expect("remove image file");

        assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
        assert_eq!(result.template_id, "simple-choice-v1");
        assert_eq!(result.answers[0].field_label, "q1");
        assert_eq!(result.answers[0].selected, vec!["A"]);
        assert!(result.source_image.is_some());
    }

    #[test]
    fn recognizes_answer_sheet_from_synthetic_normalized_image() {
        let mut image = GrayImageBuffer::filled(40, 20, 220).expect("image");
        for y in 5..15 {
            for x in 5..15 {
                image.set(x, y, 60).expect("set marked bubble");
            }
        }

        let result = recognize_answer_sheet(RecognizeAnswerSheetRequest {
            template: sample_template(),
            normalized_image: image,
            source_image: None,
            options: OmrOptions {
                review_confidence_threshold: 0.5,
                ..Default::default()
            },
        })
        .expect("recognized");

        assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
        assert_eq!(result.answers[0].field_label, "q1");
        assert_eq!(result.answers[0].selected, vec!["A"]);
    }

    #[test]
    fn preserves_recognized_with_warnings_when_answers_do_not_need_review() {
        assert_eq!(
            map_status(OmrStatus::RecognizedWithWarnings, false),
            AnswerSheetRecognitionStatus::RecognizedWithWarnings
        );
    }

    #[test]
    fn escalates_omr_warnings_to_needs_review_when_answers_need_review() {
        assert_eq!(
            map_status(OmrStatus::RecognizedWithWarnings, true),
            AnswerSheetRecognitionStatus::NeedsReview
        );
    }
}
