use crate::field_range::expand_field_labels;
use crate::template::{AnswerSheetTemplate, BubbleDirection, BubbleSize, BubbleSpec};
use fusion_core::{FusionError, FusionResult, Region};
use std::collections::HashSet;

pub fn expand_template_bubbles(template: &AnswerSheetTemplate) -> FusionResult<Vec<BubbleSpec>> {
    validate_template_identity(template)?;
    let mut seen = HashSet::new();
    let mut bubbles = Vec::new();

    for block in &template.field_blocks {
        if block.block_id.trim().is_empty() {
            return Err(FusionError::template_invalid(
                "field block id must not be empty",
            ));
        }
        if block.bubble_values.is_empty() {
            return Err(FusionError::template_invalid(format!(
                "field block {} must define bubble values",
                block.block_id
            )));
        }

        let labels = expand_field_labels(&block.field_labels)?;
        let bubble_size = block.bubble_size.unwrap_or(BubbleSize {
            width: template.defaults.bubble_width,
            height: template.defaults.bubble_height,
        });

        for (label_index, field_label) in labels.iter().enumerate() {
            if !seen.insert(field_label.clone()) {
                return Err(FusionError::template_invalid(format!(
                    "duplicate field label: {field_label}"
                )));
            }

            for (value_index, value) in block.bubble_values.iter().enumerate() {
                let region = bubble_region(template, block, label_index, value_index, bubble_size)?;
                bubbles.push(BubbleSpec {
                    field_label: field_label.clone(),
                    field_type: block.field_type.clone(),
                    value: value.clone(),
                    region,
                });
            }
        }
    }

    Ok(bubbles)
}

fn validate_template_identity(template: &AnswerSheetTemplate) -> FusionResult<()> {
    if template.template_id.trim().is_empty() {
        return Err(FusionError::template_invalid(
            "template_id must not be empty",
        ));
    }
    if template.version.trim().is_empty() {
        return Err(FusionError::template_invalid(
            "template version must not be empty",
        ));
    }
    if template.defaults.bubble_width <= 0.0 || template.defaults.bubble_height <= 0.0 {
        return Err(FusionError::template_invalid(
            "default bubble dimensions must be greater than zero",
        ));
    }
    Ok(())
}

fn bubble_region(
    template: &AnswerSheetTemplate,
    block: &crate::template::FieldBlock,
    label_index: usize,
    value_index: usize,
    bubble_size: BubbleSize,
) -> FusionResult<Region> {
    if bubble_size.width <= 0.0 || bubble_size.height <= 0.0 {
        return Err(FusionError::template_invalid(
            "bubble dimensions must be greater than zero",
        ));
    }

    let label_offset_x = block.label_gap.x * label_index as f32;
    let label_offset_y = block.label_gap.y * label_index as f32;

    let (value_offset_x, value_offset_y) = match block.direction {
        BubbleDirection::Horizontal => (
            block.bubble_gap.x * value_index as f32,
            block.bubble_gap.y * value_index as f32,
        ),
        BubbleDirection::Vertical => (
            block.bubble_gap.x * value_index as f32,
            block.bubble_gap.y * value_index as f32,
        ),
    };

    let region = Region::new(
        block.origin.x + label_offset_x + value_offset_x,
        block.origin.y + label_offset_y + value_offset_y,
        bubble_size.width,
        bubble_size.height,
    )?;

    if !region.fits_in(template.page) {
        return Err(FusionError::template_invalid(format!(
            "bubble ROI for block {} is outside template page",
            block.block_id
        )));
    }

    Ok(region)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::{BubbleDirection, FieldBlock, FieldType, Gap, TemplateDefaults};
    use fusion_core::{ImageSize, Point};

    fn sample_template() -> AnswerSheetTemplate {
        AnswerSheetTemplate {
            template_id: "standard-choice-sheet-v1".to_string(),
            version: "1.0.0".to_string(),
            page: ImageSize {
                width: 300,
                height: 300,
            },
            defaults: TemplateDefaults {
                bubble_width: 10.0,
                bubble_height: 10.0,
                empty_value: "".to_string(),
            },
            field_blocks: vec![FieldBlock {
                block_id: "choice_block_1".to_string(),
                field_type: FieldType::SingleChoice,
                field_labels: vec!["q1..2".to_string()],
                bubble_values: vec!["A".to_string(), "B".to_string()],
                origin: Point { x: 20.0, y: 30.0 },
                bubble_gap: Gap { x: 15.0, y: 0.0 },
                label_gap: Gap { x: 0.0, y: 20.0 },
                direction: BubbleDirection::Horizontal,
                bubble_size: None,
            }],
            output_columns: vec!["q1..2".to_string()],
        }
    }

    #[test]
    fn expands_field_blocks_to_bubble_specs() {
        let bubbles = expand_template_bubbles(&sample_template()).expect("template expands");
        assert_eq!(bubbles.len(), 4);
        assert_eq!(bubbles[0].field_label, "q1");
        assert_eq!(bubbles[0].value, "A");
        assert_eq!(bubbles[1].region.x, 35.0);
        assert_eq!(bubbles[2].field_label, "q2");
        assert_eq!(bubbles[2].region.y, 50.0);
    }

    #[test]
    fn rejects_out_of_bounds_bubble() {
        let mut template = sample_template();
        template.field_blocks[0].origin.x = 295.0;
        let error = expand_template_bubbles(&template).expect_err("out of bounds is invalid");
        assert!(error.message().contains("outside template page"));
    }
}
