use serde::Deserialize;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceConfig {
    pub http: HttpConfig,
    pub cos: CosConfig,
    pub models: ModelConfig,
    pub region_recognition: RegionRecognitionConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpConfig {
    pub listen: SocketAddr,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CosConfig {
    pub enabled: bool,
    pub region: Option<String>,
    pub bucket: Option<String>,
    pub input_prefix: String,
    pub temp_dir: PathBuf,
    pub timeout_secs: u64,
    pub use_https: bool,
    pub domain: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelConfig {
    pub ocr: OcrModelConfig,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RegionRecognitionConfig {
    pub enabled: bool,
    pub max_sheets_per_request: usize,
    pub max_regions_per_sheet: usize,
    pub max_source_image_bytes_in_memory: usize,
    pub max_batch_bytes_in_memory: usize,
    pub max_concurrent_sheets: usize,
    pub max_concurrent_regions_per_sheet: usize,
    pub temp_dir: PathBuf,
    pub archive_prefix: String,
    pub rule_registry_path: Option<PathBuf>,
    pub allow_request_rules: bool,
    pub prefer_request_rules: bool,
    pub pdf_page_number: u16,
    pub pdf_dpi: u16,
    pub ocr_region_timeout_ms: u64,
    pub ocr_warmup_on_startup: bool,
    pub ocr_warmup_timeout_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrModelConfig {
    pub dirs: Vec<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
    pub use_platform_defaults: bool,
    pub use_upstream_cache_fallback: bool,
    pub download_enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrModelDownloadConfig {
    pub enabled: bool,
    pub store_dir: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("unknown argument: {0}")]
    UnknownArgument(String),
    #[error("missing value for {0}")]
    MissingArgumentValue(&'static str),
    #[error("invalid --listen address: {0}")]
    InvalidListenAddress(std::net::AddrParseError),
    #[error("failed to read config file {path}: {source}")]
    ReadConfig {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("invalid TOML in config file {path}: {source}")]
    ParseConfig {
        path: PathBuf,
        source: toml::de::Error,
    },
    #[error("{0}")]
    Validation(String),
}

impl ServiceConfig {
    pub fn from_process_args<I, S>(args: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::from_args_env_and_default_config(
            args,
            |name| std::env::var(name).ok(),
            discover_default_config_path(),
        )
    }

    pub fn from_args<I, S>(args: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::from_args_and_env(args, |name| std::env::var(name).ok())
    }

    pub fn from_args_and_env<I, S, F>(args: I, get_env: F) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
        F: Fn(&str) -> Option<String>,
    {
        Self::from_args_env_and_default_config(args, get_env, None)
    }

    pub fn from_args_env_and_default_config<I, S, F>(
        args: I,
        get_env: F,
        default_config_path: Option<PathBuf>,
    ) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
        F: Fn(&str) -> Option<String>,
    {
        let mut cli_listen = None;
        let mut config_path = get_env("EDUFUSION_VISION_CONFIG")
            .map(PathBuf::from)
            .or(default_config_path);
        let mut args = args.into_iter();
        let _program = args.next();

        while let Some(arg) = args.next() {
            match arg.as_ref() {
                "--config" => {
                    let value = args
                        .next()
                        .ok_or(ConfigError::MissingArgumentValue("--config"))?;
                    config_path = Some(PathBuf::from(value.as_ref()));
                }
                "--listen" => {
                    let value = args
                        .next()
                        .ok_or(ConfigError::MissingArgumentValue("--listen"))?;
                    cli_listen = Some(
                        value
                            .as_ref()
                            .parse()
                            .map_err(ConfigError::InvalidListenAddress)?,
                    );
                }
                unknown => return Err(ConfigError::UnknownArgument(unknown.to_string())),
            }
        }

        let mut config = if let Some(path) = config_path {
            Self::from_toml_file(&path)?
        } else {
            Self::default()
        };
        if let Some(listen) = cli_listen {
            config.http.listen = listen;
        }
        config.validate()?;
        Ok(config)
    }

    pub fn from_toml_file(path: &Path) -> Result<Self, ConfigError> {
        let text = std::fs::read_to_string(path).map_err(|source| ConfigError::ReadConfig {
            path: path.to_path_buf(),
            source,
        })?;
        let file: FileConfig =
            toml::from_str(&text).map_err(|source| ConfigError::ParseConfig {
                path: path.to_path_buf(),
                source,
            })?;
        let mut config = ServiceConfig::default();
        file.apply_to(&mut config);
        Ok(config)
    }

    pub fn validate(&self) -> Result<(), ConfigError> {
        if self.cos.enabled {
            if self.cos.region.as_deref().unwrap_or("").trim().is_empty() {
                return Err(ConfigError::Validation(
                    "cos.region is required when cos.enabled = true".to_string(),
                ));
            }
            if self.cos.bucket.as_deref().unwrap_or("").trim().is_empty() {
                return Err(ConfigError::Validation(
                    "cos.bucket is required when cos.enabled = true".to_string(),
                ));
            }
        }
        if self.cos.timeout_secs == 0 {
            return Err(ConfigError::Validation(
                "cos.timeout_secs must be greater than zero".to_string(),
            ));
        }
        if self.region_recognition.enabled {
            if self.region_recognition.max_sheets_per_request == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.max_sheets_per_request must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.max_regions_per_sheet == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.max_regions_per_sheet must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.max_source_image_bytes_in_memory == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.max_source_image_bytes_in_memory must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.max_batch_bytes_in_memory == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.max_batch_bytes_in_memory must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.max_concurrent_sheets == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.max_concurrent_sheets must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.max_concurrent_regions_per_sheet == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.max_concurrent_regions_per_sheet must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.ocr_region_timeout_ms == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.ocr_region_timeout_ms must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.ocr_warmup_timeout_ms == 0 {
                return Err(ConfigError::Validation(
                    "region_recognition.ocr_warmup_timeout_ms must be greater than zero"
                        .to_string(),
                ));
            }
            if self.region_recognition.archive_prefix.trim().is_empty() {
                return Err(ConfigError::Validation(
                    "region_recognition.archive_prefix must not be empty".to_string(),
                ));
            }
        }
        if self.region_recognition.pdf_page_number == 0 {
            return Err(ConfigError::Validation(
                "region_recognition.pdf_page_number must be greater than zero".to_string(),
            ));
        }
        if self.region_recognition.pdf_dpi == 0 {
            return Err(ConfigError::Validation(
                "region_recognition.pdf_dpi must be greater than zero".to_string(),
            ));
        }
        if self.models.ocr.download_enabled && self.models.ocr.dirs.is_empty() {
            return Err(ConfigError::Validation(
                "models.ocr.dirs must contain at least one directory when models.ocr.download_enabled = true"
                    .to_string(),
            ));
        }
        Ok(())
    }

    pub fn validate_startup_secrets<F>(&self, get_env: F) -> Result<(), ConfigError>
    where
        F: Fn(&str) -> Result<String, std::env::VarError>,
    {
        if !self.cos.enabled {
            return Ok(());
        }
        for name in ["EDUFUSION_COS_SECRET_ID", "EDUFUSION_COS_SECRET_KEY"] {
            let value = get_env(name).map_err(|_| {
                ConfigError::Validation(format!("missing required COS environment variable {name}"))
            })?;
            if value.trim().is_empty() {
                return Err(ConfigError::Validation(format!(
                    "missing required COS environment variable {name}"
                )));
            }
        }
        Ok(())
    }
}

pub fn discover_default_config_path() -> Option<PathBuf> {
    let roots = std::env::current_dir().ok().into_iter().chain(
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf)),
    );

    discover_default_config_path_from_roots(roots)
}

fn discover_default_config_path_from_roots<I>(roots: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = PathBuf>,
{
    discover_file_from_roots(
        roots,
        [
            "services/vision-service/config/vision-service.toml",
            "config/vision-service.toml",
            "vision-service.toml",
        ],
    )
}

pub fn load_development_dotenv() {
    if !should_load_dotenv(cfg!(debug_assertions), |name| std::env::var(name).ok()) {
        return;
    }

    let roots = std::env::current_dir().ok().into_iter().chain(
        std::env::current_exe()
            .ok()
            .and_then(|path| path.parent().map(Path::to_path_buf)),
    );
    let Some(path) = discover_development_dotenv_path_from_roots(roots) else {
        return;
    };
    let _ = dotenvy::from_path(path);
}

fn should_load_dotenv<F>(debug_assertions: bool, get_env: F) -> bool
where
    F: Fn(&str) -> Option<String>,
{
    if debug_assertions {
        return true;
    }

    get_env("EDUFUSION_VISION_LOAD_DOTENV")
        .map(|value| {
            matches!(
                value.trim().to_ascii_lowercase().as_str(),
                "1" | "true" | "yes" | "on"
            )
        })
        .unwrap_or(false)
}

fn discover_development_dotenv_path_from_roots<I>(roots: I) -> Option<PathBuf>
where
    I: IntoIterator<Item = PathBuf>,
{
    discover_file_from_roots(roots, ["services/vision-service/.env", ".env"])
}

fn discover_file_from_roots<I, P>(roots: I, relative_paths: P) -> Option<PathBuf>
where
    I: IntoIterator<Item = PathBuf>,
    P: IntoIterator<Item = &'static str> + Clone,
{
    for root in roots {
        for ancestor in root.ancestors() {
            for relative_path in relative_paths.clone() {
                let path = ancestor.join(relative_path);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }

    None
}

#[cfg(test)]
fn parse_dotenv_assignments(contents: &str) -> Vec<(String, String)> {
    contents
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                return None;
            }
            let (name, value) = line.split_once('=')?;
            let name = name.trim();
            if name.is_empty() || name.starts_with('#') {
                return None;
            }
            let value = unquote_dotenv_value(value.trim());
            Some((name.to_string(), value.to_string()))
        })
        .collect()
}

#[cfg(test)]
fn unquote_dotenv_value(value: &str) -> &str {
    if value.len() >= 2 {
        let bytes = value.as_bytes();
        if (bytes[0] == b'"' && bytes[value.len() - 1] == b'"')
            || (bytes[0] == b'\'' && bytes[value.len() - 1] == b'\'')
        {
            return &value[1..value.len() - 1];
        }
    }
    value
}

#[cfg(test)]
fn apply_dotenv_assignments<I, F, S>(assignments: I, exists: F, mut set: S)
where
    I: IntoIterator<Item = (String, String)>,
    F: Fn(&str) -> bool,
    S: FnMut(&str, &str),
{
    for (name, value) in assignments {
        if !exists(&name) {
            set(&name, &value);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        apply_dotenv_assignments, discover_default_config_path_from_roots,
        discover_development_dotenv_path_from_roots, parse_dotenv_assignments, should_load_dotenv,
        ConfigError, FileConfig, ServiceConfig,
    };
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::path::PathBuf;

    #[test]
    fn default_config_discovery_finds_repo_config_from_target_debug() {
        let repo_root = tempfile::tempdir().expect("repo root");
        let config_path = repo_root
            .path()
            .join("services/vision-service/config/vision-service.toml");
        std::fs::create_dir_all(config_path.parent().expect("config parent"))
            .expect("create config parent");
        std::fs::write(&config_path, "[region_recognition]\nenabled = false\n")
            .expect("write config");

        let target_debug = repo_root.path().join("target/debug");
        std::fs::create_dir_all(&target_debug).expect("create target/debug");

        assert_eq!(
            discover_default_config_path_from_roots([target_debug]),
            Some(config_path)
        );
    }

    #[test]
    fn dev_dotenv_discovery_finds_service_env_from_target_debug() {
        let repo_root = tempfile::tempdir().expect("repo root");
        let env_path = repo_root.path().join("services/vision-service/.env");
        std::fs::create_dir_all(env_path.parent().expect("env parent")).expect("create env parent");
        std::fs::write(&env_path, "EDUFUSION_OCR_MODEL_DIR=./models/ocr\n").expect("write env");

        let target_debug = repo_root.path().join("target/debug");
        std::fs::create_dir_all(&target_debug).expect("create target/debug");

        assert_eq!(
            discover_development_dotenv_path_from_roots([target_debug]),
            Some(env_path)
        );
    }

    #[test]
    fn dev_dotenv_parser_handles_comments_blanks_and_quotes() {
        let assignments = parse_dotenv_assignments(
            r#"
# comment
EDUFUSION_COS_SECRET_ID=local-id
EDUFUSION_COS_SECRET_KEY="local key"
EDUFUSION_OCR_MODEL_DIR='./models/ocr'
            "#,
        );

        assert_eq!(
            assignments,
            vec![
                (
                    "EDUFUSION_COS_SECRET_ID".to_string(),
                    "local-id".to_string()
                ),
                (
                    "EDUFUSION_COS_SECRET_KEY".to_string(),
                    "local key".to_string()
                ),
                (
                    "EDUFUSION_OCR_MODEL_DIR".to_string(),
                    "./models/ocr".to_string()
                ),
            ]
        );
    }

    #[test]
    fn dev_dotenv_apply_does_not_override_existing_env() {
        let env = RefCell::new(HashMap::from([(
            "EDUFUSION_COS_SECRET_ID".to_string(),
            "from-process".to_string(),
        )]));

        apply_dotenv_assignments(
            [
                (
                    "EDUFUSION_COS_SECRET_ID".to_string(),
                    "from-dotenv".to_string(),
                ),
                (
                    "EDUFUSION_COS_SECRET_KEY".to_string(),
                    "from-dotenv".to_string(),
                ),
            ],
            |name| env.borrow().contains_key(name),
            |name, value| {
                env.borrow_mut().insert(name.to_string(), value.to_string());
            },
        );

        let env = env.borrow();
        assert_eq!(env["EDUFUSION_COS_SECRET_ID"], "from-process");
        assert_eq!(env["EDUFUSION_COS_SECRET_KEY"], "from-dotenv");
    }

    #[test]
    fn dotenv_loading_is_enabled_for_debug_builds_without_opt_in() {
        assert!(should_load_dotenv(true, |_| None));
    }

    #[test]
    fn dotenv_loading_is_disabled_for_release_builds_without_opt_in() {
        assert!(!should_load_dotenv(false, |_| None));
    }

    #[test]
    fn dotenv_loading_is_enabled_for_release_builds_with_explicit_opt_in() {
        for value in ["1", "true", "yes", "on"] {
            assert!(should_load_dotenv(false, |name| {
                (name == "EDUFUSION_VISION_LOAD_DOTENV").then_some(value.to_string())
            }));
        }
    }

    #[test]
    fn dotenv_loading_rejects_non_truthy_release_opt_in_values() {
        for value in ["", "0", "false", "no", "off", "maybe"] {
            assert!(!should_load_dotenv(false, |name| {
                (name == "EDUFUSION_VISION_LOAD_DOTENV").then_some(value.to_string())
            }));
        }
    }

    #[test]
    fn default_region_recognition_pdf_dpi_is_300() {
        let config = ServiceConfig::default();

        assert_eq!(config.region_recognition.pdf_dpi, 300);
    }

    #[test]
    fn ocr_model_download_is_disabled_by_default() {
        let config = ServiceConfig::default();

        assert!(!config.models.ocr.download_enabled);
    }

    #[test]
    fn ocr_model_download_uses_first_ocr_dir_when_enabled() {
        let mut config = ServiceConfig::default();
        config.models.ocr.download_enabled = true;
        config.models.ocr.dirs = vec![PathBuf::from("/models/ocr"), PathBuf::from("/models/extra")];

        let download = config.models.ocr.to_download_config();

        assert!(download.enabled);
        assert_eq!(download.store_dir, Some(PathBuf::from("/models/ocr")));
    }

    #[test]
    fn ocr_model_download_requires_ocr_dir_when_enabled() {
        let mut config = ServiceConfig::default();
        config.models.ocr.download_enabled = true;

        let error = config
            .validate()
            .expect_err("enabled downloads need ocr dirs");

        assert!(
            matches!(error, ConfigError::Validation(message) if message.contains("models.ocr.dirs"))
        );
    }

    #[test]
    fn ocr_model_download_enabled_loads_from_ocr_config() {
        let file: FileConfig = toml::from_str(
            r#"
[models.ocr]
dirs = ["/models/ocr"]
download_enabled = true
"#,
        )
        .expect("valid config");
        let mut config = ServiceConfig::default();

        file.apply_to(&mut config);

        assert!(config.models.ocr.download_enabled);
        assert_eq!(
            config.models.ocr.to_download_config().store_dir,
            Some(PathBuf::from("/models/ocr"))
        );
    }

    #[test]
    fn legacy_ocr_download_section_is_rejected() {
        let error = toml::from_str::<FileConfig>(
            r#"
[models.ocr_download]
enabled = true
store_dir = "/models/ocr"
"#,
        )
        .expect_err("legacy section should be rejected");

        assert!(error.to_string().contains("unknown field `ocr_download`"));
    }
}

impl HttpConfig {
    pub fn from_args<I, S>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        ServiceConfig::from_args(args)
            .map(|config| config.http)
            .map_err(|error| error.to_string())
    }
}

impl Default for ServiceConfig {
    fn default() -> Self {
        Self {
            http: HttpConfig::default(),
            cos: CosConfig::default(),
            models: ModelConfig::default(),
            region_recognition: RegionRecognitionConfig::default(),
        }
    }
}

impl Default for RegionRecognitionConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            max_sheets_per_request: 50,
            max_regions_per_sheet: 100,
            max_source_image_bytes_in_memory: 10 * 1024 * 1024,
            max_batch_bytes_in_memory: 64 * 1024 * 1024,
            max_concurrent_sheets: 4,
            max_concurrent_regions_per_sheet: 8,
            temp_dir: std::env::temp_dir()
                .join("edufusion")
                .join("vision-service")
                .join("regions"),
            archive_prefix: "vision/region-archive/".to_string(),
            rule_registry_path: None,
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_page_number: 1,
            pdf_dpi: 300,
            ocr_region_timeout_ms: 10 * 60 * 1000,
            ocr_warmup_on_startup: true,
            ocr_warmup_timeout_ms: 15 * 60 * 1000,
        }
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:3000".parse().expect("default listen address"),
        }
    }
}

