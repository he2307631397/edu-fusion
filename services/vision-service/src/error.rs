use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("{message}")]
    BadRequest { message: String },
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HttpErrorResponse {
    pub error: HttpErrorBody,
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HttpErrorBody {
    pub code: &'static str,
    pub message: String,
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        match self {
            HttpError::BadRequest { message } => (
                StatusCode::BAD_REQUEST,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "bad_request",
                        message,
                    },
                }),
            )
                .into_response(),
        }
    }
}
