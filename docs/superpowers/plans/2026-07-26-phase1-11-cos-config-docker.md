# Phase 1.11 COS Config and Docker Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `services/vision-service` deployable with file-based TOML configuration, env-only Tencent COS secrets, service-local COS object-read infrastructure, OCR model directory mapping, and Docker Compose artifacts while preserving existing local-file recognition.

**Architecture:** Keep all deployable process concerns inside `services/vision-service`. Extend `config.rs` into a service runtime config loader with strict TOML parsing and CLI precedence, add `cos.rs` as a service-local adapter around `cos-rust-sdk`, and map `[models.ocr]` into the existing `ocr-runtime` deployment policy without downloading models.

**Tech Stack:** Rust 2021, axum, tokio, serde, serde_json, toml, tempfile, cos-rust-sdk 0.1.2, ocr-runtime with `franken-ocr` feature, Docker, Docker Compose.

---

## Scope boundaries

Implement only:

- `vision-service --config <path>` and optional `EDUFUSION_VISION_CONFIG` config path lookup.
- Strict TOML runtime config for `[http]`, `[cos]`, and `[models.ocr]`.
- CLI `--listen` override after TOML values.
- Env-only COS credentials from `EDUFUSION_COS_SECRET_ID` and `EDUFUSION_COS_SECRET_KEY`.
- Service-local COS adapter operations for `object_exists`, `get_object`, and `get_object_to_file`.
- OCR model config conversion into `ocr_runtime::FrankenModelDeploymentConfig` behind `franken-ocr`.
- Dockerfile, docker-compose.yml, `.env.example`, example TOML config, and service docs.
- Regression tests proving existing `/healthz` and local-file recognition still work.

Do not implement:

- Multipart upload.
- COS upload from user requests.
- Public remote URL ingestion.
- Auth, database, queues, or business workflow state.
- Startup, health, status, or request-time model download.
- `franken_ocr::dist::pull` calls.
- Runtime mutation of `FOCR_*` environment variables.
- Public `fusion-api` DTO changes.

## File structure

Modify:

- `Cargo.toml`
  - Add workspace dependencies `toml`, `tempfile`, and `cos-rust-sdk` if absent.
- `services/vision-service/Cargo.toml`
  - Add `toml`, `tempfile` as dev-dependency, `cos-rust-sdk`, and `ocr-runtime` with `franken-ocr` feature.
- `services/vision-service/src/config.rs`
  - Owns strict TOML data model, defaults, validation, CLI precedence, and OCR deployment conversion.
- `services/vision-service/src/lib.rs`
  - Exports `cos`.
- `services/vision-service/src/main.rs`
  - Uses full service config instead of `HttpConfig` only.
- `services/vision-service/src/server/mod.rs`
  - Continues accepting `HttpConfig` so existing route tests stay focused.
- `docs/40-services/vision-service/README.md`
  - Documents Phase 1.11 runtime configuration and deployment.
- `docs/README.md`
  - Links this implementation plan.

Create:

- `services/vision-service/src/cos.rs`
  - Service-local COS config, env secret source, key normalization, fakeable object client trait, SDK adapter.
- `services/vision-service/tests/config_file.rs`
  - Config file parsing, precedence, validation, and secret absence tests.
- `services/vision-service/tests/ocr_model_config.rs`
  - OCR model config mapping tests run with `vision-service` dependencies.
- `services/vision-service/tests/cos_adapter.rs`
  - Prefix/key normalization, env secret handling, fake client, and error mapping tests.
- `services/vision-service/tests/docker_artifacts.rs`
  - Static checks for Dockerfile, compose, example config, and no embedded secrets.
- `services/vision-service/Dockerfile`
  - Multi-stage or simple builder image that runs `vision-service --config /etc/edufusion/vision-service.toml`.
- `services/vision-service/docker-compose.yml`
  - Service-local compose baseline.
- `services/vision-service/.env.example`
  - Safe env variable names with blank secrets.
- `services/vision-service/.gitignore`
  - Ignores only local `.env`.
- `services/vision-service/config/vision-service.example.toml`
  - Safe example config with `cos.enabled = false` and Docker defaults.

## Task 1: Strict service TOML config and CLI precedence

**Files:**

- Modify: `Cargo.toml`
- Modify: `services/vision-service/Cargo.toml`
- Modify: `services/vision-service/src/config.rs`
- Modify: `services/vision-service/src/main.rs`
- Create: `services/vision-service/tests/config_file.rs`

- [ ] **Step 1: Write failing config file tests**

Create `services/vision-service/tests/config_file.rs` with:

