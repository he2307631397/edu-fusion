//! Answer-sheet template and aggregation boundary.

pub mod field_range;

use fusion_core::{FusionError, FusionResult};

/// Versioned answer-sheet template identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnswerSheetTemplate {
    id: String,
}

impl AnswerSheetTemplate {
    /// Creates a template identity with a non-empty id.
    pub fn new(id: impl Into<String>) -> FusionResult<Self> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(FusionError::invalid_input("template id must not be empty"));
        }
        Ok(Self { id })
    }

    /// Returns the template id.
    pub fn id(&self) -> &str {
        &self.id
    }
}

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

    #[test]
    fn template_keeps_identifier() {
        let template =
            AnswerSheetTemplate::new("standard-answer-sheet-v1").expect("valid template");
        assert_eq!(template.id(), "standard-answer-sheet-v1");
    }

    #[test]
    fn template_rejects_empty_identifier() {
        assert!(AnswerSheetTemplate::new(" ").is_err());
    }
}
