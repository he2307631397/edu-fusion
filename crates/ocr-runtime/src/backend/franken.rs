use crate::{
    FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus,
    OcrRequest, OcrTextResult,
};
use fusion_core::{FusionError, FusionResult};
use std::path::{Path, PathBuf};

use super::OcrBackend;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelSource {
    ExplicitPath(PathBuf),
    Environment,
    RegistryModel { model_id: String, quant: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenOcrConfig {
    pub model_source: FrankenModelSource,
    pub backend_id: String,
    pub registry: FrankenModelRegistryConfig,
}

impl FrankenOcrConfig {
    pub fn explicit_model(path: impl Into<PathBuf>) -> Self {
        Self {
            model_source: FrankenModelSource::ExplicitPath(path.into()),
            backend_id: "franken-ocr".to_string(),
            registry: FrankenModelRegistryConfig::default(),
        }
    }

    pub fn from_environment() -> FusionResult<Self> {
        let config = Self {
            model_source: FrankenModelSource::Environment,
            backend_id: "franken-ocr".to_string(),
            registry: FrankenModelRegistryConfig::default(),
        };
        config.resolve_model()?;
        Ok(config)
    }

    pub fn registry_default_model() -> Self {
        Self {
            model_source: FrankenModelSource::RegistryModel {
                model_id: "unlimited-ocr".to_string(),
                quant: "int8".to_string(),
            },
            backend_id: "franken-ocr".to_string(),
            registry: FrankenModelRegistryConfig::default(),
        }
    }

    fn environment_model_path() -> FusionResult<PathBuf> {
        std::env::var_os("FOCR_MODEL_PATH")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| FusionError::invalid_input("FOCR_MODEL_PATH is not set"))
    }

    fn resolve_model(&self) -> FusionResult<FrankenModelFile> {
        let registry = FrankenModelRegistry::new(self.registry.clone());
        match &self.model_source {
            FrankenModelSource::ExplicitPath(path) => registry.resolve_explicit_model(path),
            FrankenModelSource::Environment => {
                registry.resolve_explicit_model(Self::environment_model_path()?)
            }
            FrankenModelSource::RegistryModel { model_id, quant } => {
                resolve_model_status(registry.status(model_id, quant))
            }
        }
    }
}

fn resolve_model_status(status: FrankenModelStatus) -> FusionResult<FrankenModelFile> {
    match status {
        FrankenModelStatus::Ready(model_file) => Ok(model_file),
        FrankenModelStatus::Missing {
            model_id,
            quant,
            searched_roots,
        } => Err(FusionError::invalid_input(format!(
            "OCR model {model_id}/{quant} is missing from registry roots: {}",
            searched_roots
                .iter()
                .map(|root| root.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
        FrankenModelStatus::Invalid { path, reason } => Err(FusionError::invalid_input(format!(
            "OCR model file is invalid: {} ({reason})",
            path.display()
        ))),
    }
}

#[derive(Debug, Clone)]
pub struct FrankenOcrBackend {
    config: FrankenOcrConfig,
    model_file: FrankenModelFile,
}

impl FrankenOcrBackend {
    pub fn new(config: FrankenOcrConfig) -> FusionResult<Self> {
        let model_file = config.resolve_model()?;
        Ok(Self { config, model_file })
    }

    pub fn config(&self) -> &FrankenOcrConfig {
        &self.config
    }

    pub fn model_file(&self) -> &FrankenModelFile {
        &self.model_file
    }

    pub fn resolved_model_path(&self) -> &Path {
        &self.model_file.path
    }
}

impl OcrBackend for FrankenOcrBackend {
    fn backend_id(&self) -> &str {
        &self.config.backend_id
    }

    fn recognize_text(&self, _request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Err(FusionError::invalid_input(
            "franken OCR engine construction is not enabled in this configuration-only adapter",
        ))
    }
}
