use answer_sheet_engine::aggregate::{aggregate_answers, AggregationBubble, FieldAnswer};
use answer_sheet_engine::layout::expand_template_bubbles;
use answer_sheet_engine::template::AnswerSheetTemplate;
use fusion_core::{FusionResult, ImageArtifact};
use omr_engine::answer_sheet_engine_types;
use omr_engine::image_buffer::GrayImageBuffer;
use omr_engine::{OmrEngine, OmrInput, OmrOptions, OmrStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetRequest {
    pub template: AnswerSheetTemplate,
    pub normalized_image: GrayImageBuffer,
    pub source_image: Option<ImageArtifact>,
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
