use fusion_core::{FusionError, FusionResult, ImageSize, Region};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDetectionHints {
    pub template_id: String,
    pub version: String,
    pub page_width: u32,
    pub page_height: u32,
    pub groups: Vec<DetectionGroupHint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectionGroupHint {
    pub block_id: String,
    pub field_type: String,
    pub field_labels: Vec<String>,
    pub bubble_values: Vec<String>,
    pub search_region: Region,
    pub expected_rows: usize,
    pub expected_columns: usize,
    pub min_bubble_width: f32,
    pub max_bubble_width: f32,
    pub min_bubble_height: f32,
    pub max_bubble_height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedBubbleCandidate {
    pub region: Region,
    pub group_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDetectionReport {
    pub image_width: u32,
    pub image_height: u32,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub candidates: Vec<DetectedBubbleCandidate>,
}

pub fn load_detection_hints(path: impl AsRef<Path>) -> FusionResult<TemplateDetectionHints> {
    let path = path.as_ref();
    let json = std::fs::read_to_string(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "layout hints file {} could not be read: {error}",
            path.display()
        ))
    })?;
    let hints: TemplateDetectionHints = serde_json::from_str(&json).map_err(|error| {
        FusionError::template_invalid(format!("layout hints JSON could not be parsed: {error}"))
    })?;
    validate_detection_hints(hints)
}

pub fn validate_detection_hints(
    hints: TemplateDetectionHints,
) -> FusionResult<TemplateDetectionHints> {
    if hints.template_id.trim().is_empty() {
        return Err(FusionError::template_invalid(
            "layout hints template_id must not be empty",
        ));
    }
    if hints.version.trim().is_empty() {
        return Err(FusionError::template_invalid(
            "layout hints version must not be empty",
        ));
    }
    if hints.page_width == 0 || hints.page_height == 0 {
        return Err(FusionError::template_invalid(
            "layout hints page dimensions must be greater than zero",
        ));
    }
    let page_size = ImageSize::new(hints.page_width, hints.page_height).map_err(|error| {
        FusionError::template_invalid(format!("layout hints page dimensions are invalid: {error}"))
    })?;
    if hints.groups.is_empty() {
        return Err(FusionError::template_invalid(
            "layout hints must contain at least one group",
        ));
    }
    for group in &hints.groups {
        if group.block_id.trim().is_empty() {
            return Err(FusionError::template_invalid(
                "layout hint group block_id must not be empty",
            ));
        }
        Region::new(
            group.search_region.x,
            group.search_region.y,
            group.search_region.width,
            group.search_region.height,
        )
        .map_err(|error| {
            FusionError::template_invalid(format!(
                "layout hint group {} search region is invalid: {error}",
                group.block_id
            ))
        })?;
        if !group.search_region.fits_in(page_size) {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} search region must be within page bounds",
                group.block_id
            )));
        }
        if group.field_labels.is_empty() || group.bubble_values.is_empty() {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} must define field labels and bubble values",
                group.block_id
            )));
        }
        if group.expected_rows == 0 || group.expected_columns == 0 {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} expected rows and columns must be greater than zero",
                group.block_id
            )));
        }
        let expected = group.expected_rows * group.expected_columns;
        let declared = group.field_labels.len() * group.bubble_values.len();
        if expected != declared {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} expected grid count {} does not match labels x values {}",
                group.block_id, expected, declared
            )));
        }
        if group.min_bubble_width <= 0.0
            || group.max_bubble_width < group.min_bubble_width
            || group.min_bubble_height <= 0.0
            || group.max_bubble_height < group.min_bubble_height
        {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} bubble size bounds are invalid",
                group.block_id
            )));
        }
    }
    Ok(hints)
}

pub fn detect_template_candidates(
    _image_path: impl AsRef<Path>,
    _hints: &TemplateDetectionHints,
) -> FusionResult<TemplateDetectionReport> {
    Err(FusionError::unsupported(
        "OpenCV candidate extraction is not implemented until Task 7",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_hints() -> TemplateDetectionHints {
        TemplateDetectionHints {
            template_id: "real-answer-sheet-v1".to_string(),
            version: "1.0.0".to_string(),
            page_width: 1654,
            page_height: 2339,
            groups: vec![DetectionGroupHint {
                block_id: "choice_block_1".to_string(),
                field_type: "single_choice".to_string(),
                field_labels: vec!["q1".to_string(), "q2".to_string()],
                bubble_values: vec!["A".to_string(), "B".to_string()],
                search_region: Region {
                    x: 100.0,
                    y: 100.0,
                    width: 400.0,
                    height: 200.0,
                },
                expected_rows: 2,
                expected_columns: 2,
                min_bubble_width: 8.0,
                max_bubble_width: 40.0,
                min_bubble_height: 8.0,
                max_bubble_height: 40.0,
            }],
        }
    }

    #[test]
    fn validates_layout_hints() {
        let hints = validate_detection_hints(valid_hints()).expect("valid hints");
        assert_eq!(hints.groups[0].block_id, "choice_block_1");
    }

    #[test]
    fn rejects_mismatched_expected_grid_count() {
        let mut hints = valid_hints();
        hints.groups[0].expected_columns = 3;
        let error = validate_detection_hints(hints).expect_err("grid mismatch");
        assert!(error.message().contains("expected grid count"));
    }

    #[test]
    fn rejects_invalid_search_region_dimensions() {
        let mut hints = valid_hints();
        hints.groups[0].search_region.width = 0.0;
        let error = validate_detection_hints(hints).expect_err("invalid region");
        assert!(error.message().contains("search region"));
    }

    #[test]
    fn rejects_search_region_outside_page_bounds() {
        let mut hints = valid_hints();
        hints.groups[0].search_region.x = 1_600.0;
        let error = validate_detection_hints(hints).expect_err("out of bounds region");
        assert!(error.message().contains("within page bounds"));
    }

    #[test]
    fn committed_real_sample_hints_are_valid() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(
            "../../fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json",
        );
        let hints = load_detection_hints(path).expect("real sample hints load");
        assert_eq!(hints.template_id, "real-answer-sheet-v1");
        assert!(!hints.groups.is_empty());
    }
}
