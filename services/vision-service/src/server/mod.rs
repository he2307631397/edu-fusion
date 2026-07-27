pub mod handlers;
pub mod reqsp;

use async_trait::async_trait;
use axum::routing::{get, post};
use axum::Router;
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;
use omr_engine::{pdf_render::PdfRenderOptions, GrayImageBuffer};
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use tokio::net::TcpListener;

use crate::config::{RegionRecognitionConfig, ServiceConfig};
use crate::cos::ProcessCosObjectStore;
#[cfg(feature = "franken-ocr")]
use crate::recognizers::FrankenRegionOcrRecognizer as ConfiguredRegionOcrRecognizer;
use crate::recognizers::PixelOmrRecognizer;
#[cfg(not(feature = "franken-ocr"))]
use crate::recognizers::RuntimeOcrRecognizer as ConfiguredRegionOcrRecognizer;
use crate::region_api::{OmrLayoutRule, RegionBatchLimits};
use crate::region_recognition::{
    OcrRecognitionOutput, OmrRecognitionOutput, RegionObjectStore, RegionOcrRecognizer,
    RegionOmrRecognizer, RegionRecognitionOptions, RegionRecognitionService,
    SOURCE_IMAGE_TOO_LARGE_STORE_ERROR_PREFIX,
};
use crate::region_rules::RegionRuleRegistry;

pub const RECOGNIZE_ANSWER_SHEET_REGIONS_PATH: &str = "/v1/answer-sheet-regions:recognize";

pub fn build_router() -> Router {
    build_router_with_region_recognition(default_region_recognition_service())
}

