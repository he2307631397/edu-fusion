use fusion_core::{FusionError, FusionResult};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelRegistryConfig {
    pub roots: Vec<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}

impl Default for FrankenModelRegistryConfig {
    fn default() -> Self {
        Self {
            roots: default_model_roots(),
            manifest_path: None,
            require_sha256: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelFile {
    pub model_id: String,
    pub quant: String,
    pub path: PathBuf,
    pub filename: String,
    pub expected_sha256: Option<String>,
    pub expected_size_bytes: Option<u64>,
    pub license_notice: Option<String>,
    pub verification: FrankenModelVerification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelVerification {
    VerifiedSha256,
    VerifiedSizeOnly,
    PresentUnchecked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelStatus {
    Ready(FrankenModelFile),
    Missing {
        model_id: String,
        quant: String,
        searched_roots: Vec<PathBuf>,
    },
    Invalid {
        path: PathBuf,
        reason: String,
    },
}

#[derive(Debug, Clone)]
pub struct FrankenModelRegistry {
    config: FrankenModelRegistryConfig,
}

impl FrankenModelRegistry {
    pub fn new(config: FrankenModelRegistryConfig) -> Self {
        Self { config }
    }

    pub fn status(&self, model_id: &str, quant: &str) -> FrankenModelStatus {
        let filename = default_filename(model_id, quant);
        for root in &self.config.roots {
            let path = root.join(&filename);
            if path.exists() {
                return FrankenModelStatus::Ready(model_file(model_id, quant, path));
            }
        }
        FrankenModelStatus::Missing {
            model_id: model_id.to_string(),
            quant: quant.to_string(),
            searched_roots: self.config.roots.clone(),
        }
    }

    pub fn resolve_explicit_model(&self, path: impl AsRef<Path>) -> FusionResult<FrankenModelFile> {
        let path = path.as_ref();
        if !path.exists() {
            return Err(FusionError::invalid_input(format!(
                "OCR model file does not exist: {}",
                path.display()
            )));
        }
        Ok(model_file("explicit", "unknown", path.to_path_buf()))
    }
}

fn model_file(model_id: &str, quant: &str, path: PathBuf) -> FrankenModelFile {
    FrankenModelFile {
        model_id: model_id.to_string(),
        quant: quant.to_string(),
        filename: path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_string(),
        path,
        expected_sha256: None,
        expected_size_bytes: None,
        license_notice: None,
        verification: FrankenModelVerification::PresentUnchecked,
    }
}

fn default_filename(model_id: &str, quant: &str) -> String {
    if model_id == "unlimited-ocr" && quant == "int8" {
        "unlimited-ocr.v0.7.0.int8.focrq".to_string()
    } else {
        format!("{model_id}.{quant}.focrq")
    }
}

fn default_model_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(value) = std::env::var_os("EDUFUSION_OCR_MODEL_DIR") {
        roots.extend(std::env::split_paths(&value));
    }
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(
            PathBuf::from(home)
                .join(".cache")
                .join("franken_ocr")
                .join("models"),
        );
    }
    roots
}
