use fusion_api::answer_sheet::{RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest};
use fusion_api::version::ApiVersion;

pub use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;

#[derive(Debug, Clone, PartialEq)]
pub struct RecognizeAnswerSheetBuilder {
    request_id: String,
    template_ref: String,
    image_ref: String,
    options: RecognizeAnswerSheetApiOptions,
}

impl RecognizeAnswerSheetBuilder {
    pub fn new(
        request_id: impl Into<String>,
        template_ref: impl Into<String>,
        image_ref: impl Into<String>,
    ) -> Self {
        Self {
            request_id: request_id.into(),
            template_ref: template_ref.into(),
            image_ref: image_ref.into(),
            options: RecognizeAnswerSheetApiOptions::default(),
        }
    }

    pub fn review_confidence_threshold(mut self, threshold: f64) -> Self {
        self.options.review_confidence_threshold = threshold;
        self
    }

    pub fn include_debug(mut self, include_debug: bool) -> Self {
        self.options.include_debug = include_debug;
        self
    }

    pub fn save_marked_image(mut self, save_marked_image: bool) -> Self {
        self.options.save_marked_image = save_marked_image;
        self
    }

    pub fn save_normalized_image(mut self, save_normalized_image: bool) -> Self {
        self.options.save_normalized_image = save_normalized_image;
        self
    }

    pub fn build(self) -> RecognizeAnswerSheetApiRequest {
        RecognizeAnswerSheetApiRequest {
            api_version: ApiVersion::V1,
            request_id: self.request_id,
            template_ref: self.template_ref,
            image_ref: self.image_ref,
            options: self.options,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_foundational_recognition_request() {
        let request =
            RecognizeAnswerSheetBuilder::new("req-001", "template-v1", "file://sheet.png").build();
        assert_eq!(RECOGNIZE_ANSWER_SHEET_PATH, "/v1/answer-sheets:recognize");
        assert_eq!(request.api_version, ApiVersion::V1);
        assert_eq!(request.request_id, "req-001");
        assert_eq!(request.template_ref, "template-v1");
        assert_eq!(request.image_ref, "file://sheet.png");
    }
}
