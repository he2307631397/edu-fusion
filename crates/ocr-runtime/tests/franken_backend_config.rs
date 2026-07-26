#![cfg(feature = "franken-ocr")]

use fusion_core::FusionErrorKind;
use ocr_runtime::{FrankenModelSource, FrankenOcrBackend, FrankenOcrConfig, OcrBackend};
use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("edufusion-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp root");
    root
}

fn env_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(|| Mutex::new(()))
}

#[test]
fn explicit_missing_model_fails_closed() {
    let error = FrankenOcrBackend::new(FrankenOcrConfig::explicit_model(PathBuf::from(
        "/definitely/missing/unlimited-ocr.v0.7.0.int8.focrq",
    )))
    .expect_err("missing explicit model should fail closed");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR model file does not exist"));
}

#[test]
fn environment_config_fails_when_focr_model_path_is_unset() {
    let _guard = env_lock().lock().expect("lock environment mutation");
    std::env::remove_var("FOCR_MODEL_PATH");

    let error = FrankenOcrConfig::from_environment()
        .expect_err("missing FOCR_MODEL_PATH should fail closed");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("FOCR_MODEL_PATH is not set"));
}

#[test]
fn environment_config_fails_when_focr_model_path_is_missing() {
    let _guard = env_lock().lock().expect("lock environment mutation");
    std::env::set_var(
        "FOCR_MODEL_PATH",
        "/definitely/missing/unlimited-ocr.v0.7.0.int8.focrq",
    );

    let error = FrankenOcrConfig::from_environment()
        .expect_err("missing FOCR_MODEL_PATH should fail closed");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR model file does not exist"));
}

#[test]
fn present_placeholder_model_constructs_backend_without_ocr_engine_call() {
    let root = temp_root("franken-backend-placeholder");
    let model_path = root.join("unlimited-ocr.v0.7.0.int8.focrq");
    fs::write(&model_path, b"placeholder model metadata only").expect("write placeholder model");

    let backend = FrankenOcrBackend::new(FrankenOcrConfig::explicit_model(model_path.clone()))
        .expect("present placeholder model should resolve metadata only");

    assert_eq!(backend.backend_id(), "franken-ocr");
    assert_eq!(backend.model_file().path, model_path);
    assert_eq!(backend.resolved_model_path(), backend.model_file().path);
    assert_eq!(backend.model_file().model_id, "explicit");
}

#[test]
fn registry_default_model_config_resolves_via_registry_roots() {
    let root = temp_root("franken-backend-registry-default");
    let model_path = root.join("unlimited-ocr.v0.7.0.int8.focrq");
    fs::write(&model_path, b"placeholder model metadata only").expect("write placeholder model");

    let mut config = FrankenOcrConfig::registry_default_model();
    assert_eq!(
        config.model_source,
        FrankenModelSource::RegistryModel {
            model_id: "unlimited-ocr".to_string(),
            quant: "int8".to_string(),
        }
    );
    assert_eq!(config.backend_id, "franken-ocr");
    config.registry.roots = vec![root];
    config.backend_id = "franken-ocr-test".to_string();

    let backend = FrankenOcrBackend::new(config).expect("registry default model should resolve");

    assert_eq!(backend.backend_id(), "franken-ocr-test");
    assert_eq!(backend.resolved_model_path(), model_path.as_path());
    assert_eq!(backend.model_file().model_id, "unlimited-ocr");
    assert_eq!(backend.model_file().quant, "int8");
}

#[test]
fn environment_source_config_resolves_focr_model_path() {
    let _guard = env_lock().lock().expect("lock environment mutation");
    let root = temp_root("franken-backend-environment-source");
    let model_path = root.join("unlimited-ocr.v0.7.0.int8.focrq");
    fs::write(&model_path, b"placeholder model metadata only").expect("write placeholder model");
    std::env::set_var("FOCR_MODEL_PATH", &model_path);

    let config = FrankenOcrConfig::from_environment().expect("environment model should resolve");
    assert_eq!(config.model_source, FrankenModelSource::Environment);
    let backend = FrankenOcrBackend::new(config).expect("environment model backend should resolve");

    assert_eq!(backend.resolved_model_path(), model_path.as_path());
}
