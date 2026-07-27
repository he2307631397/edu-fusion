#![cfg(feature = "franken-ocr")]

use std::path::PathBuf;

use ocr_runtime::FrankenModelDeploymentConfig;
use vision_service::config::{OcrModelConfig, ServiceConfig};

#[test]
fn ocr_model_config_maps_to_existing_deployment_policy() {
    let config = OcrModelConfig {
        dirs: vec![
            PathBuf::from("/models/ocr"),
            PathBuf::from("/srv/models/ocr"),
        ],
        manifest_path: Some(PathBuf::from("/models/ocr/manifest.json")),
        require_sha256: true,
        use_platform_defaults: false,
        use_upstream_cache_fallback: false,
        download_enabled: false,
    };

    let deployment = config.to_franken_deployment_config();

    assert_eq!(
        deployment.explicit_roots,
        vec![
            PathBuf::from("/models/ocr"),
            PathBuf::from("/srv/models/ocr")
        ]
    );
    assert_eq!(
        deployment.manifest_path,
        Some(PathBuf::from("/models/ocr/manifest.json"))
    );
    assert!(deployment.require_sha256);
    assert!(!deployment.use_platform_defaults);
    assert!(!deployment.use_upstream_cache_fallback);
    assert_eq!(
        deployment.env_model_dirs,
        FrankenModelDeploymentConfig::default().env_model_dirs,
        "existing EDUFUSION_OCR_MODEL_DIR behavior stays unchanged"
    );
}

#[test]
fn default_service_config_preserves_local_development_fallbacks() {
    let deployment: FrankenModelDeploymentConfig = ServiceConfig::default()
        .models
        .ocr
        .to_franken_deployment_config();

    assert!(deployment.explicit_roots.is_empty());
    assert_eq!(
        deployment.env_model_dirs,
        FrankenModelDeploymentConfig::default().env_model_dirs
    );
    assert!(deployment.use_platform_defaults);
    assert!(deployment.use_upstream_cache_fallback);
    assert!(!deployment.require_sha256);
}
