#![cfg(feature = "franken-ocr")]

use fusion_core::FusionErrorKind;
use ocr_runtime::{
    FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus, FrankenModelVerification,
};
use std::fs;
use std::path::PathBuf;

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("edufusion-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp root");
    root
}

#[test]
fn reports_missing_model_with_searched_roots() {
    let root = temp_root("missing-franken-model");
    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig {
        roots: vec![root.clone()],
        manifest_path: None,
        require_sha256: false,
    });

    let status = registry.status("unlimited-ocr", "int8");

    assert_eq!(
        status,
        FrankenModelStatus::Missing {
            model_id: "unlimited-ocr".to_string(),
            quant: "int8".to_string(),
            searched_roots: vec![root],
        }
    );
}

#[test]
fn accepts_explicit_existing_model_as_present_unchecked_without_manifest() {
    let root = temp_root("present-franken-model");
    let model_path = root.join("unlimited-ocr.v0.7.0.int8.focrq");
    fs::write(&model_path, b"not a real model but present").expect("write model placeholder");

    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig {
        roots: vec![root],
        manifest_path: None,
        require_sha256: false,
    });

    let model = registry
        .resolve_explicit_model(model_path.clone())
        .expect("present model accepted");

    assert_eq!(model.path, model_path);
    assert_eq!(
        model.verification,
        FrankenModelVerification::PresentUnchecked
    );
}

#[test]
fn rejects_explicit_missing_model() {
    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig::default());

    let error = registry
        .resolve_explicit_model(PathBuf::from("/definitely/missing/unlimited-ocr.focrq"))
        .expect_err("missing model should fail closed");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR model file does not exist"));
}
