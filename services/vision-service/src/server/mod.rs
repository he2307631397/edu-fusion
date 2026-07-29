pub mod handlers;
pub mod reqsp;

use async_trait::async_trait;
use axum::routing::{get, post};
use axum::Router;
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;
#[cfg(feature = "franken-ocr")]
use fusion_core::{ImageSize, Region};
use omr_engine::{pdf_render::PdfRenderOptions, GrayImageBuffer};
use std::path::PathBuf;
#[cfg(feature = "franken-ocr")]
use std::sync::mpsc;
use std::time::Duration;
use tokio::net::TcpListener;

use crate::config::{RegionRecognitionConfig, ServiceConfig};
use crate::cos::ProcessCosObjectStore;
use crate::ocr_model_admin::{handlers as ocr_model_admin_handlers, OcrModelAdminState};
pub use crate::ocr_model_admin::{
    ADMIN_OCR_MODEL_DOWNLOAD_JOB_PATH, ADMIN_OCR_MODEL_DOWNLOAD_PATH, ADMIN_OCR_MODEL_PATH,
};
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
pub const READYZ_PATH: &str = "/readyz";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessState {
    status: ReadinessStatus,
    message: Option<String>,
    ocr: Option<OcrReadinessStatus>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrReadinessStatus {
    pub enabled: bool,
    pub backend: &'static str,
    pub warmup: &'static str,
    pub model_loaded: bool,
}

impl OcrReadinessStatus {
    pub fn franken_ready() -> Self {
        Self {
            enabled: true,
            backend: "franken",
            warmup: "succeeded",
            model_loaded: true,
        }
    }

    pub fn franken_warming() -> Self {
        Self {
            enabled: true,
            backend: "franken",
            warmup: "warming",
            model_loaded: false,
        }
    }

    pub fn franken_warmup_disabled() -> Self {
        Self {
            enabled: true,
            backend: "franken",
            warmup: "disabled",
            model_loaded: false,
        }
    }

    pub fn disabled() -> Self {
        Self {
            enabled: false,
            backend: "none",
            warmup: "not_applicable",
            model_loaded: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadinessStatus {
    Ready,
    Warming,
}

impl ReadinessState {
    pub fn ready() -> Self {
        Self {
            status: ReadinessStatus::Ready,
            message: None,
            ocr: Some(OcrReadinessStatus::disabled()),
        }
    }

    pub fn warming(message: impl Into<String>) -> Self {
        Self {
            status: ReadinessStatus::Warming,
            message: Some(message.into()),
            ocr: Some(OcrReadinessStatus::franken_warming()),
        }
    }

    pub fn with_ocr(mut self, ocr: OcrReadinessStatus) -> Self {
        self.ocr = Some(ocr);
        self
    }

    pub fn status(&self) -> &ReadinessStatus {
        &self.status
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn ocr_status(&self) -> Option<&OcrReadinessStatus> {
        self.ocr.as_ref()
    }
}

#[derive(Clone)]
pub struct AppState<S, OCR, OMR>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    pub region_service: RegionRecognitionService<S, OCR, OMR>,
    pub readiness: ReadinessState,
    pub ocr_model_admin: OcrModelAdminState,
}

pub fn build_router() -> Router {
    build_router_with_region_recognition(default_region_recognition_service())
}

pub fn build_router_from_config(config: ServiceConfig) -> Result<Router, String> {
    tracing::info!(
        region_recognition_enabled = config.region_recognition.enabled,
        ocr_warmup_on_startup = config.region_recognition.ocr_warmup_on_startup,
        "building vision-service router"
    );
    let ocr_model_admin = OcrModelAdminState::new(config.models.ocr.to_download_config());
    let (region_service, readiness) = configured_region_recognition_service(config)?;
    let router = build_router_with_region_recognition_readiness_and_ocr_admin(
        region_service,
        readiness,
        ocr_model_admin,
    );
    tracing::info!("vision-service router ready");
    Ok(router)
}

#[cfg(feature = "franken-ocr")]
fn ocr_readiness_status_from_config(config: &ServiceConfig) -> OcrReadinessStatus {
    if !config.region_recognition.enabled {
        return OcrReadinessStatus::disabled();
    }

    if config.region_recognition.ocr_warmup_on_startup {
        OcrReadinessStatus::franken_ready()
    } else {
        OcrReadinessStatus::franken_warmup_disabled()
    }
}

pub fn build_router_with_region_recognition<S, OCR, OMR>(
    service: RegionRecognitionService<S, OCR, OMR>,
) -> Router
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    build_router_with_region_recognition_and_readiness(service, ReadinessState::ready())
}

pub fn build_router_with_region_recognition_and_readiness<S, OCR, OMR>(
    service: RegionRecognitionService<S, OCR, OMR>,
    readiness: ReadinessState,
) -> Router
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    build_router_with_region_recognition_readiness_and_ocr_admin(
        service,
        readiness,
        OcrModelAdminState::new(Default::default()),
    )
}

fn build_router_with_region_recognition_readiness_and_ocr_admin<S, OCR, OMR>(
    service: RegionRecognitionService<S, OCR, OMR>,
    readiness: ReadinessState,
    ocr_model_admin: OcrModelAdminState,
) -> Router
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    let state = AppState {
        region_service: service,
        readiness,
        ocr_model_admin,
    };

    Router::new()
        .route("/healthz", get(handlers::healthz))
        .route(READYZ_PATH, get(handlers::readyz::<S, OCR, OMR>))
        .route(
            ADMIN_OCR_MODEL_PATH,
            get(ocr_model_admin_handlers::get_ocr_model_admin::<S, OCR, OMR>),
        )
        .route(
            ADMIN_OCR_MODEL_DOWNLOAD_PATH,
            post(ocr_model_admin_handlers::start_ocr_model_download::<S, OCR, OMR>),
        )
        .route(
            ADMIN_OCR_MODEL_DOWNLOAD_JOB_PATH,
            get(ocr_model_admin_handlers::get_ocr_model_download_job::<S, OCR, OMR>),
        )
        .route(
            RECOGNIZE_ANSWER_SHEET_PATH,
            post(handlers::recognize_answer_sheet),
        )
        .route(
            RECOGNIZE_ANSWER_SHEET_REGIONS_PATH,
            post(handlers::recognize_answer_sheet_regions::<S, OCR, OMR>),
        )
        .with_state(state)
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
    (
        RegionRecognitionService<
            ConfiguredRegionObjectStore,
            ConfiguredRegionOcrRecognizer,
            PixelOmrRecognizer,
        >,
        ReadinessState,
    ),
    String,
> {
    tracing::info!(
        enabled = config.region_recognition.enabled,
        "configuring region recognition service"
    );
    let registry = if let Some(path) = &config.region_recognition.rule_registry_path {
        tracing::info!("loading region rule registry from configured file");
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
        tracing::info!("using empty region rule registry");
        RegionRuleRegistry::empty()
    };
    if config.region_recognition.enabled && !config.cos.enabled {
        return Err("cos.enabled must be true when region_recognition.enabled = true".to_string());
    }

    let (ocr, ocr_readiness, readiness_message) = configured_region_ocr_recognizer(&config)?;
    let readiness = if let Some(message) = readiness_message {
        ReadinessState::warming(message)
    } else {
        ReadinessState::ready().with_ocr(ocr_readiness)
    };

    let store = if config.region_recognition.enabled {
        tracing::info!("configuring COS object store for region recognition");
        ConfiguredRegionObjectStore::Process {
            store: ProcessCosObjectStore::from_process_env(config.cos.clone())
                .map_err(|error| error.to_string())?,
            temp_dir: config.region_recognition.temp_dir.clone(),
            max_source_image_bytes: config.region_recognition.max_source_image_bytes_in_memory,
        }
    } else {
        ConfiguredRegionObjectStore::Disabled
    };

    tracing::info!("region recognition service configured");
    Ok((
        RegionRecognitionService::new(
            store,
            registry,
            ocr,
            PixelOmrRecognizer,
            region_recognition_options_from_config(&config.region_recognition),
        ),
        readiness,
    ))
}

#[cfg(not(feature = "franken-ocr"))]
fn configured_region_ocr_recognizer(
    config: &ServiceConfig,
) -> Result<
    (
        ConfiguredRegionOcrRecognizer,
        OcrReadinessStatus,
        Option<String>,
    ),
    String,
> {
    if config.region_recognition.enabled {
        tracing::warn!(
            "region recognition enabled without Franken OCR; OMR regions will work and OCR regions will fail with an explicit unavailable-backend error"
        );
    }
    Ok((
        ConfiguredRegionOcrRecognizer::default(),
        OcrReadinessStatus::disabled(),
        None,
    ))
}

#[cfg(feature = "franken-ocr")]
fn configured_region_ocr_recognizer(
    config: &ServiceConfig,
) -> Result<
    (
        ConfiguredRegionOcrRecognizer,
        OcrReadinessStatus,
        Option<String>,
    ),
    String,
> {
    if !config.region_recognition.enabled {
        tracing::info!("region recognition disabled; OCR recognizer is disabled");
        return Ok((
            ConfiguredRegionOcrRecognizer::default(),
            OcrReadinessStatus::disabled(),
            None,
        ));
    }

    tracing::info!(
        warmup_on_startup = config.region_recognition.ocr_warmup_on_startup,
        warmup_timeout_ms = config.region_recognition.ocr_warmup_timeout_ms,
        region_timeout_ms = config.region_recognition.ocr_region_timeout_ms,
        "configuring local Franken OCR backend"
    );
    let mut deployment = config.models.ocr.to_franken_deployment_config();
    deployment.use_platform_defaults = false;
    deployment.use_upstream_cache_fallback = false;
    let mut franken = ocr_runtime::FrankenOcrConfig::registry_default_model();
    franken.registry = deployment.into_registry_config();
    let region_timeout = Duration::from_millis(config.region_recognition.ocr_region_timeout_ms);
    let warmup_timeout = Duration::from_millis(config.region_recognition.ocr_warmup_timeout_ms);
    tracing::info!("loading local Franken OCR model");
    match ocr_runtime::FrankenOcrBackend::new(franken) {
        Ok(backend) => {
            tracing::info!("local Franken OCR model loaded");
            let backend = if config.region_recognition.ocr_warmup_on_startup {
                warm_up_franken_ocr_backend(backend, warmup_timeout).map_err(|error| {
                    format!("failed to configure local Franken OCR model: {error}")
                })?
            } else {
                tracing::info!("local Franken OCR startup warmup disabled");
                backend
            };
            tracing::info!("local Franken OCR recognizer ready");
            Ok((
                ConfiguredRegionOcrRecognizer::new_with_timeout(backend, region_timeout),
                ocr_readiness_status_from_config(config),
                None,
            ))
        }
        Err(error) => {
            let message = format!("failed to configure local Franken OCR model: {error}");
            if is_missing_local_ocr_model_error(&message) {
                tracing::warn!(
                    error = %message,
                    "local Franken OCR model missing; starting service so admin download can bootstrap the model"
                );
                return Ok((
                    ConfiguredRegionOcrRecognizer::default(),
                    OcrReadinessStatus::franken_warming(),
                    Some(message),
                ));
            }
            Err(message)
        }
    }
}

#[cfg(feature = "franken-ocr")]
fn is_missing_local_ocr_model_error(message: &str) -> bool {
    message.contains("OCR model") && message.contains("missing")
}

#[cfg(feature = "franken-ocr")]
fn warm_up_franken_ocr_backend(
    backend: ocr_runtime::FrankenOcrBackend,
    timeout: Duration,
) -> fusion_core::FusionResult<ocr_runtime::FrankenOcrBackend> {
    tracing::info!(
        timeout_ms = timeout.as_millis(),
        "starting local Franken OCR startup warmup"
    );
    let (sender, receiver) = mpsc::channel();
    std::thread::Builder::new()
        .name("franken-ocr-startup-warmup".to_string())
        .spawn(move || {
            let result = run_franken_ocr_warmup(&backend);
            let _ = sender.send((backend, result));
        })
        .map_err(|error| {
            fusion_core::FusionError::recognition_failed(format!(
                "failed to start Franken OCR warmup worker: {error}"
            ))
        })?;

    match receiver.recv_timeout(timeout) {
        Ok((backend, Ok(()))) => {
            tracing::info!("local Franken OCR startup warmup succeeded");
            Ok(backend)
        }
        Ok((_backend, Err(error))) => {
            tracing::error!(error = %error.message(), "local Franken OCR startup warmup failed");
            Err(fusion_core::FusionError::recognition_failed(format!(
                "Franken OCR startup warmup failed: {}",
                error.message()
            )))
        }
        Err(mpsc::RecvTimeoutError::Timeout) => {
            tracing::error!(
                timeout_ms = timeout.as_millis(),
                "local Franken OCR startup warmup timed out"
            );
            Err(fusion_core::FusionError::recognition_failed(format!(
                "Franken OCR startup warmup timed out after {} ms",
                timeout.as_millis()
            )))
        }
        Err(mpsc::RecvTimeoutError::Disconnected) => {
            tracing::error!("local Franken OCR startup warmup worker exited without reporting");
            Err(fusion_core::FusionError::recognition_failed(
                "Franken OCR startup warmup worker exited without reporting a result",
            ))
        }
    }
}

#[cfg(feature = "franken-ocr")]
fn run_franken_ocr_warmup(
    backend: &ocr_runtime::FrankenOcrBackend,
) -> fusion_core::FusionResult<()> {
    let width = 64;
    let height = 24;
    let mut pixels = vec![255u8; width * height];
    for y in 8..16 {
        for x in 8..56 {
            if x % 3 != 0 {
                pixels[y * width + x] = 0;
            }
        }
    }
    let request = ocr_runtime::OcrRequest {
        image: ocr_runtime::OcrImage {
            image_id: "startup-warmup".to_string(),
            size: ImageSize {
                width: width as u32,
                height: height as u32,
            },
            pixels,
        },
        regions: vec![ocr_runtime::OcrRegion {
            region_id: "startup-warmup-region".to_string(),
            label: "Startup warmup".to_string(),
            kind: ocr_runtime::OcrRegionKind::Other,
            rect: Region {
                x: 0.0,
                y: 0.0,
                width: width as f32,
                height: height as f32,
            },
            expected_language: None,
            metadata: std::collections::BTreeMap::new(),
        }],
        options: ocr_runtime::OcrOptions::default(),
        source_image: None,
    };
    ocr_runtime::OcrRuntime::new()
        .recognize(backend, request)
        .map(|_| ())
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
        max_concurrent_regions_per_sheet: config.max_concurrent_regions_per_sheet,
        allow_request_rules: config.allow_request_rules,
        prefer_request_rules: config.prefer_request_rules,
        pdf_render: PdfRenderOptions {
            page_number: config.pdf_page_number,
            dpi: config.pdf_dpi,
        },
        ocr_region_timeout: Duration::from_millis(config.ocr_region_timeout_ms),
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
    let bytes = store
        .get_object(key)
        .await
        .map_err(|error| error.to_string())?;
    let len = bytes.len();
    if len > max_source_image_bytes {
        return Err(format!(
            "{SOURCE_IMAGE_TOO_LARGE_STORE_ERROR_PREFIX} source image is {len} bytes, limit is {max_source_image_bytes}"
        ));
    }
    Ok(bytes)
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
    let listen = config.http.listen;
    let router = build_router_from_config(config).map_err(std::io::Error::other)?;
    tracing::info!(listen = %listen, "binding vision-service HTTP listener");
    let listener = TcpListener::bind(listen).await?;
    tracing::info!(listen = %listen, "vision-service listening");
    axum::serve(listener, router).await
}