impl Default for CosConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            region: None,
            bucket: None,
            input_prefix: String::new(),
            temp_dir: std::env::temp_dir()
                .join("edufusion")
                .join("vision-service"),
            timeout_secs: 30,
            use_https: true,
            domain: None,
        }
    }
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self {
            ocr: OcrModelConfig::default(),
        }
    }
}

impl Default for OcrModelDownloadConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            store_dir: None,
        }
    }
}

impl Default for OcrModelConfig {
    fn default() -> Self {
        Self {
            dirs: Vec::new(),
            manifest_path: None,
            require_sha256: false,
            use_platform_defaults: true,
            use_upstream_cache_fallback: true,
            download_enabled: false,
        }
    }
}

impl OcrModelConfig {
    pub fn to_download_config(&self) -> OcrModelDownloadConfig {
        OcrModelDownloadConfig {
            enabled: self.download_enabled,
            store_dir: self.dirs.first().cloned(),
        }
    }

    #[cfg(feature = "franken-ocr")]
    pub fn to_franken_deployment_config(&self) -> ocr_runtime::FrankenModelDeploymentConfig {
        let mut deployment = ocr_runtime::FrankenModelDeploymentConfig::default();
        deployment.explicit_roots = self.dirs.clone();
        deployment.manifest_path = self.manifest_path.clone();
        deployment.require_sha256 = self.require_sha256;
        deployment.use_platform_defaults = self.use_platform_defaults;
        deployment.use_upstream_cache_fallback = self.use_upstream_cache_fallback;
        deployment
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    http: Option<FileHttpConfig>,
    cos: Option<FileCosConfig>,
    models: Option<FileModelConfig>,
    region_recognition: Option<FileRegionRecognitionConfig>,
}

impl FileConfig {
    fn apply_to(self, config: &mut ServiceConfig) {
        if let Some(http) = self.http {
            http.apply_to(&mut config.http);
        }
        if let Some(cos) = self.cos {
            cos.apply_to(&mut config.cos);
        }
        if let Some(models) = self.models {
            models.apply_to(&mut config.models);
        }
        if let Some(region_recognition) = self.region_recognition {
            region_recognition.apply_to(&mut config.region_recognition);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileRegionRecognitionConfig {
    enabled: Option<bool>,
    max_sheets_per_request: Option<usize>,
    max_regions_per_sheet: Option<usize>,
    max_source_image_bytes_in_memory: Option<usize>,
    max_batch_bytes_in_memory: Option<usize>,
    max_concurrent_sheets: Option<usize>,
    max_concurrent_regions_per_sheet: Option<usize>,
    temp_dir: Option<PathBuf>,
    archive_prefix: Option<String>,
    rule_registry_path: Option<PathBuf>,
    allow_request_rules: Option<bool>,
    prefer_request_rules: Option<bool>,
    pdf_page_number: Option<u16>,
    pdf_dpi: Option<u16>,
    ocr_region_timeout_ms: Option<u64>,
    ocr_warmup_on_startup: Option<bool>,
    ocr_warmup_timeout_ms: Option<u64>,
}

impl FileRegionRecognitionConfig {
    fn apply_to(self, config: &mut RegionRecognitionConfig) {
        if let Some(enabled) = self.enabled {
            config.enabled = enabled;
        }
        if let Some(value) = self.max_sheets_per_request {
            config.max_sheets_per_request = value;
        }
        if let Some(value) = self.max_regions_per_sheet {
            config.max_regions_per_sheet = value;
        }
        if let Some(value) = self.max_source_image_bytes_in_memory {
            config.max_source_image_bytes_in_memory = value;
        }
        if let Some(value) = self.max_batch_bytes_in_memory {
            config.max_batch_bytes_in_memory = value;
        }
        if let Some(value) = self.max_concurrent_sheets {
            config.max_concurrent_sheets = value;
        }
        if let Some(value) = self.max_concurrent_regions_per_sheet {
            config.max_concurrent_regions_per_sheet = value;
        }
        if let Some(value) = self.temp_dir {
            config.temp_dir = value;
        }
        if let Some(value) = self.archive_prefix {
            config.archive_prefix = normalize_cos_prefix(&value);
        }
        if let Some(value) = self.rule_registry_path {
            config.rule_registry_path = Some(value);
        }
        if let Some(value) = self.allow_request_rules {
            config.allow_request_rules = value;
        }
        if let Some(value) = self.prefer_request_rules {
            config.prefer_request_rules = value;
        }
        if let Some(value) = self.pdf_page_number {
            config.pdf_page_number = value;
        }
        if let Some(value) = self.pdf_dpi {
            config.pdf_dpi = value;
        }
        if let Some(value) = self.ocr_region_timeout_ms {
            config.ocr_region_timeout_ms = value;
        }
        if let Some(value) = self.ocr_warmup_on_startup {
            config.ocr_warmup_on_startup = value;
        }
        if let Some(value) = self.ocr_warmup_timeout_ms {
            config.ocr_warmup_timeout_ms = value;
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileHttpConfig {
    listen: Option<SocketAddr>,
}

impl FileHttpConfig {
    fn apply_to(self, config: &mut HttpConfig) {
        if let Some(listen) = self.listen {
            config.listen = listen;
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileCosConfig {
    enabled: Option<bool>,
    region: Option<String>,
    bucket: Option<String>,
    input_prefix: Option<String>,
    temp_dir: Option<PathBuf>,
    timeout_secs: Option<u64>,
    use_https: Option<bool>,
    domain: Option<String>,
}

impl FileCosConfig {
    fn apply_to(self, config: &mut CosConfig) {
        if let Some(enabled) = self.enabled {
            config.enabled = enabled;
        }
        if let Some(region) = self.region {
            config.region = Some(region);
        }
        if let Some(bucket) = self.bucket {
            config.bucket = Some(bucket);
        }
        if let Some(input_prefix) = self.input_prefix {
            config.input_prefix = normalize_cos_prefix(&input_prefix);
        }
        if let Some(temp_dir) = self.temp_dir {
            config.temp_dir = temp_dir;
        }
        if let Some(timeout_secs) = self.timeout_secs {
            config.timeout_secs = timeout_secs;
        }
        if let Some(use_https) = self.use_https {
            config.use_https = use_https;
        }
        if let Some(domain) = self.domain {
            config.domain = Some(domain);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileModelConfig {
    ocr: Option<FileOcrModelConfig>,
}

impl FileModelConfig {
    fn apply_to(self, config: &mut ModelConfig) {
        if let Some(ocr) = self.ocr {
            ocr.apply_to(&mut config.ocr);
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileOcrModelConfig {
    dirs: Option<Vec<PathBuf>>,
    manifest_path: Option<PathBuf>,
    require_sha256: Option<bool>,
    use_platform_defaults: Option<bool>,
    use_upstream_cache_fallback: Option<bool>,
    download_enabled: Option<bool>,
}

impl FileOcrModelConfig {
    fn apply_to(self, config: &mut OcrModelConfig) {
        if let Some(dirs) = self.dirs {
            config.dirs = dirs;
        }
        if let Some(manifest_path) = self.manifest_path {
            config.manifest_path = Some(manifest_path);
        }
        if let Some(require_sha256) = self.require_sha256 {
            config.require_sha256 = require_sha256;
        }
        if let Some(use_platform_defaults) = self.use_platform_defaults {
            config.use_platform_defaults = use_platform_defaults;
        }
        if let Some(use_upstream_cache_fallback) = self.use_upstream_cache_fallback {
            config.use_upstream_cache_fallback = use_upstream_cache_fallback;
        }
        if let Some(download_enabled) = self.download_enabled {
            config.download_enabled = download_enabled;
        }
    }
}

pub(crate) fn normalize_cos_prefix(prefix: &str) -> String {
    let mut normalized = prefix
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    if !normalized.is_empty() {
        normalized.push('/');
    }
    normalized
}
