use fusion_core::{Confidence, Evidence, EvidenceMetric, EvidenceType, FusionResult, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleMeasurement {
    pub field_label: String,
    pub value: String,
    pub region: Region,
    pub mean_gray: f32,
    pub threshold: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleResult {
    pub field_label: String,
    pub value: String,
    pub region: Region,
    pub mean_gray: f32,
    pub threshold: f32,
    pub marked: bool,
    pub confidence: Confidence,
    pub evidence: Evidence,
}

pub fn classify_bubble(measurement: BubbleMeasurement) -> FusionResult<BubbleResult> {
    let marked = measurement.mean_gray < measurement.threshold;
    let distance = (measurement.mean_gray - measurement.threshold).abs();
    let confidence = Confidence::clamp(distance / 80.0);
    let evidence = Evidence {
        page: 1,
        region: measurement.region,
        confidence,
        evidence_type: EvidenceType::BubbleRoi,
        metrics: vec![
            EvidenceMetric {
                name: "mean_gray".to_string(),
                value: measurement.mean_gray,
            },
            EvidenceMetric {
                name: "threshold".to_string(),
                value: measurement.threshold,
            },
            EvidenceMetric {
                name: "distance_from_threshold".to_string(),
                value: distance,
            },
        ],
    };

    Ok(BubbleResult {
        field_label: measurement.field_label,
        value: measurement.value,
        region: measurement.region,
        mean_gray: measurement.mean_gray,
        threshold: measurement.threshold,
        marked,
        confidence,
        evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_bubble_when_mean_gray_is_below_threshold() {
        let result = classify_bubble(BubbleMeasurement {
            field_label: "q1".to_string(),
            value: "A".to_string(),
            region: Region::new(0.0, 0.0, 10.0, 10.0).expect("region"),
            mean_gray: 80.0,
            threshold: 140.0,
        })
        .expect("classified");
        assert!(result.marked);
        assert!(result.confidence.value() > 0.7);
    }

    #[test]
    fn leaves_bubble_unmarked_when_mean_gray_is_above_threshold() {
        let result = classify_bubble(BubbleMeasurement {
            field_label: "q1".to_string(),
            value: "B".to_string(),
            region: Region::new(0.0, 0.0, 10.0, 10.0).expect("region"),
            mean_gray: 210.0,
            threshold: 140.0,
        })
        .expect("classified");
        assert!(!result.marked);
    }
}
