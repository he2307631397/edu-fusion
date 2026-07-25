//! Answer-sheet template and aggregation boundary.

pub mod aggregate;
pub mod field_range;
pub mod layout;
pub mod template;
pub mod template_io;
pub mod template_lint;

pub use template::AnswerSheetTemplate;

/// Aggregated answer-sheet recognition status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnswerSheetStatus {
    Recognized,
    NeedsReview,
    TemplateMismatch,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::TemplateDefaults;
    use fusion_core::ImageSize;

    #[test]
    fn template_keeps_identifier() {
        let template = AnswerSheetTemplate {
            template_id: "standard-answer-sheet-v1".to_string(),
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
            field_blocks: vec![],
            output_columns: vec![],
        };
        assert_eq!(template.template_id, "standard-answer-sheet-v1");
    }
}
