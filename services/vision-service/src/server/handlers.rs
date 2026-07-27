use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use fusion_api::answer_sheet::RecognizeAnswerSheetApiEnvelope;
use fusion_api::service::AnswerSheetApiService;
use fusion_core::FusionErrorKind;

use crate::error::HttpError;
use crate::ocr_model_admin::{OcrModelAdminError, StartOcrModelDownloadRequest};
use crate::region_recognition::{
    RegionBatchResponse, RegionObjectStore, RegionOcrRecognizer, RegionOmrRecognizer,
};
use crate::server::reqsp::{
    HealthResponse, OcrReadinessResponse, ReadinessResponse, RecognizeAnswerSheetHttpRequest,
};
use crate::server::{AppState, ReadinessStatus};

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
    request: Result<Json<crate::region_api::RegionBatchRequest>, JsonRejection>,
) -> Result<Json<RegionBatchResponse>, HttpError>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    let Json(request) = request.map_err(|rejection| HttpError::BadRequest {
        message: format!("invalid JSON request body: {}", rejection.body_text()),
    })?;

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

pub async fn get_ocr_model_admin<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
) -> Json<crate::ocr_model_admin::OcrModelAdminStatusResponse>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    Json(state.ocr_model_admin.status())
}

pub async fn start_ocr_model_download<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
    request: Result<Json<StartOcrModelDownloadRequest>, JsonRejection>,
) -> Result<
    (
        StatusCode,
        Json<crate::ocr_model_admin::OcrModelDownloadJob>,
    ),
    HttpError,
>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    let Json(request) = request.map_err(|rejection| HttpError::BadRequest {
        message: format!("invalid JSON request body: {}", rejection.body_text()),
    })?;
    state
        .ocr_model_admin
        .start_download(request)
        .map(|job| (StatusCode::ACCEPTED, Json(job)))
        .map_err(admin_error_to_http)
}

pub async fn get_ocr_model_download_job<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
    Path(job_id): Path<String>,
) -> Result<Json<crate::ocr_model_admin::OcrModelDownloadJob>, HttpError>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    state
        .ocr_model_admin
        .job(&job_id)
        .map(Json)
        .map_err(admin_error_to_http)
}

fn admin_error_to_http(error: OcrModelAdminError) -> HttpError {
    match error {
        OcrModelAdminError::Disabled | OcrModelAdminError::MissingStoreDir => {
            HttpError::ServiceUnavailable {
                message: error.to_string(),
            }
        }
        OcrModelAdminError::Conflict => HttpError::Conflict {
            message: error.to_string(),
        },
        OcrModelAdminError::NotFound => HttpError::NotFound {
            message: error.to_string(),
        },
    }
}