```rust
use std::net::SocketAddr;

use vision_service::config::{CosConfig, HttpConfig, OcrModelConfig, ServiceConfig};

fn temp_config(contents: &str) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), contents).unwrap();
    file
}

#[test]
fn service_config_uses_binary_defaults_without_args() {
    let config = ServiceConfig::from_args_and_env(["vision-service"], |_| None).unwrap();

    assert_eq!(config.http.listen, "127.0.0.1:3000".parse::<SocketAddr>().unwrap());
    assert!(!config.cos.enabled);
    assert_eq!(config.cos.input_prefix, "");
    assert_eq!(config.cos.timeout_secs, 30);
    assert!(config.cos.use_https);
    assert!(config.models.ocr.use_platform_defaults);
    assert!(config.models.ocr.use_upstream_cache_fallback);
}

#[test]
fn service_config_loads_toml_and_cli_listen_wins() {
    let file = temp_config(r#"
[http]
listen = "0.0.0.0:3000"

[cos]
enabled = true
region = "ap-guangzhou"
bucket = "edufusion-prod-1234567890"
input_prefix = "/vision/input//"
temp_dir = "/tmp/edufusion/vision-service"
timeout_secs = 15
use_https = false
domain = "cos.internal"

[models.ocr]
dirs = ["/models/ocr"]
manifest_path = "/models/ocr/manifest.json"
require_sha256 = true
use_platform_defaults = false
use_upstream_cache_fallback = false
"#);

    let config = ServiceConfig::from_args_and_env(
        [
            "vision-service",
            "--config",
            file.path().to_str().unwrap(),
            "--listen",
            "127.0.0.1:3001",
        ],
        |_| None,
    )
    .unwrap();

    assert_eq!(config.http.listen, "127.0.0.1:3001".parse::<SocketAddr>().unwrap());
    assert!(config.cos.enabled);
    assert_eq!(config.cos.region.as_deref(), Some("ap-guangzhou"));
    assert_eq!(config.cos.bucket.as_deref(), Some("edufusion-prod-1234567890"));
    assert_eq!(config.cos.input_prefix, "vision/input/");
    assert_eq!(config.cos.timeout_secs, 15);
    assert!(!config.cos.use_https);
    assert_eq!(config.cos.domain.as_deref(), Some("cos.internal"));
    assert_eq!(config.models.ocr.dirs, vec![std::path::PathBuf::from("/models/ocr")]);
    assert_eq!(config.models.ocr.manifest_path, Some(std::path::PathBuf::from("/models/ocr/manifest.json")));
    assert!(config.models.ocr.require_sha256);
    assert!(!config.models.ocr.use_platform_defaults);
    assert!(!config.models.ocr.use_upstream_cache_fallback);
}

#[test]
fn config_path_can_come_from_environment() {
    let file = temp_config("[http]\nlisten = \"127.0.0.1:3111\"\n");

    let config = ServiceConfig::from_args_and_env(["vision-service"], |name| {
        (name == "EDUFUSION_VISION_CONFIG").then(|| file.path().to_string_lossy().to_string())
    })
    .unwrap();

    assert_eq!(config.http.listen, "127.0.0.1:3111".parse::<SocketAddr>().unwrap());
}

#[test]
fn unknown_toml_fields_fail_fast() {
    let file = temp_config("[http]\nlisten = \"127.0.0.1:3000\"\nextra = true\n");

    let error = ServiceConfig::from_args_and_env(
        ["vision-service", "--config", file.path().to_str().unwrap()],
        |_| None,
    )
    .unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn cos_required_fields_are_required_only_when_enabled() {
    let disabled = temp_config("[cos]\nenabled = false\n");
    ServiceConfig::from_args_and_env(
        ["vision-service", "--config", disabled.path().to_str().unwrap()],
        |_| None,
    )
    .unwrap();

    let enabled = temp_config("[cos]\nenabled = true\nregion = \"ap-guangzhou\"\n");
    let error = ServiceConfig::from_args_and_env(
        ["vision-service", "--config", enabled.path().to_str().unwrap()],
        |_| None,
    )
    .unwrap_err();

    assert!(error.to_string().contains("cos.bucket is required when cos.enabled = true"));
}

#[test]
fn config_debug_does_not_contain_secret_field_names() {
    let debug = format!("{:?}", ServiceConfig::default());

    assert!(!debug.contains("secret_id"));
    assert!(!debug.contains("secret_key"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_file --locked
```

Expected: FAIL because `ServiceConfig`, `CosConfig`, `OcrModelConfig`, `--config`, and TOML loading are not implemented.

- [ ] **Step 3: Add dependencies**

Modify root `Cargo.toml` workspace dependencies:

```toml
toml = "0.8"
tempfile = "3"
cos-rust-sdk = "0.1.2"
```

Modify `services/vision-service/Cargo.toml` dependencies:

```toml
cos-rust-sdk = { workspace = true }
ocr-runtime = { path = "../../crates/ocr-runtime", features = ["franken-ocr"] }
toml = { workspace = true }
```

Modify `services/vision-service/Cargo.toml` dev-dependencies:

```toml
tempfile = { workspace = true }
```

Keep existing dependencies unchanged.

- [ ] **Step 4: Implement strict config loading**

