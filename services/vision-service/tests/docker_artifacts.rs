use std::path::{Path, PathBuf};

fn service_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

#[test]
fn docker_artifacts_exist() {
    for path in [
        "Dockerfile",
        "docker-compose.yml",
        ".env.example",
        ".gitignore",
        "config/vision-service.example.toml",
        "tests/http/vision-service.http",
    ] {
        assert!(service_path(path).exists(), "missing {path}");
    }
}

#[test]
fn http_client_file_covers_public_routes_without_secrets() {
    let http = std::fs::read_to_string(service_path("tests/http/vision-service.http")).unwrap();

    assert!(http.contains("GET {{vision_service_base_url}}/healthz"));
    assert!(http.contains("GET {{vision_service_base_url}}/readyz"));
    assert!(http.contains("POST {{vision_service_base_url}}/v1/answer-sheets:recognize"));
    assert!(http.contains("POST {{vision_service_base_url}}/v1/answer-sheet-regions:recognize"));
    assert!(http.contains("< ../../examples/region-recognition-request.json"));
    assert!(
        !http.contains("< {{"),
        "file includes must use literal relative paths"
    );
    assert!(!http.contains("EDUFUSION_COS_SECRET_ID="));
    assert!(!http.contains("EDUFUSION_COS_SECRET_KEY="));
    assert!(!http.contains("AKID"));
}

#[test]
fn compose_uses_config_secret_env_model_and_temp_mounts() {
    let compose = std::fs::read_to_string(service_path("docker-compose.yml")).unwrap();

    assert!(compose.contains("/etc/edufusion/vision-service.toml"));
    assert!(compose.contains("/models/ocr:ro"));
    assert!(compose.contains("${EDUFUSION_COS_SECRET_ID}"));
    assert!(compose.contains("${EDUFUSION_COS_SECRET_KEY}"));
    assert!(compose.contains("vision-service-tmp:/tmp/edufusion/vision-service"));
    assert!(compose.contains("dockerfile: services/vision-service/Dockerfile"));
}

#[test]
fn docker_build_enables_franken_ocr_feature() {
    let dockerfile = std::fs::read_to_string(service_path("Dockerfile")).unwrap();

    assert!(dockerfile
        .contains("cargo build --locked --release -p vision-service --features franken-ocr"));
}

#[test]
fn cargo_default_features_do_not_enable_franken_ocr() {
    let manifest = std::fs::read_to_string(service_path("Cargo.toml")).unwrap();

    assert!(manifest.contains("default = []"));
    assert!(manifest.contains("franken-ocr = [\"ocr-runtime/franken-ocr\"]"));
}

#[test]
fn example_config_is_safe_and_docker_oriented() {
    let config =
        std::fs::read_to_string(service_path("config/vision-service.example.toml")).unwrap();

    assert!(config.contains("listen = \"0.0.0.0:3000\""));
    assert!(config.contains("enabled = false"));
    assert!(config.contains("dirs = [\"/models/ocr\"]"));
    assert!(config.contains("use_upstream_cache_fallback = false"));
    assert!(!config.contains("secret_id"));
    assert!(!config.contains("secret_key"));
    assert!(!config.contains("AKID"));
}

#[test]
fn env_example_names_secrets_without_assigning_them() {
    let env = std::fs::read_to_string(service_path(".env.example")).unwrap();
    let secret_id_assignment = format!("{}=", "EDUFUSION_COS_SECRET_ID");
    let secret_key_assignment = format!("{}=", "EDUFUSION_COS_SECRET_KEY");

    assert!(env.contains("EDUFUSION_COS_SECRET_ID"));
    assert!(env.contains("EDUFUSION_COS_SECRET_KEY"));
    assert!(!env.contains(&secret_id_assignment));
    assert!(!env.contains(&secret_key_assignment));
    assert!(env.contains("EDUFUSION_OCR_MODEL_DIR=./models/ocr"));
    assert!(!env.contains("AKID"));
}

#[test]
fn local_dot_env_is_ignored() {
    let gitignore = std::fs::read_to_string(service_path(".gitignore")).unwrap();

    assert!(gitignore.lines().any(|line| line.trim() == ".env"));
}
