//! OMR recognition engine boundary for answer-sheet recognition.

pub mod classify;
pub mod config;
pub mod image_buffer;
pub mod sampling;
pub mod threshold;

/// Phase 1 OMR engine facade.
#[derive(Debug, Default, Clone, Copy)]
pub struct OmrEngine;

impl OmrEngine {
    /// Creates a new OMR engine facade.
    pub fn new() -> Self {
        Self
    }

    /// Returns the capability owned by this crate.
    pub fn capability(&self) -> &'static str {
        "answer-sheet-omr"
    }
}

/// Input metadata for a future answer-sheet recognition request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmrRequest {
    pub template_id: String,
    pub image_ref: String,
}

/// Minimal OMR result envelope used before algorithm implementation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OmrResult {
    pub template_id: String,
    pub status: OmrStatus,
}

/// High-level recognition status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OmrStatus {
    Accepted,
    NeedsReview,
    TemplateMismatch,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn omr_engine_reports_phase_one_scope() {
        let engine = OmrEngine::new();
        assert_eq!(engine.capability(), "answer-sheet-omr");
    }
}