Replace `services/vision-service/src/config.rs` with a focused implementation containing these public types and methods:

```rust
use serde::Deserialize;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceConfig {
    pub http: HttpConfig,
    pub cos: CosConfig,
    pub models: ModelConfig,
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
pub struct OcrModelConfig {
    pub dirs: Vec<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
    pub use_platform_defaults: bool,
    pub use_upstream_cache_fallback: bool,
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
    ReadConfig { path: PathBuf, source: std::io::Error },
    #[error("invalid TOML in config file {path}: {source}")]
    ParseConfig { path: PathBuf, source: toml::de::Error },
    #[error("{0}")]
    Validation(String),
}

impl ServiceConfig {
    pub fn from_args<I, S>(args: I) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self::from_args_and_env(args, std::env::var)
    }

    pub fn from_args_and_env<I, S, F>(args: I, get_env: F) -> Result<Self, ConfigError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
        F: Fn(&str) -> Result<String, std::env::VarError>,
    {
        let mut cli_listen = None;
        let mut config_path = get_env("EDUFUSION_VISION_CONFIG").ok().map(PathBuf::from);
        let mut args = args.into_iter();
        let _program = args.next();

        while let Some(arg) = args.next() {
            match arg.as_ref() {
                "--config" => {
                    let value = args.next().ok_or(ConfigError::MissingArgumentValue("--config"))?;
                    config_path = Some(PathBuf::from(value.as_ref()));
                }
                "--listen" => {
                    let value = args.next().ok_or(ConfigError::MissingArgumentValue("--listen"))?;
                    cli_listen = Some(value.as_ref().parse().map_err(ConfigError::InvalidListenAddress)?);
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
        let file: FileConfig = toml::from_str(&text).map_err(|source| ConfigError::ParseConfig {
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
                return Err(ConfigError::Validation("cos.region is required when cos.enabled = true".to_string()));
            }
            if self.cos.bucket.as_deref().unwrap_or("").trim().is_empty() {
                return Err(ConfigError::Validation("cos.bucket is required when cos.enabled = true".to_string()));
            }
        }
        if self.cos.timeout_secs == 0 {
            return Err(ConfigError::Validation("cos.timeout_secs must be greater than zero".to_string()));
        }
        Ok(())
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
        }
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self { listen: "127.0.0.1:3000".parse().expect("default listen address") }
    }
}

impl Default for CosConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            region: None,
            bucket: None,
            input_prefix: String::new(),
            temp_dir: std::env::temp_dir().join("edufusion").join("vision-service"),
            timeout_secs: 30,
            use_https: true,
            domain: None,
        }
    }
}

impl Default for ModelConfig {
    fn default() -> Self {
        Self { ocr: OcrModelConfig::default() }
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
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileConfig {
    http: Option<FileHttpConfig>,
    cos: Option<FileCosConfig>,
    models: Option<FileModelConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileHttpConfig {
    listen: Option<SocketAddr>,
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

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileModelConfig {
    ocr: Option<FileOcrModelConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileOcrModelConfig {
    dirs: Option<Vec<PathBuf>>,
    manifest_path: Option<PathBuf>,
    require_sha256: Option<bool>,
    use_platform_defaults: Option<bool>,
    use_upstream_cache_fallback: Option<bool>,
}
```

Also implement `FileConfig::apply_to`, `normalize_cos_prefix`, and the nested `apply_to` helpers in the same file. `normalize_cos_prefix("/vision/input//")` must return `"vision/input/"`.

- [ ] **Step 5: Update main to parse `ServiceConfig`**

Modify `services/vision-service/src/main.rs` so it imports `ServiceConfig`, parses it with `ServiceConfig::from_args(std::env::args())`, logs `config.http.listen`, and passes `config.http` to `run_server`.

- [ ] **Step 6: Run config tests to verify they pass**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_file --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_cli --locked
```

Expected: both PASS.

- [ ] **Step 7: Commit config slice**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add Cargo.toml Cargo.lock services/vision-service/Cargo.toml services/vision-service/src/config.rs services/vision-service/src/main.rs services/vision-service/tests/config_file.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: add vision service file configuration"
```

Expected: commit succeeds.

## Task 2: OCR model deployment mapping

**Files:**

- Modify: `services/vision-service/src/config.rs`
- Create: `services/vision-service/tests/ocr_model_config.rs`

- [ ] **Step 1: Write failing OCR mapping tests**

Create `services/vision-service/tests/ocr_model_config.rs` with:

```rust
use std::path::PathBuf;

use ocr_runtime::FrankenModelDeploymentConfig;
use vision_service::config::{OcrModelConfig, ServiceConfig};

#[test]
fn ocr_model_config_maps_to_existing_deployment_policy() {
    let config = OcrModelConfig {
        dirs: vec![PathBuf::from("/models/ocr"), PathBuf::from("/srv/models/ocr")],
        manifest_path: Some(PathBuf::from("/models/ocr/manifest.json")),
        require_sha256: true,
        use_platform_defaults: false,
        use_upstream_cache_fallback: false,
    };

    let deployment = config.to_franken_deployment_config();

    assert_eq!(deployment.explicit_roots, vec![PathBuf::from("/models/ocr"), PathBuf::from("/srv/models/ocr")]);
    assert_eq!(deployment.manifest_path, Some(PathBuf::from("/models/ocr/manifest.json")));
    assert!(deployment.require_sha256);
    assert!(!deployment.use_platform_defaults);
    assert!(!deployment.use_upstream_cache_fallback);
    assert!(deployment.env_model_dirs.is_some(), "existing EDUFUSION_OCR_MODEL_DIR behavior stays enabled");
}

#[test]
fn default_service_config_preserves_local_development_fallbacks() {
    let deployment: FrankenModelDeploymentConfig = ServiceConfig::default()
        .models
        .ocr
        .to_franken_deployment_config();

    assert!(deployment.explicit_roots.is_empty());
    assert!(deployment.env_model_dirs.is_some());
    assert!(deployment.use_platform_defaults);
    assert!(deployment.use_upstream_cache_fallback);
    assert!(!deployment.require_sha256);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test ocr_model_config --locked
```

Expected: FAIL because `to_franken_deployment_config` is not implemented.

- [ ] **Step 3: Implement OCR mapping**

Add this method to `services/vision-service/src/config.rs`:

```rust
impl OcrModelConfig {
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
```

This intentionally starts from `FrankenModelDeploymentConfig::default()` so existing `EDUFUSION_OCR_MODEL_DIR` handling remains in `env_model_dirs` and no `FOCR_*` env var is mutated.

- [ ] **Step 4: Run OCR mapping tests to verify they pass**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test ocr_model_config --locked
```

Expected: PASS with `2 passed`.

- [ ] **Step 5: Commit OCR mapping slice**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/src/config.rs services/vision-service/tests/ocr_model_config.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: map vision OCR model config"
```

Expected: commit succeeds.

## Task 3: Service-local COS adapter and secret handling

**Files:**

- Modify: `services/vision-service/src/lib.rs`
- Create: `services/vision-service/src/cos.rs`
- Create: `services/vision-service/tests/cos_adapter.rs`

- [ ] **Step 1: Write failing COS adapter tests**

Create `services/vision-service/tests/cos_adapter.rs` with:

```rust
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use vision_service::config::CosConfig;
use vision_service::cos::{CosCredentials, CosObjectClient, CosObjectStore, EnvCosSecretProvider};

#[test]
fn env_secret_provider_reads_only_expected_env_names() {
    let provider = EnvCosSecretProvider::new(|name| match name {
        "EDUFUSION_COS_SECRET_ID" => Ok("id-value".to_string()),
        "EDUFUSION_COS_SECRET_KEY" => Ok("key-value".to_string()),
        other => panic!("unexpected env lookup: {other}"),
    });

    let credentials = provider.credentials().unwrap();

    assert_eq!(credentials.secret_id(), "id-value");
    assert_eq!(credentials.secret_key(), "key-value");
    assert!(!format!("{:?}", credentials).contains("id-value"));
    assert!(!format!("{:?}", credentials).contains("key-value"));
}

#[test]
fn missing_env_secret_error_names_variable_without_value() {
    let provider = EnvCosSecretProvider::new(|_| Err(std::env::VarError::NotPresent));

    let error = provider.credentials().unwrap_err();

    assert!(error.to_string().contains("EDUFUSION_COS_SECRET_ID"));
    assert!(!error.to_string().contains("secret_id="));
    assert!(!error.to_string().contains("secret_key="));
}

#[tokio::test]
async fn object_store_normalizes_prefix_and_keys_for_fake_client() {
    let fake = FakeObjectClient::default();
    fake.insert("vision/input/papers/a.png", b"image-bytes".to_vec());
    let store = CosObjectStore::from_client(CosConfig {
        enabled: true,
        region: Some("ap-guangzhou".to_string()),
        bucket: Some("edufusion-prod-1234567890".to_string()),
        input_prefix: "vision/input/".to_string(),
        temp_dir: PathBuf::from("/tmp/edufusion/vision-service"),
        timeout_secs: 30,
        use_https: true,
        domain: None,
    }, fake.clone());

    assert!(store.object_exists("/papers/a.png").await.unwrap());
    assert_eq!(store.get_object("papers/a.png").await.unwrap(), b"image-bytes".to_vec());
    assert_eq!(fake.keys(), vec!["vision/input/papers/a.png".to_string(), "vision/input/papers/a.png".to_string()]);
}

#[tokio::test]
async fn object_store_rejects_parent_directory_key_segments() {
    let store = CosObjectStore::from_client(CosConfig::default(), FakeObjectClient::default());

    let error = store.object_exists("../private/a.png").await.unwrap_err();

    assert!(error.to_string().contains("COS object key must not contain '..'"));
}

#[tokio::test]
async fn get_object_to_file_delegates_normalized_key_and_path() {
    let fake = FakeObjectClient::default();
    fake.insert("input/a.txt", b"abc".to_vec());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    let store = CosObjectStore::from_client(CosConfig {
        input_prefix: "input".to_string(),
        ..CosConfig::default()
    }, fake.clone());

    store.get_object_to_file("a.txt", &path).await.unwrap();

    assert_eq!(std::fs::read(&path).unwrap(), b"abc".to_vec());
    assert_eq!(fake.keys(), vec!["input/a.txt".to_string()]);
}

#[derive(Clone, Default)]
struct FakeObjectClient {
    objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    calls: Arc<Mutex<Vec<String>>>,
}

impl FakeObjectClient {
    fn insert(&self, key: &str, data: Vec<u8>) {
        self.objects.lock().unwrap().insert(key.to_string(), data);
    }

    fn keys(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl CosObjectClient for FakeObjectClient {
    async fn object_exists(&self, key: &str) -> Result<bool, String> {
        self.calls.lock().unwrap().push(key.to_string());
        Ok(self.objects.lock().unwrap().contains_key(key))
    }

    async fn get_object(&self, key: &str) -> Result<Vec<u8>, String> {
        self.calls.lock().unwrap().push(key.to_string());
        self.objects
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| format!("not found: {key}"))
    }

    async fn get_object_to_file(&self, key: &str, path: &Path) -> Result<(), String> {
        self.calls.lock().unwrap().push(key.to_string());
        let data = self
            .objects
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| format!("not found: {key}"))?;
        std::fs::write(path, data).map_err(|error| error.to_string())
    }
}
```