pub fn build_router_from_config(config: ServiceConfig) -> Result<Router, String> {
    Ok(build_router_with_region_recognition(
        configured_region_recognition_service(config)?,
    ))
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
    ConfiguredRegionObjectStore,
    DisabledRegionOcrRecognizer,
    DisabledRegionOmrRecognizer,
> {
    RegionRecognitionService::new(
        ConfiguredRegionObjectStore::Disabled,
        RegionRuleRegistry::empty(),
        DisabledRegionOcrRecognizer,
        DisabledRegionOmrRecognizer,
        RegionRecognitionOptions {
            archive_prefix: "vision/region-archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            ..RegionRecognitionOptions::default()
        },
    )
}

fn configured_region_recognition_service(
    config: ServiceConfig,
) -> Result<
    RegionRecognitionService<
        ConfiguredRegionObjectStore,
        ConfiguredRegionOcrRecognizer,
        PixelOmrRecognizer,
    >,
    String,
> {
    let registry = if let Some(path) = &config.region_recognition.rule_registry_path {
        let text = std::fs::read_to_string(path).map_err(|error| {
            format!(
                "failed to read region rule registry {}: {error}",
                path.display()
            )
        })?;
        RegionRuleRegistry::from_toml_str(&text).map_err(|error| {
            format!(
                "failed to parse region rule registry {}: {error}",
                path.display()
            )
        })?
    } else {
        RegionRuleRegistry::empty()
    };
    if config.region_recognition.enabled && !config.cos.enabled {
        return Err("cos.enabled must be true when region_recognition.enabled = true".to_string());
    }

    let ocr = configured_region_ocr_recognizer(&config)?;

    let store = if config.region_recognition.enabled {
        ConfiguredRegionObjectStore::Process {
            store: ProcessCosObjectStore::from_process_env(config.cos.clone())
                .map_err(|error| error.to_string())?,
            temp_dir: config.region_recognition.temp_dir.clone(),
            max_source_image_bytes: config.region_recognition.max_source_image_bytes_in_memory,
        }
    } else {
        ConfiguredRegionObjectStore::Disabled
    };

    Ok(RegionRecognitionService::new(
        store,
        registry,
        ocr,
        PixelOmrRecognizer,
        region_recognition_options_from_config(&config.region_recognition),
    ))
}

#[cfg(not(feature = "franken-ocr"))]
fn configured_region_ocr_recognizer(
    config: &ServiceConfig,
) -> Result<ConfiguredRegionOcrRecognizer, String> {
    if config.region_recognition.enabled {
        return Err(
            "vision-service was built without franken-ocr; rebuild with --features franken-ocr for region OCR".to_string(),
        );
    }
    Ok(ConfiguredRegionOcrRecognizer::default())
}

#[cfg(feature = "franken-ocr")]
fn configured_region_ocr_recognizer(
    config: &ServiceConfig,
) -> Result<ConfiguredRegionOcrRecognizer, String> {
    if !config.region_recognition.enabled {
        return Ok(ConfiguredRegionOcrRecognizer::default());
    }

    let mut deployment = config.models.ocr.to_franken_deployment_config();
    deployment.use_platform_defaults = false;
    deployment.use_upstream_cache_fallback = false;
    let mut franken = ocr_runtime::FrankenOcrConfig::registry_default_model();
    franken.registry = deployment.into_registry_config();
    ocr_runtime::FrankenOcrBackend::new(franken)
        .map(ConfiguredRegionOcrRecognizer::new)
        .map_err(|error| format!("failed to configure local Franken OCR model: {error}"))
}

fn region_recognition_options_from_config(
    config: &RegionRecognitionConfig,
) -> RegionRecognitionOptions {
    RegionRecognitionOptions {
        archive_prefix: config.archive_prefix.clone(),
        limits: RegionBatchLimits {
            max_sheets_per_request: config.max_sheets_per_request,
            max_regions_per_sheet: config.max_regions_per_sheet,
        },
        max_source_image_bytes_in_memory: config.max_source_image_bytes_in_memory,
        max_batch_bytes_in_memory: config.max_batch_bytes_in_memory,
        max_concurrent_sheets: config.max_concurrent_sheets,
        allow_request_rules: config.allow_request_rules,
        prefer_request_rules: config.prefer_request_rules,
        pdf_render: PdfRenderOptions {
            page_number: config.pdf_page_number,
            dpi: config.pdf_dpi,
        },
    }
}

#[derive(Clone)]
struct DisabledRegionObjectStore;

#[derive(Clone)]
enum ConfiguredRegionObjectStore {
    Disabled,
    Process {
        store: ProcessCosObjectStore,
        temp_dir: PathBuf,
        max_source_image_bytes: usize,
    },
}

#[async_trait]
impl RegionObjectStore for ConfiguredRegionObjectStore {
    async fn get_object_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        match self {
            Self::Disabled => DisabledRegionObjectStore.get_object_bytes(key).await,
            Self::Process {
                store,
                temp_dir,
                max_source_image_bytes,
            } => {
                get_process_object_bytes_limited(store, temp_dir, *max_source_image_bytes, key)
                    .await
            }
        }
    }

    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        match self {
            Self::Disabled => DisabledRegionObjectStore.put_object(key, bytes).await,
            Self::Process { store, .. } => store
                .put_object(key, bytes)
                .await
                .map_err(|error| error.to_string()),
        }
    }
}

async fn get_process_object_bytes_limited(
    store: &ProcessCosObjectStore,
    temp_dir: &std::path::Path,
    max_source_image_bytes: usize,
    key: &str,
) -> Result<Vec<u8>, String> {
    std::fs::create_dir_all(temp_dir).map_err(|error| {
        format!(
            "failed to create region recognition temp dir {}: {error}",
            temp_dir.display()
        )
    })?;
    let path = temp_dir.join(format!("source-{}.bin", unique_temp_suffix()));
    let result = async {
        store
            .get_object_to_file(key, &path)
            .await
            .map_err(|error| error.to_string())?;
        let len = std::fs::metadata(&path)
            .map_err(|error| format!("failed to stat downloaded COS object: {error}"))?
            .len() as usize;
        if len > max_source_image_bytes {
            return Err(format!(
                "{SOURCE_IMAGE_TOO_LARGE_STORE_ERROR_PREFIX} source image is {len} bytes, limit is {max_source_image_bytes}"
            ));
        }
        std::fs::read(&path)
            .map_err(|error| format!("failed to read downloaded COS object: {error}"))
    }
    .await;
    let _ = std::fs::remove_file(&path);
    result
}

fn unique_temp_suffix() -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or_default();
    format!("{}-{nanos}", std::process::id())
}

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

pub async fn run_server(config: ServiceConfig) -> std::io::Result<()> {
    let listener = TcpListener::bind(config.http.listen).await?;
    let router = build_router_from_config(config).map_err(std::io::Error::other)?;
    axum::serve(listener, router).await
}
