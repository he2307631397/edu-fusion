use axum::extract::rejection::JsonRejection;
use axum::Json;
use fusion_api::answer_sheet::RecognizeAnswerSheetApiEnvelope;
use fusion_api::service::AnswerSheetApiService;

use crate::error::HttpError;
use crate::server::reqsp::{HealthResponse, RecognizeAnswerSheetHttpRequest};

pub async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service: "vision-service".to_string(),
    })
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
