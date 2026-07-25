//! Exam scenario orchestration boundary.

pub mod answer_sheet;

/// Exam runtime facade for composing recognition pipelines.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExamRuntime;

impl ExamRuntime {
    /// Creates a new exam runtime facade.
    pub fn new() -> Self {
        Self
    }

    /// Lists stable pipeline identifiers exposed by the current scaffold.
    pub fn supported_pipelines(&self) -> &'static [&'static str] {
        &["answer-sheet-recognition"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exam_runtime_exposes_answer_sheet_pipeline() {
        let runtime = ExamRuntime::new();
        assert!(runtime
            .supported_pipelines()
            .contains(&"answer-sheet-recognition"));
    }
}
