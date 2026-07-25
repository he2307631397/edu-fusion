use crate::config::{PageType, ThresholdConfig};
use fusion_core::{FusionError, FusionResult};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThresholdDecision {
    pub threshold: f32,
    pub source: ThresholdSource,
    pub jump: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdSource {
    LargestJump,
    LocalMinMax,
    GlobalFallback,
    PageFallback,
}

pub fn global_threshold(
    values: &[f32],
    config: ThresholdConfig,
) -> FusionResult<ThresholdDecision> {
    if values.is_empty() {
        return Err(FusionError::recognition_failed(
            "global threshold requires at least one bubble value",
        ));
    }

    let sorted = finite_sorted(values)?;
    if sorted.len() < 2 {
        return Ok(page_fallback(config));
    }

    let (index, jump) = largest_jump(&sorted);
    if jump >= config.min_jump {
        Ok(ThresholdDecision {
            threshold: (sorted[index] + sorted[index + 1]) / 2.0,
            source: ThresholdSource::LargestJump,
            jump,
        })
    } else {
        Ok(page_fallback(config))
    }
}

pub fn local_threshold(
    values: &[f32],
    global: f32,
    config: ThresholdConfig,
) -> FusionResult<ThresholdDecision> {
    if values.is_empty() {
        return Err(FusionError::recognition_failed(
            "local threshold requires at least one bubble value",
        ));
    }

    let sorted = finite_sorted(values)?;
    if sorted.len() < 2 {
        return Ok(ThresholdDecision {
            threshold: global,
            source: ThresholdSource::GlobalFallback,
            jump: 0.0,
        });
    }

    let min = sorted[0];
    let max = sorted[sorted.len() - 1];
    if sorted.len() < 3 {
        let gap = max - min;
        if gap >= config.min_gap {
            return Ok(ThresholdDecision {
                threshold: (min + max) / 2.0,
                source: ThresholdSource::LocalMinMax,
                jump: gap,
            });
        }
        return Ok(ThresholdDecision {
            threshold: global,
            source: ThresholdSource::GlobalFallback,
            jump: gap,
        });
    }

    let (index, jump) = largest_jump(&sorted);
    if jump >= config.min_jump {
        Ok(ThresholdDecision {
            threshold: (sorted[index] + sorted[index + 1]) / 2.0,
            source: ThresholdSource::LargestJump,
            jump,
        })
    } else {
        Ok(ThresholdDecision {
            threshold: global,
            source: ThresholdSource::GlobalFallback,
            jump,
        })
    }
}

fn finite_sorted(values: &[f32]) -> FusionResult<Vec<f32>> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err(FusionError::recognition_failed(
            "threshold values must be finite",
        ));
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.partial_cmp(right).expect("finite values sort"));
    Ok(sorted)
}

fn largest_jump(sorted: &[f32]) -> (usize, f32) {
    sorted
        .windows(2)
        .enumerate()
        .map(|(index, pair)| (index, pair[1] - pair[0]))
        .max_by(|left, right| left.1.partial_cmp(&right.1).expect("finite jumps sort"))
        .expect("at least two values")
}

fn page_fallback(config: ThresholdConfig) -> ThresholdDecision {
    ThresholdDecision {
        threshold: match config.page_type {
            PageType::White => config.white_page_fallback_threshold,
            PageType::Black => config.black_page_fallback_threshold,
        },
        source: ThresholdSource::PageFallback,
        jump: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_threshold_uses_largest_jump() {
        let decision = global_threshold(&[210.0, 205.0, 80.0, 82.0], ThresholdConfig::default())
            .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::LargestJump);
        assert_eq!(decision.threshold, 143.5);
    }

    #[test]
    fn global_threshold_falls_back_for_flat_values() {
        let decision = global_threshold(&[201.0, 205.0, 208.0], ThresholdConfig::default())
            .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::PageFallback);
        assert_eq!(decision.threshold, 200.0);
    }

    #[test]
    fn local_threshold_uses_min_max_for_two_options() {
        let decision =
            local_threshold(&[70.0, 210.0], 150.0, ThresholdConfig::default()).expect("threshold");
        assert_eq!(decision.source, ThresholdSource::LocalMinMax);
        assert_eq!(decision.threshold, 140.0);
    }

    #[test]
    fn local_threshold_falls_back_to_global_when_jump_is_small() {
        let decision = local_threshold(
            &[180.0, 190.0, 195.0, 200.0],
            150.0,
            ThresholdConfig::default(),
        )
        .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::GlobalFallback);
        assert_eq!(decision.threshold, 150.0);
    }
}
