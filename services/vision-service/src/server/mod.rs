pub mod handlers;
pub mod reqsp;

use axum::routing::{get, post};
use axum::Router;
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;
use tokio::net::TcpListener;

use crate::config::HttpConfig;

pub fn build_router() -> Router {
    Router::new()
        .route("/healthz", get(handlers::healthz))
        .route(
            RECOGNIZE_ANSWER_SHEET_PATH,
            post(handlers::recognize_answer_sheet),
        )
}

pub async fn run_server(config: HttpConfig) -> std::io::Result<()> {
    let listener = TcpListener::bind(config.listen).await?;
    axum::serve(listener, build_router()).await
}
