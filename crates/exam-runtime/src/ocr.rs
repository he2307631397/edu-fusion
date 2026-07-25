use crate::answer_sheet::{AnswerSheetRecognitionResult, AnswerSheetRecognitionStatus};
use fusion_core::{FusionError, FusionResult};
use ocr_runtime::{OcrBackend, OcrRequest, OcrRuntime, OcrTextResult, OcrTextStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub struct AnswerSheetOcrRequest {
    pub answer_sheet: AnswerSheetRecognitionResult,
    pub ocr: OcrRequest,
    pub ocr_required: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetOcrResult {
    pub status: AnswerSheetRecognitionStatus,
    pub answer_sheet: AnswerSheetRecognitionResult,
    pub ocr_text: Vec<OcrTextResult>,
    pub warnings: Vec<String>,
}

pub fn recognize_answer_sheet_with_ocr<B: OcrBackend>(
    backend: &B,
    request: AnswerSheetOcrRequest,
) -> FusionResult<AnswerSheetOcrResult> {
    let ocr_text = match OcrRuntime::new().recognize(backend, request.ocr) {
        Ok(ocr_text) => ocr_text,
        Err(err) if request.ocr_required => return Err(err),
        Err(err) => {
            let warnings = vec![format!("OCR failed but was optional: {}", err)];
            let status = map_combined_status(&request.answer_sheet, &warnings);
            return Ok(AnswerSheetOcrResult {
                status,
                answer_sheet: request.answer_sheet,
                ocr_text: Vec::new(),
                warnings,
            });
        }
    };
    let warnings = collect_ocr_review_warnings(&ocr_text);

    if request.ocr_required && !warnings.is_empty() {
        return Err(FusionError::recognition_failed(format!(
            "required OCR failed review gate: {}",
            warnings.join("; ")
        )));
    }

    let status = map_combined_status(&request.answer_sheet, &warnings);
    Ok(AnswerSheetOcrResult {
        status,
        answer_sheet: request.answer_sheet,
        ocr_text,
        warnings,
    })
}

fn map_combined_status(
    answer_sheet: &AnswerSheetRecognitionResult,
    ocr_warnings: &[String],
) -> AnswerSheetRecognitionStatus {
    if !ocr_warnings.is_empty()
        && matches!(
            answer_sheet.status,
            AnswerSheetRecognitionStatus::Recognized
                | AnswerSheetRecognitionStatus::RecognizedWithWarnings
        )
    {
        AnswerSheetRecognitionStatus::RecognizedWithWarnings
    } else {
        answer_sheet.status.clone()
    }
}

fn collect_ocr_review_warnings(ocr_text: &[OcrTextResult]) -> Vec<String> {
    ocr_text
        .iter()
        .filter_map(|result| match result.status {
            OcrTextStatus::Recognized | OcrTextStatus::Blank => None,
            OcrTextStatus::LowConfidence => Some(format!(
                "OCR region {} requires review: low_confidence",
                result.region_id
            )),
            OcrTextStatus::BackendUnavailable => Some(format!(
                "OCR region {} requires review: backend_unavailable",
                result.region_id
            )),
            OcrTextStatus::Failed => Some(format!(
                "OCR region {} requires review: failed",
                result.region_id
            )),
        })
        .collect()
}
