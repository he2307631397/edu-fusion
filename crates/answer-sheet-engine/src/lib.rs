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
    use crate::template::*;

    #[test]
    fn template_keeps_identifier() {
        let template = AnswerSheetTemplate {
            schema_version: "1.1".to_string(),
            template: TemplateMetadata {
                template_id: "standard-answer-sheet-v1".to_string(),
                name: "Standard".to_string(),
                version: "1.1.0".to_string(),
                status: Some(TemplateStatus::Active),
                owner: None,
                created_at: None,
                updated_at: None,
            },
            document: DocumentSpec {
                page_count: 1,
                page_size: PageSize {
                    width: 300.0,
                    height: 300.0,
                    unit: Some(PageUnit::Pt),
                },
                scan: None,
            },
            render: None,
            calibration: None,
            regions: vec![],
            output_schema: None,
        };
        assert_eq!(template.template.template_id, "standard-answer-sheet-v1");
    }
}
