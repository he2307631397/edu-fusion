pub mod handlers;
pub mod reqsp;

use async_trait::async_trait;
use axum::routing::{get, post};
use axum::Router;
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;
use omr_engine::GrayImageBuffer;
use tokio::net::TcpListener;

use crate::config::HttpConfig;
use crate::region_api::{OmrLayoutRule, RegionBatchLimits};
use crate::region_recognition::{
    OcrRecognitionOutput, OmrRecognitionOutput, RegionObjectStore, RegionOcrRecognizer,
    RegionOmrRecognizer, RegionRecognitionOptions, RegionRecognitionService,
};
use crate::region_rules::RegionRuleRegistry;

pub const RECOGNIZE_ANSWER_SHEET_REGIONS_PATH: &str = "/v1/answer-sheet-regions:recognize";

pub fn build_router() -> Router {
    build_router_with_region_recognition(default_region_recognition_service())
}

pub fn build_router_with_region_recognition<S, OCR, OMR>(
    service: RegionRecognitionService<S, OCR, OMR>,
) -> Router
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    Router::new()
        .route("/healthz", get(handlers::healthz))
        .route(
            RECOGNIZE_ANSWER_SHEET_PATH,
            post(handlers::recognize_answer_sheet),
        )
        .route(
            RECOGNIZE_ANSWER_SHEET_REGIONS_PATH,
            post(handlers::recognize_answer_sheet_regions::<S, OCR, OMR>),
        )
        .with_state(service)
}

fn default_region_recognition_service() -> RegionRecognitionService<
    DisabledRegionObjectStore,
    DisabledRegionOcrRecognizer,
    DisabledRegionOmrRecognizer,
> {
    RegionRecognitionService::new(
        DisabledRegionObjectStore,
        RegionRuleRegistry::empty(),
        DisabledRegionOcrRecognizer,
        DisabledRegionOmrRecognizer,
        RegionRecognitionOptions {
            archive_prefix: "vision/region-archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
        },
    )
}

#[derive(Clone)]
struct DisabledRegionObjectStore;

#[async_trait]
impl RegionObjectStore for DisabledRegionObjectStore {
    async fn get_object_bytes(&self, _key: &str) -> Result<Vec<u8>, String> {
        Err("COS object store is not configured for the default router".to_string())
    }

    async fn put_object(&self, _key: &str, _bytes: &[u8]) -> Result<(), String> {
        Err("COS object store is not configured for the default router".to_string())
    }
}

#[derive(Clone)]
struct DisabledRegionOcrRecognizer;

#[async_trait]
impl RegionOcrRecognizer for DisabledRegionOcrRecognizer {
    async fn recognize_ocr(
        &self,
        _region_id: &str,
        _profile: Option<&str>,
        _crop: &GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String> {
        Err("OCR recognizer is not configured for the default router".to_string())
    }
}

#[derive(Clone)]
struct DisabledRegionOmrRecognizer;

#[async_trait]
impl RegionOmrRecognizer for DisabledRegionOmrRecognizer {
    async fn recognize_omr(
        &self,
        _region_id: &str,
        _layout: &OmrLayoutRule,
        _crop: &GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String> {
        Err("OMR recognizer is not configured for the default router".to_string())
    }
}

pub async fn run_server(config: HttpConfig) -> std::io::Result<()> {
    let listener = TcpListener::bind(config.listen).await?;
    axum::serve(listener, build_router()).await
}
