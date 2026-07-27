use fusion_core::{FusionError, FusionResult};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelRegistryConfig {
    pub roots: Vec<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}

impl Default for FrankenModelRegistryConfig {
    fn default() -> Self {
        FrankenModelDeploymentConfig::default().into_registry_config()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelDeploymentConfig {
    pub explicit_roots: Vec<PathBuf>,
    pub env_model_dirs: Option<Vec<PathBuf>>,
    pub bundle_root: Option<PathBuf>,
    pub platform_default_root: Option<PathBuf>,
    pub upstream_cache_root: Option<PathBuf>,
    pub use_platform_defaults: bool,
    pub use_upstream_cache_fallback: bool,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}

impl Default for FrankenModelDeploymentConfig {
    fn default() -> Self {
        Self {
            explicit_roots: Vec::new(),
            env_model_dirs: env_model_dirs(),
            bundle_root: None,
            platform_default_root: platform_default_model_root(),
            upstream_cache_root: franken_ocr::dist::cache_models_dir().ok(),
            use_platform_defaults: true,
            use_upstream_cache_fallback: true,
            manifest_path: None,
            require_sha256: false,
        }
    }
}

impl FrankenModelDeploymentConfig {
    pub fn into_registry_config(self) -> FrankenModelRegistryConfig {
        let mut roots = Vec::new();
        push_unique_roots(&mut roots, self.explicit_roots);
        if let Some(env_roots) = self.env_model_dirs {
            push_unique_roots(&mut roots, env_roots);
        }
        if let Some(bundle_root) = self.bundle_root {
            push_unique_root(&mut roots, bundle_root.join("models").join("ocr"));
        }
        if self.use_platform_defaults {
            if let Some(platform_root) = self.platform_default_root {
                push_unique_root(&mut roots, platform_root);
            }
        }
        if self.use_upstream_cache_fallback {
            if let Some(upstream_cache_root) = self.upstream_cache_root {
                push_unique_root(&mut roots, upstream_cache_root);
            }
        }
        FrankenModelRegistryConfig {
            roots,
            manifest_path: self.manifest_path,
            require_sha256: self.require_sha256,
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

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelDownloadSpec {
    pub model: Option<String>,
    pub quant: String,
    pub store_dir: PathBuf,
}

pub type FrankenModelDownloadProgress = franken_ocr::dist::PullProgressEvent;

pub fn pull_franken_model_to_dir(
    spec: FrankenModelDownloadSpec,
    progress: impl FnMut(FrankenModelDownloadProgress),
) -> Result<franken_ocr::dist::PullOutcome, franken_ocr::error::FocrError> {
    franken_ocr::dist::pull_with_options(
        franken_ocr::dist::PullOptions {
            model: spec.model.as_deref(),
            quant: &spec.quant,
            manifest_source: franken_ocr::dist::DEFAULT_MANIFEST_SOURCE,
            quiet: true,
            models_dir: Some(spec.store_dir),
        },
        progress,
    )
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
        let manifest_entry = self.manifest_entry(model_id, quant);
        let filename = manifest_entry
            .as_ref()
            .map(|entry| entry.file.filename.clone())
            .unwrap_or_else(|| default_filename(model_id, quant));
        for root in &self.config.roots {
            let path = root.join(&filename);
            if path.exists() {
                return self.verify_model_file(model_id, quant, path, manifest_entry.as_ref());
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

    fn manifest_entry(&self, model_id: &str, quant: &str) -> Option<ManifestEntry> {
        if let Some(entry) = self.edufusion_manifest_entry(model_id, quant) {
            return Some(entry);
        }
        upstream_manifest_entry(model_id, quant)
    }

    fn edufusion_manifest_entry(&self, model_id: &str, quant: &str) -> Option<ManifestEntry> {
        let manifest_path = self.config.manifest_path.as_ref()?;
        let manifest = fs::read_to_string(manifest_path).ok()?;
        let manifest: FrankenModelManifest = serde_json::from_str(&manifest).ok()?;
        let model = manifest
            .models
            .into_iter()
            .find(|model| model.model == model_id)?;
        let file = model.quants.get(quant)?.focrq.clone();
        Some(ManifestEntry {
            file,
            license_notice: model.license_notice,
        })
    }

    fn verify_model_file(
        &self,
        model_id: &str,
        quant: &str,
        path: PathBuf,
        manifest_entry: Option<&ManifestEntry>,
    ) -> FrankenModelStatus {
        let Some(manifest_entry) = manifest_entry else {
            if self.config.require_sha256 {
                return FrankenModelStatus::Invalid {
                    path,
                    reason: "sha256 verification required but no manifest entry".to_string(),
                };
            }
            return FrankenModelStatus::Ready(model_file(model_id, quant, path));
        };

        let actual_size = match fs::metadata(&path) {
            Ok(metadata) => metadata.len(),
            Err(error) => {
                return FrankenModelStatus::Invalid {
                    path,
                    reason: format!("metadata error: {error}"),
                }
            }
        };
        if actual_size != manifest_entry.file.size {
            return FrankenModelStatus::Invalid {
                path,
                reason: "size mismatch".to_string(),
            };
        }

        if self.config.require_sha256 {
            let actual_sha256 = match sha256_file(&path) {
                Ok(value) => value,
                Err(error) => {
                    return FrankenModelStatus::Invalid {
                        path,
                        reason: format!("sha256 error: {error}"),
                    }
                }
            };
            if actual_sha256 != manifest_entry.file.sha256 {
                return FrankenModelStatus::Invalid {
                    path,
                    reason: "sha256 mismatch".to_string(),
                };
            }
            return FrankenModelStatus::Ready(FrankenModelFile {
                expected_sha256: Some(manifest_entry.file.sha256.clone()),
                expected_size_bytes: Some(manifest_entry.file.size),
                license_notice: manifest_entry.license_notice.clone(),
                verification: FrankenModelVerification::VerifiedSha256,
                ..model_file(model_id, quant, path)
            });
        }

        FrankenModelStatus::Ready(FrankenModelFile {
            expected_sha256: Some(manifest_entry.file.sha256.clone()),
            expected_size_bytes: Some(manifest_entry.file.size),
            license_notice: manifest_entry.license_notice.clone(),
            verification: FrankenModelVerification::VerifiedSizeOnly,
            ..model_file(model_id, quant, path)
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
struct FrankenModelManifest {
    models: Vec<ManifestModel>,
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestModel {
    model: String,
    license_notice: Option<String>,
    quants: std::collections::BTreeMap<String, ManifestQuant>,
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestQuant {
    focrq: ManifestFile,
}

#[derive(Debug, Clone, Deserialize)]
struct ManifestFile {
    filename: String,
    size: u64,
    sha256: String,
}

#[derive(Debug, Clone)]
struct ManifestEntry {
    file: ManifestFile,
    license_notice: Option<String>,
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

fn env_model_dirs() -> Option<Vec<PathBuf>> {
    std::env::var_os("EDUFUSION_OCR_MODEL_DIR")
        .filter(|value| !value.is_empty())
        .map(|value| std::env::split_paths(&value).collect())
}

fn push_unique_roots(roots: &mut Vec<PathBuf>, candidates: Vec<PathBuf>) {
    for candidate in candidates {
        push_unique_root(roots, candidate);
    }
}

fn push_unique_root(roots: &mut Vec<PathBuf>, candidate: PathBuf) {
    if !roots.iter().any(|root| root == &candidate) {
        roots.push(candidate);
    }
}

fn platform_default_model_root() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        Some(PathBuf::from("/var/lib/edufusion/models/ocr"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("EduFusion")
                .join("models")
                .join("ocr")
        })
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .map(|root| root.join("EduFusion").join("models").join("ocr"))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

fn upstream_manifest_entry(model_id: &str, quant: &str) -> Option<ManifestEntry> {
    let manifest = franken_ocr::dist::builtin_manifest().ok()?;
    if manifest.model == model_id {
        let file = manifest.quants.get(quant)?.focrq.clone();
        return Some(ManifestEntry {
            file: ManifestFile {
                filename: file.filename,
                size: file.size,
                sha256: file.sha256,
            },
            license_notice: Some(manifest.license_notice),
        });
    }

    let model = manifest.models.get(model_id)?;
    let file = model.quants.get(quant)?.focrq.clone();
    Some(ManifestEntry {
        file: ManifestFile {
            filename: file.filename,
            size: file.size,
            sha256: file.sha256,
        },
        license_notice: Some(model.license_notice.clone()),
    })
}

fn sha256_file(path: &Path) -> FusionResult<String> {
    let bytes = fs::read(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "could not read OCR model for sha256 verification at {}: {error}",
            path.display()
        ))
    })?;
    Ok(format!("{:x}", Sha256::digest(bytes)))
}