If `async_trait` is not already a workspace dependency, add `async-trait = "0.1"` to the workspace and `services/vision-service` dependencies in this task.

- [ ] **Step 2: Run tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test cos_adapter --locked
```

Expected: FAIL because `vision_service::cos` does not exist.

- [ ] **Step 3: Implement COS public API and fakeable trait**

Create `services/vision-service/src/cos.rs` with these public items:

```rust
use std::future::Future;
use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use cos_rust_sdk::client::CosClient;
use cos_rust_sdk::config::Config as SdkCosConfig;
use cos_rust_sdk::object::ObjectClient;

use crate::config::CosConfig;

#[derive(Clone)]
pub struct CosCredentials {
    secret_id: String,
    secret_key: String,
}

#[derive(Clone)]
pub struct EnvCosSecretProvider<F> {
    get_env: F,
}

#[derive(Debug, thiserror::Error)]
pub enum CosError {
    #[error("missing required environment variable {0}")]
    MissingSecret(&'static str),
    #[error("COS object key must not contain '..'")]
    InvalidKeyParentSegment,
    #[error("COS object key must not be empty")]
    EmptyKey,
    #[error("COS operation failed: {0}")]
    Operation(String),
    #[error("COS SDK config validation failed: {0}")]
    SdkConfig(String),
}

#[async_trait::async_trait]
pub trait CosObjectClient: Clone + Send + Sync + 'static {
    async fn object_exists(&self, key: &str) -> Result<bool, String>;
    async fn get_object(&self, key: &str) -> Result<Vec<u8>, String>;
    async fn get_object_to_file(&self, key: &str, path: &Path) -> Result<(), String>;
}

#[derive(Clone)]
pub struct CosObjectStore<C> {
    config: CosConfig,
    client: C,
}
```

Implement:

- `CosCredentials::new(secret_id, secret_key)`.
- `secret_id()` and `secret_key()` accessors.
- custom `Debug` for `CosCredentials` that prints redacted field markers only.
- `EnvCosSecretProvider::new(get_env)`.
- `EnvCosSecretProvider::credentials()` reading exactly `EDUFUSION_COS_SECRET_ID` and `EDUFUSION_COS_SECRET_KEY`.
- `CosObjectStore::from_client(config, client)`.
- `CosObjectStore::normalized_key(&self, key: &str) -> Result<String, CosError>`.
- async `object_exists`, `get_object`, and `get_object_to_file` that delegate to the client with normalized key.

The normalizer rules are:

- Trim leading `/` from configured prefix and caller key.
- Collapse repeated `/` between segments.
- Preserve a single trailing slash only in the stored prefix internally.
- Reject empty final key.
- Reject any path segment exactly equal to `..`.

- [ ] **Step 4: Implement SDK client wrapper**

In `services/vision-service/src/cos.rs`, add:

```rust
#[derive(Clone)]
pub struct SdkCosObjectClient {
    inner: ObjectClient,
}

