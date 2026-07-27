use axum::extract::rejection::JsonRejection;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;

use crate::error::HttpError;
use crate::region_recognition::{RegionObjectStore, RegionOcrRecognizer, RegionOmrRecognizer};
use crate::server::AppState;

use super::dto::{OcrModelAdminStatusResponse, OcrModelDownloadJob, StartOcrModelDownloadRequest};
use super::error::OcrModelAdminError;

pub async fn get_ocr_model_admin<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
) -> Json<OcrModelAdminStatusResponse>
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
) -> Result<(StatusCode, Json<OcrModelDownloadJob>), HttpError>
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
) -> Result<Json<OcrModelDownloadJob>, HttpError>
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
