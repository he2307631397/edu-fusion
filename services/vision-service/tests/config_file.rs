use std::net::SocketAddr;
use std::path::PathBuf;

use vision_service::config::ServiceConfig;

fn temp_config(contents: &str) -> tempfile::NamedTempFile {
    let file = tempfile::NamedTempFile::new().unwrap();
    std::fs::write(file.path(), contents).unwrap();
    file
}

#[test]
fn service_config_uses_binary_defaults_without_args() {
    let config = ServiceConfig::from_args_and_env(["vision-service"], |_| None).unwrap();

    assert_eq!(
        config.http.listen,
        "127.0.0.1:3000".parse::<SocketAddr>().unwrap()
    );
    assert!(!config.cos.enabled);
    assert_eq!(config.cos.input_prefix, "");
    assert_eq!(config.cos.timeout_secs, 30);
    assert!(config.cos.use_https);
    assert!(config.models.ocr.use_platform_defaults);
    assert!(config.models.ocr.use_upstream_cache_fallback);
    assert!(config.region_recognition.enabled);
}

#[test]
fn region_recognition_pdf_defaults_are_set() {
    let config =
        vision_service::config::ServiceConfig::from_args_and_env(["vision-service"], |_| None)
            .expect("default config");

    assert_eq!(config.region_recognition.pdf_page_number, 1);
    assert_eq!(config.region_recognition.pdf_dpi, 300);
}

#[test]
fn region_recognition_ocr_startup_defaults_are_set() {
    let config =
        vision_service::config::ServiceConfig::from_args_and_env(["vision-service"], |_| None)
            .expect("default config");

    assert_eq!(
        config.region_recognition.ocr_region_timeout_ms,
        10 * 60 * 1000
    );
    assert!(config.region_recognition.ocr_warmup_on_startup);
    assert_eq!(
        config.region_recognition.ocr_warmup_timeout_ms,
        15 * 60 * 1000
    );
}

#[test]
fn config_file_overrides_region_recognition_pdf_render_options() {
    let file = tempfile::NamedTempFile::new().expect("temp config");
    std::fs::write(
        file.path(),
        r#"
[region_recognition]
enabled = false
pdf_page_number = 2
pdf_dpi = 300
"#,
    )
    .expect("write config");

    let config = vision_service::config::ServiceConfig::from_args_and_env(
        [
            "vision-service".to_string(),
            "--config".to_string(),
            file.path().display().to_string(),
        ],
        |_| None,
    )
    .expect("config parses");

    assert_eq!(config.region_recognition.pdf_page_number, 2);
    assert_eq!(config.region_recognition.pdf_dpi, 300);
}

#[test]
fn config_file_overrides_region_recognition_ocr_startup_options() {
    let file = tempfile::NamedTempFile::new().expect("temp config");
    std::fs::write(
        file.path(),
        r#"
[region_recognition]
enabled = false
ocr_region_timeout_ms = 120000
ocr_warmup_on_startup = false
ocr_warmup_timeout_ms = 180000
"#,
    )
    .expect("write config");

    let config = vision_service::config::ServiceConfig::from_args_and_env(
        [
            "vision-service".to_string(),
            "--config".to_string(),
            file.path().display().to_string(),
        ],
        |_| None,
    )
    .expect("config parses");

    assert_eq!(config.region_recognition.ocr_region_timeout_ms, 120000);
    assert!(!config.region_recognition.ocr_warmup_on_startup);
    assert_eq!(config.region_recognition.ocr_warmup_timeout_ms, 180000);
}

#[test]
fn service_config_loads_toml_and_cli_listen_wins() {
    let file = temp_config(
        r#"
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
"#,
    );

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

    assert_eq!(
        config.http.listen,
        "127.0.0.1:3001".parse::<SocketAddr>().unwrap()
    );
    assert!(config.cos.enabled);
    assert_eq!(config.cos.region.as_deref(), Some("ap-guangzhou"));
    assert_eq!(
        config.cos.bucket.as_deref(),
        Some("edufusion-prod-1234567890")
    );
    assert_eq!(config.cos.input_prefix, "vision/input/");
    assert_eq!(config.cos.timeout_secs, 15);
    assert!(!config.cos.use_https);
    assert_eq!(config.cos.domain.as_deref(), Some("cos.internal"));
    assert_eq!(config.models.ocr.dirs, vec![PathBuf::from("/models/ocr")]);
    assert_eq!(
        config.models.ocr.manifest_path,
        Some(PathBuf::from("/models/ocr/manifest.json"))
    );
    assert!(config.models.ocr.require_sha256);
    assert!(!config.models.ocr.use_platform_defaults);
    assert!(!config.models.ocr.use_upstream_cache_fallback);
}