impl SdkCosObjectClient {
    pub fn from_config(config: &CosConfig, credentials: CosCredentials) -> Result<Self, CosError> {
        let mut sdk_config = SdkCosConfig::new(
            credentials.secret_id().to_string(),
            credentials.secret_key().to_string(),
            config.region.clone().unwrap_or_default(),
            config.bucket.clone().unwrap_or_default(),
        )
        .with_timeout(Duration::from_secs(config.timeout_secs))
        .with_https(config.use_https);
        if let Some(domain) = config.domain.as_deref() {
            sdk_config = sdk_config.with_domain(domain.to_string());
        }
        sdk_config.validate().map_err(|error| CosError::SdkConfig(error.to_string()))?;
        Ok(Self { inner: ObjectClient::new(CosClient::new(sdk_config)) })
    }
}

#[async_trait::async_trait]
impl CosObjectClient for SdkCosObjectClient {
    async fn object_exists(&self, key: &str) -> Result<bool, String> {
        self.inner.object_exists(key).await.map_err(|error| error.to_string())
    }

    async fn get_object(&self, key: &str) -> Result<Vec<u8>, String> {
        self.inner.get_object(key).await.map(|response| response.body).map_err(|error| error.to_string())
    }

    async fn get_object_to_file(&self, key: &str, path: &Path) -> Result<(), String> {
        self.inner.get_object_to_file(key, path).await.map_err(|error| error.to_string())
    }
}
```

If `GetObjectResponse` uses a field name other than `body`, inspect `cos-rust-sdk` docs or source during implementation and adjust only this line. Keep the public `CosObjectClient` trait shape unchanged.

- [ ] **Step 5: Export `cos` module**

Modify `services/vision-service/src/lib.rs`:

```rust
pub mod config;
pub mod cos;
pub mod error;
pub mod server;
```

- [ ] **Step 6: Run COS adapter tests to verify they pass**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test cos_adapter --locked
```

Expected: PASS.

- [ ] **Step 7: Commit COS adapter slice**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add Cargo.toml Cargo.lock services/vision-service/Cargo.toml services/vision-service/src/lib.rs services/vision-service/src/cos.rs services/vision-service/tests/cos_adapter.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: add service-local COS object adapter"
```

Expected: commit succeeds.

## Task 4: Wire service startup validation without changing routes

**Files:**

- Modify: `services/vision-service/src/main.rs`
- Modify: `services/vision-service/tests/http_routes.rs`

- [ ] **Step 1: Run existing route regression tests before wiring**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes --locked
```

Expected: PASS. Existing local-file recognition and `/healthz` behavior must already pass before startup wiring.

- [ ] **Step 2: Add startup validation helper tests if needed**

If `main.rs` grows beyond parsing and server startup, move non-IO startup validation into `config.rs` as `ServiceConfig::validate_startup_secrets(get_env)` and add this test to `services/vision-service/tests/config_file.rs`:

```rust
#[test]
fn startup_secret_validation_checks_env_only_when_cos_enabled() {
    let mut config = ServiceConfig::default();
    config.cos.enabled = false;
    config.validate_startup_secrets(|_| Err(std::env::VarError::NotPresent)).unwrap();

    config.cos.enabled = true;
    config.cos.region = Some("ap-guangzhou".to_string());
    config.cos.bucket = Some("edufusion-prod-1234567890".to_string());
    let error = config
        .validate_startup_secrets(|_| Err(std::env::VarError::NotPresent))
        .unwrap_err();

    assert!(error.to_string().contains("EDUFUSION_COS_SECRET_ID"));
}
```

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_file startup_secret_validation_checks_env_only_when_cos_enabled --locked
```

Expected: FAIL until the helper is added. If `main.rs` can call `EnvCosSecretProvider` directly without growing complex logic, skip this helper and document the skip in the commit message body.

- [ ] **Step 3: Wire COS secret validation in startup only when enabled**

Modify `services/vision-service/src/main.rs` so after config parsing and before `run_server`:

```rust
if config.cos.enabled {
    let provider = vision_service::cos::EnvCosSecretProvider::new(std::env::var);
    if let Err(error) = provider.credentials() {
        eprintln!("vision-service: {error}");
        return ExitCode::from(2);
    }
}
```

Do not create a COS client in startup unless needed for validation. Do not touch routes. Do not download OCR models.

- [ ] **Step 4: Run startup and route regression tests**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_file --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes --locked
```

Expected: both PASS.

- [ ] **Step 5: Commit startup wiring slice**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/src/main.rs services/vision-service/src/config.rs services/vision-service/tests/config_file.rs services/vision-service/tests/http_routes.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: validate COS startup secrets"
```

Expected: commit succeeds.

## Task 5: Docker, Compose, and static deployment checks

**Files:**

- Create: `services/vision-service/Dockerfile`
- Create: `services/vision-service/docker-compose.yml`
- Create: `services/vision-service/.env.example`
- Create: `services/vision-service/.gitignore`
- Create: `services/vision-service/config/vision-service.example.toml`
- Create: `services/vision-service/tests/docker_artifacts.rs`

- [ ] **Step 1: Write failing Docker artifact tests**

Create `services/vision-service/tests/docker_artifacts.rs` with:

```rust
use std::path::Path;

