use answer_sheet_engine::aggregate::FieldAnswer;
use exam_runtime::answer_sheet::{AnswerSheetRecognitionResult, AnswerSheetRecognitionStatus};
use exam_runtime::ocr::{recognize_answer_sheet_with_ocr, AnswerSheetOcrRequest};
use fusion_core::{Confidence, FusionError, FusionErrorKind, FusionResult, ImageSize, Region};
use ocr_runtime::{
    OcrBackend, OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest, OcrTextResult,
    OcrTextStatus, OcrWarning, StaticFixtureOcrBackend, StaticFixtureText,
};
use std::collections::BTreeMap;

fn answer_sheet_result() -> AnswerSheetRecognitionResult {
    AnswerSheetRecognitionResult {
        status: AnswerSheetRecognitionStatus::Recognized,
        template_id: "real-answer-sheet-template".to_string(),
        answers: Vec::<FieldAnswer>::new(),
        source_image: None,
        normalized_image: None,
        marked_image: None,
        warnings: Vec::new(),
    }
}

fn ocr_request() -> OcrRequest {
    OcrRequest {
        image: OcrImage {
            image_id: "normalized-page-1".to_string(),
            size: ImageSize::new(100, 80).expect("size"),
            pixels: vec![240; 100 * 80],
        },
        regions: vec![OcrRegion {
            region_id: "student_name".to_string(),
            label: "Student name".to_string(),
            kind: OcrRegionKind::StudentName,
            rect: Region::new(10.0, 10.0, 30.0, 12.0).expect("region"),
            expected_language: Some("zh-Hans".to_string()),
            metadata: BTreeMap::new(),
        }],
        options: OcrOptions::default(),
        source_image: None,
    }
}

#[test]
fn combines_answer_sheet_omr_with_static_ocr_results() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.96).expect("confidence"),
    }])
    .expect("backend");

    let result = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("combined recognition");

    assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
    assert_eq!(
        result.answer_sheet.template_id,
        "real-answer-sheet-template"
    );
    assert_eq!(result.ocr_text.len(), 1);
    assert_eq!(result.ocr_text[0].region_id, "student_name");
    assert_eq!(result.ocr_text[0].text, "张三");
    assert_eq!(result.ocr_text[0].status, OcrTextStatus::Recognized);
    assert!(result.warnings.is_empty());
}

#[test]
fn optional_ocr_warning_does_not_fail_successful_omr() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.50).expect("confidence"),
    }])
    .expect("backend");

    let result = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("combined recognition");

    assert_eq!(
        result.status,
        AnswerSheetRecognitionStatus::RecognizedWithWarnings
    );
    assert_eq!(
        result.answer_sheet.status,
        AnswerSheetRecognitionStatus::Recognized
    );
    assert_eq!(result.ocr_text[0].status, OcrTextStatus::LowConfidence);
    assert_eq!(
        result.ocr_text[0].warnings,
        vec![OcrWarning::LowConfidence {
            region_id: "student_name".to_string(),
            confidence: Confidence::new(0.50).expect("confidence"),
            threshold: 0.85,
        }]
    );
    assert_eq!(
        result.warnings,
        vec!["OCR region student_name requires review: low_confidence".to_string()]
    );
}

struct FailingOcrBackend;

impl OcrBackend for FailingOcrBackend {
    fn backend_id(&self) -> &'static str {
        "failing-test"
    }

    fn recognize_text(&self, _request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Err(FusionError::recognition_failed("deterministic OCR failure"))
    }
}

#[test]
fn optional_ocr_runtime_error_preserves_successful_omr_as_warning() {
    let result = recognize_answer_sheet_with_ocr(
        &FailingOcrBackend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("optional OCR failure should preserve answer sheet result");

    assert_eq!(
        result.status,
        AnswerSheetRecognitionStatus::RecognizedWithWarnings
    );
    assert_eq!(
        result.answer_sheet.status,
        AnswerSheetRecognitionStatus::Recognized
    );
    assert!(result.ocr_text.is_empty());
    assert_eq!(
        result.warnings,
        vec![
            "OCR failed but was optional: RecognitionFailed: deterministic OCR failure".to_string()
        ]
    );
}

#[test]
fn required_ocr_warning_fails_combined_path_without_erasing_omr_boundary() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.50).expect("confidence"),
    }])
    .expect("backend");

    let err = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: true,
        },
    )
    .expect_err("required OCR review warning should fail combined path");

    assert_eq!(err.kind(), &FusionErrorKind::RecognitionFailed);
    assert!(
        err.to_string()
            .contains("required OCR failed review gate: OCR region student_name requires review: low_confidence"),
        "unexpected error: {err}"
    );
}

#[test]
fn combined_result_serializes_stable_omr_and_ocr_payload() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.96).expect("confidence"),
    }])
    .expect("backend");

    let result = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("combined recognition");

    let json = serde_json::to_value(&result).expect("json");

    assert_eq!(
        json,
        serde_json::json!({
            "status": "recognized",
            "answer_sheet": {
                "status": "recognized",
                "template_id": "real-answer-sheet-template",
                "answers": [],
                "source_image": null,
                "normalized_image": null,
                "marked_image": null,
                "warnings": []
            },
            "ocr_text": [{
                "region_id": "student_name",
                "text": "张三",
                "confidence": Confidence::new(0.96).expect("confidence").value(),
                "backend": "static-fixture",
                "evidence": {
                    "region": {
                        "x": 10.0,
                        "y": 10.0,
                        "width": 30.0,
                        "height": 12.0
                    },
                    "source_image": null
                },
                "warnings": [],
                "status": "recognized"
            }],
            "warnings": []
        })
    );
}
