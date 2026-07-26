use std::path::Path;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use vision_service::config::CosConfig;
use vision_service::cos::{CosObjectClient, CosObjectStore};

#[derive(Clone, Default)]
struct RecordingCosClient {
    puts: Arc<Mutex<Vec<(String, Vec<u8>)>>>,
}

impl RecordingCosClient {
    fn puts(&self) -> Vec<(String, Vec<u8>)> {
        self.puts.lock().unwrap().clone()
    }
}

#[async_trait]
impl CosObjectClient for RecordingCosClient {
    async fn object_exists(&self, _key: &str) -> Result<bool, String> {
        Ok(false)
    }

    async fn get_object(&self, _key: &str) -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }

    async fn get_object_to_file(&self, _key: &str, _path: &Path) -> Result<(), String> {
        Ok(())
    }

    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.puts
            .lock()
            .unwrap()
            .push((key.to_string(), bytes.to_vec()));
        Ok(())
    }
}

#[tokio::test]
async fn put_object_uses_normalized_prefixed_key() {
    let client = RecordingCosClient::default();
    let store = CosObjectStore::from_client(cos_config_with_prefix("/vision//"), client.clone());

    store.put_object("/archive//a.png", b"png").await.unwrap();

    assert_eq!(
        client.puts(),
        vec![("vision/archive/a.png".to_string(), b"png".to_vec())]
    );
}

#[tokio::test]
async fn put_object_rejects_parent_segments() {
    let client = RecordingCosClient::default();
    let store = CosObjectStore::from_client(cos_config_with_prefix("vision"), client.clone());

    let error = store.put_object("../bad.png", b"png").await.unwrap_err();

    assert!(error.to_string().contains(".."));
    assert!(client.puts().is_empty());
}

#[tokio::test]
async fn get_object_still_uses_input_prefix() {
    #[derive(Clone, Default)]
    struct ReadingClient(Arc<Mutex<Vec<String>>>);

    #[async_trait]
    impl CosObjectClient for ReadingClient {
        async fn object_exists(&self, _key: &str) -> Result<bool, String> {
            Ok(false)
        }

        async fn get_object(&self, key: &str) -> Result<Vec<u8>, String> {
            self.0.lock().unwrap().push(key.to_string());
            Ok(Vec::new())
        }

        async fn get_object_to_file(&self, _key: &str, _path: &Path) -> Result<(), String> {
            Ok(())
        }

        async fn put_object(&self, _key: &str, _bytes: &[u8]) -> Result<(), String> {
            Ok(())
        }
    }

    let client = ReadingClient::default();
    let observed = client.0.clone();
    let store = CosObjectStore::from_client(cos_config_with_prefix("vision-input"), client);

    store.get_object("sheets/a.png").await.unwrap();

    assert_eq!(&*observed.lock().unwrap(), &["vision-input/sheets/a.png"]);
}

fn cos_config_with_prefix(prefix: &str) -> CosConfig {
    CosConfig {
        enabled: true,
        region: Some("ap-shanghai".to_string()),
        bucket: Some("bucket-123".to_string()),
        input_prefix: prefix.to_string(),
        temp_dir: std::env::temp_dir(),
        timeout_secs: 30,
        use_https: true,
        domain: None,
    }
}