#[test]
fn docker_artifacts_exist() {
    for path in [
        "services/vision-service/Dockerfile",
        "services/vision-service/docker-compose.yml",
        "services/vision-service/.env.example",
        "services/vision-service/.gitignore",
        "services/vision-service/config/vision-service.example.toml",
    ] {
        assert!(Path::new(path).exists(), "missing {path}");
    }
}

#[test]
fn compose_uses_config_secret_env_model_and_temp_mounts() {
    let compose = std::fs::read_to_string("services/vision-service/docker-compose.yml").unwrap();

    assert!(compose.contains("/etc/edufusion/vision-service.toml"));
    assert!(compose.contains("/models/ocr:ro"));
    assert!(compose.contains("${EDUFUSION_COS_SECRET_ID}"));
    assert!(compose.contains("${EDUFUSION_COS_SECRET_KEY}"));
    assert!(compose.contains("vision-service-tmp:/tmp/edufusion/vision-service"));
    assert!(compose.contains("dockerfile: services/vision-service/Dockerfile"));
}

#[test]
fn example_config_is_safe_and_docker_oriented() {
    let config = std::fs::read_to_string("services/vision-service/config/vision-service.example.toml").unwrap();

    assert!(config.contains("listen = \"0.0.0.0:3000\""));
    assert!(config.contains("enabled = false"));
    assert!(config.contains("dirs = [\"/models/ocr\"]"));
    assert!(config.contains("use_upstream_cache_fallback = false"));
    assert!(!config.contains("secret_id"));
    assert!(!config.contains("secret_key"));
    assert!(!config.contains("AKID"));
}

#[test]
fn env_example_has_blank_secret_assignments_only() {
    let env = std::fs::read_to_string("services/vision-service/.env.example").unwrap();

    assert!(env.contains("EDUFUSION_COS_SECRET_ID=\n"));
    assert!(env.contains("EDUFUSION_COS_SECRET_KEY=\n"));
    assert!(env.contains("EDUFUSION_OCR_MODEL_DIR=./models/ocr"));
    assert!(!env.contains("AKID"));
}

