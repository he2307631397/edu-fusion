use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("{message}")]
    BadRequest { message: String },
    #[error("{message}")]
    Conflict { message: String },
    #[error("{message}")]
    NotFound { message: String },
    #[error("{message}")]
    ServiceUnavailable { message: String },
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
            HttpError::Conflict { message } => (
                StatusCode::CONFLICT,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "conflict",
                        message,
                    },
                }),
            )
                .into_response(),
            HttpError::NotFound { message } => (
                StatusCode::NOT_FOUND,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "not_found",
                        message,
                    },
                }),
            )
                .into_response(),
            HttpError::ServiceUnavailable { message } => (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "service_unavailable",
                        message,
                    },
                }),
            )
                .into_response(),
        }
    }
}
