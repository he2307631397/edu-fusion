use fusion_api::answer_sheet::{RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest};

pub const RECOGNIZE_ANSWER_SHEET_PATH: &str = "/v1/answer-sheets:recognize";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognizeAnswerSheetBuilder {
    template_id: String,
    image_ref: String,
}

impl RecognizeAnswerSheetBuilder {
    pub fn new(template_id: impl Into<String>, image_ref: impl Into<String>) -> Self {
        Self {
            template_id: template_id.into(),
            image_ref: image_ref.into(),
        }
    }

    pub fn build(self) -> RecognizeAnswerSheetApiRequest {
        RecognizeAnswerSheetApiRequest {
            template_id: self.template_id,
            image_ref: self.image_ref,
            options: RecognizeAnswerSheetApiOptions::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_foundational_recognition_request() {
        let request = RecognizeAnswerSheetBuilder::new("template-v1", "file://sheet.png").build();
        assert_eq!(RECOGNIZE_ANSWER_SHEET_PATH, "/v1/answer-sheets:recognize");
        assert_eq!(request.template_id, "template-v1");
        assert_eq!(request.image_ref, "file://sheet.png");
    }
}
