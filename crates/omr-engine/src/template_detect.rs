use fusion_core::{FusionError, FusionResult, ImageSize, Region};
use opencv::core::{Point as CvPoint, Rect, Scalar, Size, Vector};
use opencv::imgcodecs;
use opencv::imgproc;
use opencv::prelude::*;
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;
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
    image_path: impl AsRef<Path>,
    hints: &TemplateDetectionHints,
) -> FusionResult<TemplateDetectionReport> {
    let image_path = image_path.as_ref();
    let image = imgcodecs::imread(
        image_path
            .to_str()
            .ok_or_else(|| FusionError::invalid_input("image path must be valid UTF-8"))?,
        imgcodecs::IMREAD_GRAYSCALE,
    )
    .map_err(|error| {
        FusionError::image_decode(format!("image could not be loaded by OpenCV: {error}"))
    })?;
    if image.empty() {
        return Err(FusionError::image_decode(format!(
            "image {} could not be loaded by OpenCV",
            image_path.display()
        )));
    }

    let image_width = image.cols() as u32;
    let image_height = image.rows() as u32;
    if image_width != hints.page_width || image_height != hints.page_height {
        return Err(FusionError::template_mismatch(format!(
            "image dimensions {}x{} do not match hints {}x{}",
            image_width, image_height, hints.page_width, hints.page_height
        )));
    }

    let mut thresholded = Mat::default();
    imgproc::threshold(
        &image,
        &mut thresholded,
        0.0,
        255.0,
        imgproc::THRESH_BINARY_INV | imgproc::THRESH_OTSU,
    )
    .map_err(|error| FusionError::image_decode(format!("threshold failed: {error}")))?;

    let kernel = imgproc::get_structuring_element(
        imgproc::MORPH_ELLIPSE,
        Size::new(3, 3),
        CvPoint::new(-1, -1),
    )
    .map_err(|error| FusionError::image_decode(format!("morphology kernel failed: {error}")))?;
    let mut cleaned = Mat::default();
    imgproc::morphology_ex(
        &thresholded,
        &mut cleaned,
        imgproc::MORPH_OPEN,
        &kernel,
        CvPoint::new(-1, -1),
        1,
        opencv::core::BORDER_CONSTANT,
        Scalar::all(0.0),
    )
    .map_err(|error| FusionError::image_decode(format!("morphology failed: {error}")))?;

    let mut contours: Vector<Vector<CvPoint>> = Vector::new();
    imgproc::find_contours(
        &cleaned,
        &mut contours,
        imgproc::RETR_EXTERNAL,
        imgproc::CHAIN_APPROX_SIMPLE,
        CvPoint::new(0, 0),
    )
    .map_err(|error| FusionError::image_decode(format!("find contours failed: {error}")))?;

    let mut accepted = Vec::new();
    let mut rejected_count = 0usize;
    for index in 0..contours.len() {
        let contour = contours
            .get(index)
            .map_err(|error| FusionError::image_decode(format!("contour read failed: {error}")))?;
        let rect = imgproc::bounding_rect(&contour)
            .map_err(|error| FusionError::image_decode(format!("bounding rect failed: {error}")))?;
        let region = rect_to_region(rect)?;

        if let Some(group_id) = best_matching_group_id(region, &hints.groups) {
            accepted.push(DetectedBubbleCandidate { region, group_id });
        } else {
            rejected_count += 1;
        }
    }

    sort_candidates(&mut accepted);
    for group in &hints.groups {
        let group_count = accepted
            .iter()
            .filter(|candidate| candidate.group_id == group.block_id)
            .count();
        let expected = group.expected_rows * group.expected_columns;
        if group_count != expected {
            return Err(FusionError::template_invalid(format!(
                "group {} detected {} candidates but expected {}",
                group.block_id, group_count, expected
            )));
        }
    }

    Ok(TemplateDetectionReport {
        image_width,
        image_height,
        accepted_count: accepted.len(),
        rejected_count,
        candidates: accepted,
    })
}