#[test]
fn docker_example_config_enables_cos_by_default() {
    let config = ServiceConfig::from_toml_file(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/config/vision-service.example.toml"
    )))
    .expect("example config parses");

    assert!(
        config.cos.enabled,
        "Docker image default config should enable COS so object-source region recognition does not use the disabled default router"
    );
}

#[test]
fn config_path_can_come_from_environment() {
    let file = temp_config("[http]\nlisten = \"127.0.0.1:3111\"\n");

    let config = ServiceConfig::from_args_and_env(["vision-service"], |name| {
        (name == "EDUFUSION_VISION_CONFIG").then(|| file.path().to_string_lossy().to_string())
    })
    .unwrap();

    assert_eq!(
        config.http.listen,
        "127.0.0.1:3111".parse::<SocketAddr>().unwrap()
    );
}

#[test]
fn default_config_path_is_loaded_when_cli_and_env_are_absent() {
    let file = temp_config(
        r#"
[http]
listen = "127.0.0.1:3222"

[region_recognition]
enabled = false
"#,
    );

    let config = ServiceConfig::from_args_env_and_default_config(
        ["vision-service"],
        |_| None,
        Some(file.path().to_path_buf()),
    )
    .unwrap();

    assert_eq!(
        config.http.listen,
        "127.0.0.1:3222".parse::<SocketAddr>().unwrap()
    );
    assert!(!config.region_recognition.enabled);
}

#[test]
fn default_config_path_is_ignored_when_env_config_is_set() {
    let default_file = temp_config(
        r#"
[http]
listen = "127.0.0.1:3222"

[region_recognition]
enabled = false
"#,
    );
    let env_file = temp_config(
        r#"
[http]
listen = "127.0.0.1:3333"

[region_recognition]
enabled = false
"#,
    );

    let config = ServiceConfig::from_args_env_and_default_config(
        ["vision-service"],
        |name| {
            (name == "EDUFUSION_VISION_CONFIG")
                .then(|| env_file.path().to_string_lossy().to_string())
        },
        Some(default_file.path().to_path_buf()),
    )
    .unwrap();

    assert_eq!(
        config.http.listen,
        "127.0.0.1:3333".parse::<SocketAddr>().unwrap()
    );
}

#[test]
fn default_config_path_is_ignored_when_cli_config_is_set() {
    let default_file = temp_config(
        r#"
[http]
listen = "127.0.0.1:3222"

[region_recognition]
enabled = false
"#,
    );
    let cli_file = temp_config(
        r#"
[http]
listen = "127.0.0.1:3444"

[region_recognition]
enabled = false
"#,
    );

    let config = ServiceConfig::from_args_env_and_default_config(
        [
            "vision-service".to_string(),
            "--config".to_string(),
            cli_file.path().display().to_string(),
        ],
        |_| None,
        Some(default_file.path().to_path_buf()),
    )
    .unwrap();

    assert_eq!(
        config.http.listen,
        "127.0.0.1:3444".parse::<SocketAddr>().unwrap()
    );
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
        [
            "vision-service",
            "--config",
            disabled.path().to_str().unwrap(),
        ],
        |_| None,
    )
    .unwrap();

    let enabled = temp_config("[cos]\nenabled = true\nregion = \"ap-guangzhou\"\n");
    let error = ServiceConfig::from_args_and_env(
        [
            "vision-service",
            "--config",
            enabled.path().to_str().unwrap(),
        ],
        |_| None,
    )
    .unwrap_err();

    assert!(error
        .to_string()
        .contains("cos.bucket is required when cos.enabled = true"));
}

#[test]
fn config_debug_does_not_contain_secret_field_names() {
    let debug = format!("{:?}", ServiceConfig::default());

    assert!(!debug.contains("secret_id"));
    assert!(!debug.contains("secret_key"));
}

#[test]
fn startup_secret_validation_checks_env_only_when_cos_enabled() {
    let mut config = ServiceConfig::default();
    config.cos.enabled = false;
    config
        .validate_startup_secrets(|_| Err(std::env::VarError::NotPresent))
        .unwrap();

    config.cos.enabled = true;
    config.cos.region = Some("ap-guangzhou".to_string());
    config.cos.bucket = Some("edufusion-prod-1234567890".to_string());
    let error = config
        .validate_startup_secrets(|_| Err(std::env::VarError::NotPresent))
        .unwrap_err();

    assert!(error.to_string().contains("EDUFUSION_COS_SECRET_ID"));
}