#[test]
fn local_dot_env_is_ignored() {
    let gitignore = std::fs::read_to_string("services/vision-service/.gitignore").unwrap();

    assert!(gitignore.lines().any(|line| line.trim() == ".env"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test docker_artifacts --locked
```

Expected: FAIL because Docker artifacts do not exist.

- [ ] **Step 3: Add Dockerfile**

Create `services/vision-service/Dockerfile`:

```dockerfile
FROM rust:1-bookworm AS builder
WORKDIR /workspace
COPY . .
RUN cargo build --locked --release -p vision-service

FROM debian:bookworm-slim
RUN useradd --system --create-home --home-dir /nonexistent --shell /usr/sbin/nologin edufusion \
    && mkdir -p /etc/edufusion /tmp/edufusion/vision-service /models/ocr \
    && chown -R edufusion:edufusion /tmp/edufusion
COPY --from=builder /workspace/target/release/vision-service /usr/local/bin/vision-service
COPY services/vision-service/config/vision-service.example.toml /etc/edufusion/vision-service.toml
USER edufusion
EXPOSE 3000
ENTRYPOINT ["vision-service"]
CMD ["--config", "/etc/edufusion/vision-service.toml"]
```

This file must not run model download commands.

- [ ] **Step 4: Add Compose, env example, gitignore, and example config**

Create `services/vision-service/docker-compose.yml`:

```yaml
services:
  vision-service:
    build:
      context: ../..
      dockerfile: services/vision-service/Dockerfile
    command: ["--config", "/etc/edufusion/vision-service.toml"]
    ports:
      - "3000:3000"
    environment:
      EDUFUSION_COS_SECRET_ID: ${EDUFUSION_COS_SECRET_ID}
      EDUFUSION_COS_SECRET_KEY: ${EDUFUSION_COS_SECRET_KEY}
    volumes:
      - ./config/vision-service.example.toml:/etc/edufusion/vision-service.toml:ro
      - ${EDUFUSION_OCR_MODEL_DIR:-./models/ocr}:/models/ocr:ro
      - vision-service-tmp:/tmp/edufusion/vision-service

volumes:
  vision-service-tmp: {}
```

Create `services/vision-service/.env.example`:

```bash
EDUFUSION_COS_SECRET_ID=
EDUFUSION_COS_SECRET_KEY=
EDUFUSION_OCR_MODEL_DIR=./models/ocr
```

Create `services/vision-service/.gitignore`:

```gitignore
.env
```

Create `services/vision-service/config/vision-service.example.toml`:

```toml
[http]
listen = "0.0.0.0:3000"

[cos]
enabled = false
region = "ap-guangzhou"
bucket = "edufusion-prod-1234567890"
input_prefix = "vision/input/"
temp_dir = "/tmp/edufusion/vision-service"
timeout_secs = 30
use_https = true

[models.ocr]
dirs = ["/models/ocr"]
manifest_path = "/models/ocr/manifest.json"
require_sha256 = true
use_platform_defaults = true
use_upstream_cache_fallback = false
```

- [ ] **Step 5: Run Docker artifact tests to verify they pass**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test docker_artifacts --locked
```

Expected: PASS.

- [ ] **Step 6: Run config smoke with example config**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_file --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH cargo run -p vision-service --locked -- --config services/vision-service/config/vision-service.example.toml --listen 127.0.0.1:0
```

Expected for test: PASS. Expected for `cargo run`: service starts and listens on an ephemeral local port until manually interrupted. Because commands must be non-interactive in Jcode, during execution use a bounded shell wrapper that starts it in background, waits for the `listening` line, then kills the process.

- [ ] **Step 7: Commit Docker artifacts slice**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/Dockerfile services/vision-service/docker-compose.yml services/vision-service/.env.example services/vision-service/.gitignore services/vision-service/config/vision-service.example.toml services/vision-service/tests/docker_artifacts.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: add vision service Docker deployment"
```

Expected: commit succeeds.

## Task 6: Documentation and final verification

**Files:**

- Modify: `docs/40-services/vision-service/README.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Update service docs**

Modify `docs/40-services/vision-service/README.md` to document:

- `vision-service --config /path/to/vision-service.toml`.
- `--listen` override precedence.
- `EDUFUSION_VISION_CONFIG` as an optional convenience.
- `[http]`, `[cos]`, and `[models.ocr]` example keys.
- Env-only COS secret variables `EDUFUSION_COS_SECRET_ID` and `EDUFUSION_COS_SECRET_KEY`.
- Docker Compose command:

```bash
cd services/vision-service
cp .env.example .env
docker compose up --build
```

Also state that real `.env` stays uncommitted, OCR models are mounted at `/models/ocr:ro`, and EduFusion runtime does not download OCR models.

- [ ] **Step 2: Link this plan from docs index**

Add one line after the Phase 1.11 design link in `docs/README.md`:

```text
- Phase 1.11 COS, Configuration, and Docker Deployment Implementation Plan: superpowers/plans/2026-07-26-phase1-11-cos-config-docker.md
```

- [ ] **Step 3: Run final verification commands**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt --check
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p fusion-api --test service --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test --workspace --locked
git diff --check
```

Expected: all PASS. `vision-service` tests include config, COS adapter, OCR mapping, Docker static checks, and existing route regressions.

- [ ] **Step 4: Run boundary and safety checks**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH grep -RInE 'secret_id[[:space:]]*=|secret_key[[:space:]]*=|AKID[A-Za-z0-9]{20,}' services/vision-service docs --exclude='*.md' --exclude='*.example' && exit 1 || test $? -eq 1
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH grep -RInE 'franken_ocr::dist::pull|std::env::set_var\([[:space:]]*"FOCR_' services/vision-service crates/fusion-api && exit 1 || test $? -eq 1
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH cargo metadata --format-version 1 --no-deps | jq '.packages[].name' | grep -E 'vision-service|fusion-api|ocr-runtime'
```

Expected: first two commands succeed by finding no forbidden matches. Metadata output includes `vision-service`, `fusion-api`, and `ocr-runtime`.

- [ ] **Step 5: Run markdown link check**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path('docs')
for path in root.rglob('*.md'):
    text = path.read_text()
    for match in re.findall(r'\[[^\]]+\]\(([^)]+)\)', text):
        if '://' in match or match.startswith('#'):
            continue
        target_part = match.split('#')[0]
        if not target_part:
            continue
        target = (path.parent / target_part).resolve()
        if not target.exists():
            raise SystemExit(f'missing link: {path}: {match}')
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 6: Commit docs and closeout**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add docs/40-services/vision-service/README.md docs/README.md
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "docs: document vision service deployment config"
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git status --short
```

Expected: commit succeeds. Final status contains only known unrelated untracked files: `.codegraph/`, `docs/.DS_Store`, and the three `fixtures/ocr/text-region/*.png` files.

## Self-review checklist

Before executing implementation, verify this plan covers the approved spec:

- Runtime config file: Task 1.
- CLI precedence and `EDUFUSION_VISION_CONFIG`: Task 1.
- Env-only COS credentials: Task 3 and Task 4.
- COS adapter boundary under `services/vision-service/src/cos.rs`: Task 3.
- OCR model directory mapping into `ocr-runtime`: Task 2.
- Dockerfile, docker-compose.yml, `.env.example`, and example TOML: Task 5.
- Existing HTTP local-file route regression: Task 4 and Task 6.
- Docs and final acceptance checks: Task 6.
- Non-goals: enforced by Task 6 boundary and safety checks.

Plan execution should use small commits after each task. If any test fails unexpectedly, use the systematic-debugging skill before changing implementation code.