pub fn write_detection_overlay(
    image_path: impl AsRef<Path>,
    candidates: &[DetectedBubbleCandidate],
    overlay_path: impl AsRef<Path>,
) -> FusionResult<()> {
    let image_path = image_path.as_ref();
    let overlay_path = overlay_path.as_ref();
    let mut image = imgcodecs::imread(
        image_path
            .to_str()
            .ok_or_else(|| FusionError::invalid_input("image path must be valid UTF-8"))?,
        imgcodecs::IMREAD_COLOR,
    )
    .map_err(|error| {
        FusionError::image_decode(format!("image could not be loaded by OpenCV: {error}"))
    })?;
    if image.empty() {
        return Err(FusionError::image_decode(format!(
            "image {} could not be loaded by OpenCV",
            image_path.display()
        )));
    }

    for candidate in candidates {
        let rect = Rect::new(
            candidate.region.x.round() as i32,
            candidate.region.y.round() as i32,
            candidate.region.width.round() as i32,
            candidate.region.height.round() as i32,
        );
        imgproc::rectangle(
            &mut image,
            rect,
            Scalar::new(0.0, 255.0, 0.0, 0.0),
            2,
            imgproc::LINE_8,
            0,
        )
        .map_err(|error| FusionError::image_decode(format!("overlay rectangle failed: {error}")))?;
    }

    let written = imgcodecs::imwrite(
        overlay_path
            .to_str()
            .ok_or_else(|| FusionError::invalid_input("overlay path must be valid UTF-8"))?,
        &image,
        &Vector::new(),
    )
    .map_err(|error| {
        FusionError::invalid_input(format!("overlay PNG could not be written: {error}"))
    })?;
    if !written {
        return Err(FusionError::invalid_input(format!(
            "overlay PNG {} was not written by OpenCV",
            overlay_path.display()
        )));
    }
    Ok(())
}

fn rect_to_region(rect: Rect) -> FusionResult<Region> {
    Region::new(
        rect.x as f32,
        rect.y as f32,
        rect.width as f32,
        rect.height as f32,
    )
    .map_err(|error| FusionError::image_decode(format!("detected region is invalid: {error}")))
}

fn region_is_candidate_for_group(region: Region, group: &DetectionGroupHint) -> bool {
    region.width >= group.min_bubble_width
        && region.width <= group.max_bubble_width
        && region.height >= group.min_bubble_height
        && region.height <= group.max_bubble_height
        && region.x >= group.search_region.x
        && region.y >= group.search_region.y
        && region.right() <= group.search_region.right()
        && region.bottom() <= group.search_region.bottom()
}

fn best_matching_group_id(region: Region, groups: &[DetectionGroupHint]) -> Option<String> {
    groups
        .iter()
        .filter(|group| region_is_candidate_for_group(region, group))
        .min_by(|left, right| compare_candidate_groups(region, left, right))
        .map(|group| group.block_id.clone())
}

fn compare_candidate_groups(
    region: Region,
    left: &DetectionGroupHint,
    right: &DetectionGroupHint,
) -> Ordering {
    search_region_area(left)
        .partial_cmp(&search_region_area(right))
        .unwrap_or(Ordering::Equal)
        .then_with(|| {
            center_distance_squared(region, left)
                .partial_cmp(&center_distance_squared(region, right))
                .unwrap_or(Ordering::Equal)
        })
        .then_with(|| left.block_id.cmp(&right.block_id))
}

fn search_region_area(group: &DetectionGroupHint) -> f32 {
    group.search_region.width * group.search_region.height
}

fn center_distance_squared(region: Region, group: &DetectionGroupHint) -> f32 {
    let region_center_x = region.x + region.width / 2.0;
    let region_center_y = region.y + region.height / 2.0;
    let search_center_x = group.search_region.x + group.search_region.width / 2.0;
    let search_center_y = group.search_region.y + group.search_region.height / 2.0;
    let dx = region_center_x - search_center_x;
    let dy = region_center_y - search_center_y;
    dx * dx + dy * dy
}

