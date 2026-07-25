use crate::template::FieldType;
use fusion_core::{Confidence, Evidence};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldAnswer {
    pub field_label: String,
    pub selected: Vec<String>,
    pub status: FieldAnswerStatus,
    pub confidence: Confidence,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldAnswerStatus {
    Recognized,
    Blank,
    MultipleMarked,
    Ambiguous,
    NeedsReview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregationBubble {
    pub field_label: String,
    pub field_type: FieldType,
    pub value: String,
    pub marked: bool,
    pub confidence: Confidence,
    pub evidence: Evidence,
}

pub fn aggregate_answers(
    bubbles: Vec<AggregationBubble>,
    review_threshold: f32,
) -> Vec<FieldAnswer> {
    let mut grouped: BTreeMap<String, Vec<AggregationBubble>> = BTreeMap::new();
    for bubble in bubbles {
        grouped
            .entry(bubble.field_label.clone())
            .or_default()
            .push(bubble);
    }

    grouped
        .into_iter()
        .map(|(field_label, bubbles)| aggregate_one(field_label, bubbles, review_threshold))
        .collect()
}

fn aggregate_one(
    field_label: String,
    bubbles: Vec<AggregationBubble>,
    review_threshold: f32,
) -> FieldAnswer {
    let selected: Vec<String> = bubbles
        .iter()
        .filter(|bubble| bubble.marked)
        .map(|bubble| bubble.value.clone())
        .collect();
    let min_confidence = bubbles
        .iter()
        .map(|bubble| bubble.confidence.value())
        .fold(1.0_f32, f32::min);
    let allows_multiple = bubbles
        .first()
        .map(|bubble| bubble.field_type.allows_multiple())
        .unwrap_or(false);

    let status = if min_confidence < review_threshold && !selected.is_empty() {
        FieldAnswerStatus::Ambiguous
    } else if min_confidence < review_threshold {
        FieldAnswerStatus::NeedsReview
    } else if selected.is_empty() {
        FieldAnswerStatus::Blank
    } else if selected.len() > 1 && !allows_multiple {
        FieldAnswerStatus::MultipleMarked
    } else {
        FieldAnswerStatus::Recognized
    };

    FieldAnswer {
        field_label,
        selected,
        status,
        confidence: Confidence::clamp(min_confidence),
        evidence: bubbles.into_iter().map(|bubble| bubble.evidence).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fusion_core::{EvidenceType, Region};

    fn bubble(value: &str, marked: bool, field_type: FieldType) -> AggregationBubble {
        bubble_with_confidence(value, marked, field_type, 0.95)
    }

    fn bubble_with_confidence(
        value: &str,
        marked: bool,
        field_type: FieldType,
        confidence_value: f32,
    ) -> AggregationBubble {
        let confidence = Confidence::new(confidence_value).expect("confidence");
        AggregationBubble {
            field_label: "q1".to_string(),
            field_type,
            value: value.to_string(),
            marked,
            confidence,
            evidence: Evidence {
                page: 1,
                region: Region::new(0.0, 0.0, 10.0, 10.0).expect("region"),
                confidence,
                evidence_type: EvidenceType::BubbleRoi,
                metrics: Vec::new(),
            },
        }
    }

    #[test]
    fn aggregates_single_choice_answer() {
        let answers = aggregate_answers(
            vec![
                bubble("A", true, FieldType::SingleChoice),
                bubble("B", false, FieldType::SingleChoice),
            ],
            0.8,
        );
        assert_eq!(answers[0].selected, vec!["A"]);
        assert_eq!(answers[0].status, FieldAnswerStatus::Recognized);
    }

    #[test]
    fn flags_multi_marked_single_choice() {
        let answers = aggregate_answers(
            vec![
                bubble("A", true, FieldType::SingleChoice),
                bubble("B", true, FieldType::SingleChoice),
            ],
            0.8,
        );
        assert_eq!(answers[0].status, FieldAnswerStatus::MultipleMarked);
    }

    #[test]
    fn flags_low_confidence_marked_answer_as_ambiguous() {
        let answers = aggregate_answers(
            vec![
                bubble_with_confidence("A", true, FieldType::SingleChoice, 0.45),
                bubble("B", false, FieldType::SingleChoice),
            ],
            0.8,
        );
        assert_eq!(answers[0].selected, vec!["A"]);
        assert_eq!(answers[0].status, FieldAnswerStatus::Ambiguous);
    }

    #[test]
    fn flags_low_confidence_blank_field_as_needs_review() {
        let answers = aggregate_answers(
            vec![
                bubble_with_confidence("A", false, FieldType::SingleChoice, 0.45),
                bubble("B", false, FieldType::SingleChoice),
            ],
            0.8,
        );
        assert_eq!(answers[0].selected, Vec::<String>::new());
        assert_eq!(answers[0].status, FieldAnswerStatus::NeedsReview);
    }
}
