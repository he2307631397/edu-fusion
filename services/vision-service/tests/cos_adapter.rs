use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use vision_service::config::CosConfig;
use vision_service::cos::{CosObjectClient, CosObjectStore, EnvCosSecretProvider};

#[test]
fn env_secret_provider_reads_only_expected_env_names() {
    let provider = EnvCosSecretProvider::new(|name| match name {
        "EDUFUSION_COS_SECRET_ID" => Some("id-value".to_string()),
        "EDUFUSION_COS_SECRET_KEY" => Some("key-value".to_string()),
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
    let provider = EnvCosSecretProvider::new(|_| None);

    let error = provider.credentials().unwrap_err();

    assert!(error.to_string().contains("EDUFUSION_COS_SECRET_ID"));
    let id_assignment = ["secret_id", "="].concat();
    let key_assignment = ["secret_key", "="].concat();
    assert!(!error.to_string().contains(&id_assignment));
    assert!(!error.to_string().contains(&key_assignment));
}

#[tokio::test]
async fn object_store_normalizes_prefix_and_keys_for_fake_client() {
    let fake = FakeObjectClient::default();
    fake.insert("vision/input/papers/a.png", b"image-bytes".to_vec());
    let store = CosObjectStore::from_client(
        CosConfig {
            enabled: true,
            region: Some("ap-guangzhou".to_string()),
            bucket: Some("edufusion-prod-1234567890".to_string()),
            input_prefix: "vision/input/".to_string(),
            temp_dir: PathBuf::from("/tmp/edufusion/vision-service"),
            timeout_secs: 30,
            use_https: true,
            domain: None,
        },
        fake.clone(),
    );

    assert!(store.object_exists("/papers/a.png").await.unwrap());
    assert_eq!(
        store.get_object("papers/a.png").await.unwrap(),
        b"image-bytes".to_vec()
    );
    assert_eq!(
        fake.keys(),
        vec![
            "vision/input/papers/a.png".to_string(),
            "vision/input/papers/a.png".to_string()
        ]
    );
}

#[tokio::test]
async fn object_store_rejects_parent_directory_key_segments() {
    let store = CosObjectStore::from_client(CosConfig::default(), FakeObjectClient::default());

    let error = store.object_exists("../private/a.png").await.unwrap_err();

    assert!(error
        .to_string()
        .contains("COS object key must not contain '..'"));
}

#[tokio::test]
async fn get_object_to_file_delegates_normalized_key_and_path() {
    let fake = FakeObjectClient::default();
    fake.insert("input/a.txt", b"abc".to_vec());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.txt");
    let store = CosObjectStore::from_client(
        CosConfig {
            input_prefix: "input".to_string(),
            ..CosConfig::default()
        },
        fake.clone(),
    );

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

    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.calls.lock().unwrap().push(key.to_string());
        self.objects
            .lock()
            .unwrap()
            .insert(key.to_string(), bytes.to_vec());
        Ok(())
    }
}