fn sort_candidates(candidates: &mut [DetectedBubbleCandidate]) {
    candidates.sort_by(|left, right| {
        left.group_id.cmp(&right.group_id).then_with(|| {
            left.region
                .y
                .partial_cmp(&right.region.y)
                .unwrap_or(Ordering::Equal)
                .then(
                    left.region
                        .x
                        .partial_cmp(&right.region.x)
                        .unwrap_or(Ordering::Equal),
                )
        })
    });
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

    #[test]
    fn candidate_filter_accepts_regions_inside_group_bounds() {
        let hints = valid_hints();
        let group = &hints.groups[0];
        let region = Region {
            x: 120.0,
            y: 130.0,
            width: 12.0,
            height: 14.0,
        };

        assert!(region_is_candidate_for_group(region, group));
    }

    #[test]
    fn candidate_filter_rejects_regions_outside_group_bounds() {
        let hints = valid_hints();
        let group = &hints.groups[0];
        let region = Region {
            x: 499.0,
            y: 130.0,
            width: 12.0,
            height: 14.0,
        };

        assert!(!region_is_candidate_for_group(region, group));
    }

    #[test]
    fn candidate_filter_rejects_regions_outside_bubble_size_bounds() {
        let hints = valid_hints();
        let group = &hints.groups[0];
        let region = Region {
            x: 120.0,
            y: 130.0,
            width: 41.0,
            height: 14.0,
        };

        assert!(!region_is_candidate_for_group(region, group));
    }

    #[test]
    fn sorts_candidates_by_group_then_row_then_column() {
        let mut candidates = vec![
            DetectedBubbleCandidate {
                group_id: "b".to_string(),
                region: Region {
                    x: 50.0,
                    y: 10.0,
                    width: 10.0,
                    height: 10.0,
                },
            },
            DetectedBubbleCandidate {
                group_id: "a".to_string(),
                region: Region {
                    x: 40.0,
                    y: 20.0,
                    width: 10.0,
                    height: 10.0,
                },
            },
            DetectedBubbleCandidate {
                group_id: "a".to_string(),
                region: Region {
                    x: 30.0,
                    y: 10.0,
                    width: 10.0,
                    height: 10.0,
                },
            },
        ];

        sort_candidates(&mut candidates);

        assert_eq!(candidates[0].group_id, "a");
        assert_eq!(candidates[0].region.x, 30.0);
        assert_eq!(candidates[1].group_id, "a");
        assert_eq!(candidates[1].region.x, 40.0);
        assert_eq!(candidates[2].group_id, "b");
    }

    #[test]
    fn overlapping_candidate_group_assignment_prefers_smallest_region_then_block_id() {
        let mut hints = valid_hints();
        hints.groups = vec![
            DetectionGroupHint {
                block_id: "z_larger".to_string(),
                search_region: Region {
                    x: 100.0,
                    y: 100.0,
                    width: 400.0,
                    height: 300.0,
                },
                ..hints.groups[0].clone()
            },
            DetectionGroupHint {
                block_id: "a_smaller".to_string(),
                search_region: Region {
                    x: 110.0,
                    y: 110.0,
                    width: 100.0,
                    height: 100.0,
                },
                ..hints.groups[0].clone()
            },
        ];
        let region = Region {
            x: 120.0,
            y: 130.0,
            width: 12.0,
            height: 14.0,
        };

        assert_eq!(
            best_matching_group_id(region, &hints.groups).as_deref(),
            Some("a_smaller")
        );
    }

    #[test]
    fn overlapping_equal_group_assignment_uses_block_id_tiebreaker() {
        let mut hints = valid_hints();
        hints.groups = vec![
            DetectionGroupHint {
                block_id: "z_group".to_string(),
                ..hints.groups[0].clone()
            },
            DetectionGroupHint {
                block_id: "a_group".to_string(),
                ..hints.groups[0].clone()
            },
        ];
        let region = Region {
            x: 120.0,
            y: 130.0,
            width: 12.0,
            height: 14.0,
        };

        assert_eq!(
            best_matching_group_id(region, &hints.groups).as_deref(),
            Some("a_group")
        );
    }

    #[test]
    fn writes_detection_overlay_png() {
        let mut input_path = std::env::temp_dir();
        input_path.push(format!(
            "edufusion-overlay-input-{}.png",
            std::process::id()
        ));
        let mut output_path = std::env::temp_dir();
        output_path.push(format!(
            "edufusion-overlay-output-{}.png",
            std::process::id()
        ));

        let image =
            image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_pixel(60, 40, image::Luma([240]));
        image.save(&input_path).expect("write synthetic input");
        let candidates = vec![DetectedBubbleCandidate {
            group_id: "choice_block_1".to_string(),
            region: Region {
                x: 10.0,
                y: 8.0,
                width: 20.0,
                height: 12.0,
            },
        }];

        write_detection_overlay(&input_path, &candidates, &output_path).expect("write overlay");

        let metadata = std::fs::metadata(&output_path).expect("overlay metadata");
        assert!(metadata.len() > 0);

        std::fs::remove_file(input_path).expect("remove input");
        std::fs::remove_file(output_path).expect("remove output");
    }

    #[test]
    fn committed_real_sample_image_produces_expected_candidate_report() {
        let fixture_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/answer-sheets/real-samples");
        let image_path = fixture_dir.join("rendered/answer-sheet-template-page1-200dpi.png");
        let hints_path = fixture_dir.join("hints/real-answer-sheet-layout-hints.json");
        let hints = load_detection_hints(&hints_path).expect("valid committed hints");

        let report = detect_template_candidates(&image_path, &hints).expect("candidate report");

        let expected: usize = hints
            .groups
            .iter()
            .map(|group| group.expected_rows * group.expected_columns)
            .sum();
        assert_eq!(report.image_width, hints.page_width);
        assert_eq!(report.image_height, hints.page_height);
        assert_eq!(report.accepted_count, expected);
        assert_eq!(report.candidates.len(), expected);
    }
}
