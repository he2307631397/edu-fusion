use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use cos_rust_sdk::{Config as TencentCosConfig, CosClient, ObjectClient};

use crate::config::CosConfig;

pub const SECRET_ID_ENV: &str = "EDUFUSION_COS_SECRET_ID";
pub const SECRET_KEY_ENV: &str = "EDUFUSION_COS_SECRET_KEY";

#[derive(Clone)]
pub struct EnvCosSecretProvider<F = fn(&str) -> Option<String>> {
    env: F,
}

impl EnvCosSecretProvider<fn(&str) -> Option<String>> {
    pub fn from_process_env() -> Self {
        Self::new(|name| std::env::var(name).ok())
    }
}

impl<F> EnvCosSecretProvider<F>
where
    F: Fn(&str) -> Option<String>,
{
    pub fn new(env: F) -> Self {
        Self { env }
    }

    pub fn credentials(&self) -> Result<CosCredentials, CosAdapterError> {
        let id_value = (self.env)(SECRET_ID_ENV)
            .filter(|value| !value.trim().is_empty())
            .ok_or(CosAdapterError::MissingEnv(SECRET_ID_ENV))?;
        let key_value = (self.env)(SECRET_KEY_ENV)
            .filter(|value| !value.trim().is_empty())
            .ok_or(CosAdapterError::MissingEnv(SECRET_KEY_ENV))?;
        Ok(CosCredentials::new(id_value, key_value))
    }
}

#[derive(Clone)]
pub struct CosCredentials(String, String);

impl CosCredentials {
    pub fn new(id_value: String, key_value: String) -> Self {
        Self(id_value, key_value)
    }

    pub fn secret_id(&self) -> &str {
        &self.0
    }

    pub fn secret_key(&self) -> &str {
        &self.1
    }
}

impl fmt::Debug for CosCredentials {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CosCredentials")
            .field("secret_id", &"<redacted>")
            .field("secret_key", &"<redacted>")
            .finish()
    }
}

#[derive(Debug)]
pub enum CosAdapterError {
    MissingEnv(&'static str),
    InvalidKey(String),
    Sdk(String),
}

impl fmt::Display for CosAdapterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingEnv(name) => write!(f, "missing required COS environment variable {name}"),
            Self::InvalidKey(message) => write!(f, "{message}"),
            Self::Sdk(message) => write!(f, "COS SDK error: {message}"),
        }
    }
}

impl std::error::Error for CosAdapterError {}

#[async_trait]
pub trait CosObjectClient: Send + Sync + Clone + 'static {
    async fn object_exists(&self, key: &str) -> Result<bool, String>;
    async fn get_object(&self, key: &str) -> Result<Vec<u8>, String>;
    async fn get_object_to_file(&self, key: &str, path: &Path) -> Result<(), String>;
    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String>;
}

#[derive(Clone)]
pub struct TencentCosObjectClient {
    inner: Arc<ObjectClient>,
}

impl TencentCosObjectClient {
    pub fn new(config: &CosConfig, credentials: CosCredentials) -> Result<Self, CosAdapterError> {
        let region = config
            .region
            .as_deref()
            .ok_or_else(|| CosAdapterError::Sdk("COS region is required".to_string()))?;
        let bucket = config
            .bucket
            .as_deref()
            .ok_or_else(|| CosAdapterError::Sdk("COS bucket is required".to_string()))?;
        let mut sdk_config = TencentCosConfig::new(
            credentials.secret_id().to_string(),
            credentials.secret_key().to_string(),
            region.to_string(),
            bucket.to_string(),
        )
        .with_timeout(Duration::from_secs(config.timeout_secs))
        .with_https(config.use_https);
        if let Some(domain) = &config.domain {
            sdk_config = sdk_config.with_domain(domain.clone());
        }
        let cos_client =
            CosClient::new(sdk_config).map_err(|error| CosAdapterError::Sdk(error.to_string()))?;
        Ok(Self {
            inner: Arc::new(ObjectClient::new(cos_client)),
        })
    }
}

#[async_trait]
impl CosObjectClient for TencentCosObjectClient {
    async fn object_exists(&self, key: &str) -> Result<bool, String> {
        self.inner
            .object_exists(key)
            .await
            .map_err(|error| error.to_string())
    }

    async fn get_object(&self, key: &str) -> Result<Vec<u8>, String> {
        self.inner
            .get_object(key)
            .await
            .map(|response| response.data)
            .map_err(|error| error.to_string())
    }

    async fn get_object_to_file(&self, key: &str, path: &Path) -> Result<(), String> {
        self.inner
            .get_object_to_file(key, path)
            .await
            .map_err(|error| error.to_string())
    }

    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.inner
            .put_object(key, bytes.to_vec(), Some("application/octet-stream"))
            .await
            .map(|_| ())
            .map_err(|error| error.to_string())
    }
}

#[derive(Clone)]
pub struct CosObjectStore<C> {
    config: CosConfig,
    client: C,
}

impl<C> CosObjectStore<C>
where
    C: CosObjectClient,
{
    pub fn from_client(config: CosConfig, client: C) -> Self {
        Self { config, client }
    }

    pub async fn object_exists(&self, key: &str) -> Result<bool, CosAdapterError> {
        let key = self.prefixed_key(key)?;
        self.client
            .object_exists(&key)
            .await
            .map_err(CosAdapterError::Sdk)
    }

    pub async fn get_object(&self, key: &str) -> Result<Vec<u8>, CosAdapterError> {
        let key = self.prefixed_key(key)?;
        self.client
            .get_object(&key)
            .await
            .map_err(CosAdapterError::Sdk)
    }

    pub async fn get_object_to_file(&self, key: &str, path: &Path) -> Result<(), CosAdapterError> {
        let key = self.prefixed_key(key)?;
        self.client
            .get_object_to_file(&key, path)
            .await
            .map_err(CosAdapterError::Sdk)
    }

    pub async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), CosAdapterError> {
        let key = self.prefixed_key(key)?;
        self.client
            .put_object(&key, bytes)
            .await
            .map_err(CosAdapterError::Sdk)
    }

    fn prefixed_key(&self, key: &str) -> Result<String, CosAdapterError> {
        normalize_object_key(&self.config.input_prefix, key)
    }
}

pub type ProcessCosObjectStore = CosObjectStore<TencentCosObjectClient>;

impl ProcessCosObjectStore {
    pub fn from_process_env(config: CosConfig) -> Result<Self, CosAdapterError> {
        let credentials = EnvCosSecretProvider::from_process_env().credentials()?;
        let client = TencentCosObjectClient::new(&config, credentials)?;
        Ok(Self::from_client(config, client))
    }
}

fn normalize_object_key(prefix: &str, key: &str) -> Result<String, CosAdapterError> {
    let prefix = normalize_path_component(prefix)?;
    let key = normalize_path_component(key)?;
    if prefix.is_empty() {
        Ok(key)
    } else if key.is_empty() {
        Ok(prefix)
    } else {
        Ok(format!("{prefix}/{key}"))
    }
}

fn normalize_path_component(value: &str) -> Result<String, CosAdapterError> {
    let trimmed = value.trim_matches('/');
    if trimmed.is_empty() {
        return Ok(String::new());
    }
    let mut segments = Vec::new();
    for segment in trimmed.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(CosAdapterError::InvalidKey(
                "COS object key must not contain '..' segments".to_string(),
            ));
        }
        segments.push(segment);
    }
    Ok(segments.join("/"))
}
