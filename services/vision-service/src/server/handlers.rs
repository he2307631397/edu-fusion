use axum::extract::rejection::JsonRejection;
use axum::extract::State;
use axum::Json;
use fusion_api::answer_sheet::RecognizeAnswerSheetApiEnvelope;
use fusion_api::service::AnswerSheetApiService;
use fusion_core::FusionErrorKind;

use crate::error::HttpError;
use crate::region_recognition::{
    RegionBatchResponse, RegionObjectStore, RegionOcrRecognizer, RegionOmrRecognizer,
};
use crate::server::reqsp::{
    HealthResponse, OcrReadinessResponse, ReadinessResponse, RecognizeAnswerSheetHttpRequest,
};
use crate::server::{AppState, ReadinessStatus};
use crate::template_api::RegionRecognitionHttpRequest;
use crate::template_compiler::compile_template_recognition_request;

pub async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service: "vision-service".to_string(),
    })
}

pub async fn readyz<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
) -> (axum::http::StatusCode, Json<ReadinessResponse>)
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    let (status_code, status) = match state.readiness.status() {
        ReadinessStatus::Ready => (axum::http::StatusCode::OK, "ready"),
        ReadinessStatus::Warming => (axum::http::StatusCode::SERVICE_UNAVAILABLE, "warming"),
    };

    (
        status_code,
        Json(ReadinessResponse {
            status: status.to_string(),
            service: "vision-service".to_string(),
            message: state.readiness.message().map(str::to_string),
            ocr: state
                .readiness
                .ocr_status()
                .map(|ocr| OcrReadinessResponse {
                    enabled: ocr.enabled,
                    backend: ocr.backend.to_string(),
                    warmup: ocr.warmup.to_string(),
                    model_loaded: ocr.model_loaded,
                }),
        }),
    )
}

pub async fn recognize_answer_sheet(
    request: Result<Json<RecognizeAnswerSheetHttpRequest>, JsonRejection>,
) -> Result<Json<RecognizeAnswerSheetApiEnvelope>, HttpError> {
    let Json(request) = request.map_err(|rejection| HttpError::BadRequest {
        message: format!("invalid JSON request body: {}", rejection.body_text()),
    })?;
    let response =
        AnswerSheetApiService::local_files().recognize_answer_sheet(request.into_api_request());
    Ok(Json(response))
}

pub async fn recognize_answer_sheet_regions<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
    request: Result<Json<RegionRecognitionHttpRequest>, JsonRejection>,
) -> Result<Json<RegionBatchResponse>, HttpError>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    let Json(request) = request.map_err(|rejection| HttpError::BadRequest {
        message: format!("invalid JSON request body: {}", rejection.body_text()),
    })?;
    let request = match request {
        RegionRecognitionHttpRequest::TemplateFirst(request) => {
            compile_template_recognition_request(request).map_err(|error| {
                HttpError::BadRequest {
                    message: error.message().to_string(),
                }
            })?
        }
        RegionRecognitionHttpRequest::Legacy(request) => request,
    };

    let response = state
        .region_service
        .recognize(request)
        .await
        .map_err(|error| {
            if error.kind() == &FusionErrorKind::InvalidInput {
                HttpError::BadRequest {
                    message: error.message().to_string(),
                }
            } else {
                HttpError::BadRequest {
                    message: error.to_string(),
                }
            }
        })?;
    Ok(Json(response))
}
