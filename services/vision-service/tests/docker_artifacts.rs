use std::path::{Path, PathBuf};

fn service_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn repo_path(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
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
fn root_deploy_module_contains_initial_vision_service_layout() {
    for path in [
        "deploy/vision-service/README.md",
        "deploy/vision-service/docker-compose.prod.yml",
        "deploy/vision-service/.env.example",
        "deploy/vision-service/config/vision-service.prod.toml",
        "deploy/vision-service/data/models/ocr/.gitkeep",
        "deploy/vision-service/data/tmp/.gitkeep",
        "deploy/vision-service/scripts/init-server-layout.sh",
    ] {
        assert!(repo_path(path).exists(), "missing {path}");
    }
}

#[test]
fn root_deploy_module_documents_safe_docker_hub_server_flow() {
    let readme = std::fs::read_to_string(repo_path("deploy/vision-service/README.md")).unwrap();
    let env = std::fs::read_to_string(repo_path("deploy/vision-service/.env.example")).unwrap();
    let script = std::fs::read_to_string(repo_path(
        "deploy/vision-service/scripts/init-server-layout.sh",
    ))
    .unwrap();

    for required in [
        "/opt/edufusion/vision-service",
        "dcm4chee/edufusion:tagname",
        "EDUFUSION_VISION_CONFIG_FILE=/opt/edufusion/vision-service/config/vision-service.prod.toml",
        "EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/vision-service/data/models/ocr",
        "EDUFUSION_VISION_TMP_DIR=/opt/edufusion/vision-service/data/tmp",
        "~/.cache/franken_ocr/models",
        "COS is enabled in `config/vision-service.prod.toml`, not by a startup command environment variable",
        "[region_recognition]",
        "docker compose -f docker-compose.prod.yml pull",
    ] {
        assert!(readme.contains(required), "deploy README must mention {required}");
    }

    assert!(env.contains("EDUFUSION_VISION_SERVICE_IMAGE=dcm4chee/edufusion:tagname"));
    assert!(env.contains("COS is enabled by [cos].enabled in config/vision-service.prod.toml"));
    assert!(script.contains("install -m 0600"));
    assert!(script.contains("does not write secrets"));
    let docker_token_prefix = format!("{}{}", "dckr", "_pat_");
    assert!(!readme.contains(&docker_token_prefix));
    assert!(!env.contains(&docker_token_prefix));
    assert!(!script.contains(&docker_token_prefix));
    assert!(!env.contains("AKID"));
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
fn cargo_default_features_enable_franken_ocr_for_service_deployments() {
    let manifest = std::fs::read_to_string(service_path("Cargo.toml")).unwrap();

    assert!(manifest.contains("default = [\"franken-ocr\"]"));
    assert!(manifest.contains("franken-ocr = [\"ocr-runtime/franken-ocr\"]"));
}

#[test]
fn example_config_is_safe_and_docker_oriented() {
    let config =
        std::fs::read_to_string(service_path("config/vision-service.example.toml")).unwrap();

    assert!(config.contains("listen = \"0.0.0.0:3000\""));
    assert!(config.contains("enabled = false"));
    assert!(config.contains("COS is enabled from TOML, not from a startup environment variable"));
    assert!(config.contains("Keep this false unless"));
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
    assert!(env.contains("COS is enabled by [cos].enabled in the mounted TOML config, not by .env"));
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

#[test]
fn root_dockerignore_excludes_large_and_sensitive_build_context_paths() {
    let dockerignore = std::fs::read_to_string(repo_path(".dockerignore")).unwrap();
    let ignored: Vec<_> = dockerignore
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();

    for required in ["target", ".git", "services/vision-service/.env"] {
        assert!(
            ignored.contains(&required),
            "root .dockerignore must exclude {required}"
        );
    }
}

#[test]
fn docs_cover_cloud_franken_docker_compose_deployment() {
    let docs = std::fs::read_to_string(repo_path("docs/40-services/vision-service/README.md"))
        .unwrap();

    for required in [
        "Cloud server Franken OCR deployment",
        "franken_ocr",
        "asupersync",
        "/opt/edufusion/vision-service",
        "EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/vision-service/data/models/ocr",
        "~/.cache/franken_ocr/models",
        "COS is not enabled by a startup command variable",
        "If `[region_recognition].enabled = true`, `[cos].enabled` must also be true",
        "docker compose -f docker-compose.prod.yml config",
        "docker compose -f docker-compose.prod.yml up -d",
        "curl --noproxy '*' -sS http://127.0.0.1:3000/healthz",
        "target/",
    ] {
        assert!(docs.contains(required), "docs must mention {required}");
    }
}

#[test]
fn build_push_script_is_safe_and_documents_sibling_context() {
    let script = std::fs::read_to_string(repo_path("scripts/docker-build-push-vision-service.sh"))
        .unwrap();

    for required in [
        "Usage:",
        "--push",
        "docker build",
        "docker push",
        "franken_ocr",
        "asupersync",
        "DOCKERHUB_TOKEN",
        "--password-stdin",
        "WORKDIR /workspace/edu-fusion",
        "COPY edu-fusion /workspace/edu-fusion",
        "COPY franken_ocr /workspace/franken_ocr",
        "COPY asupersync /workspace/asupersync",
        "--platform",
        "linux/amd64",
        "docker buildx build",
    ] {
        assert!(script.contains(required), "script must mention {required}");
    }

    assert!(
        !script.contains("DOCKERHUB_PASSWORD"),
        "script must not encourage password-based Docker Hub login"
    );
}

#[test]
fn prod_compose_uses_prebuilt_image_without_building_on_server() {
    let compose = std::fs::read_to_string(service_path("docker-compose.prod.yml")).unwrap();

    for required in [
        "image: ${EDUFUSION_VISION_SERVICE_IMAGE:?set EDUFUSION_VISION_SERVICE_IMAGE}",
        "ports:",
        "3000:3000",
        "${EDUFUSION_VISION_CONFIG_FILE:-./config/vision-service.prod.toml}:/etc/edufusion/vision-service.toml:ro",
        "/models/ocr:ro",
        "${EDUFUSION_VISION_TMP_DIR:-./data/tmp}:/tmp/edufusion/vision-service",
    ] {
        assert!(compose.contains(required), "prod compose must mention {required}");
    }

    assert!(
        !compose.contains("build:"),
        "prod compose must pull a prebuilt image instead of building on the server"
    );
}

#[test]
fn docs_cover_local_build_push_and_server_pull_flow() {
    let docs = std::fs::read_to_string(repo_path("docs/40-services/vision-service/README.md"))
        .unwrap();

    for required in [
        "Local build and Docker Hub push",
        "scripts/docker-build-push-vision-service.sh",
        "docker login",
        "DOCKERHUB_TOKEN",
        "docker-compose.prod.yml",
        "docker compose -f docker-compose.prod.yml pull",
        "EDUFUSION_VISION_SERVICE_IMAGE=",
        "dcm4chee/edufusion",
        "EDUFUSION_VISION_CONFIG_FILE=",
        "EDUFUSION_VISION_TMP_DIR=",
    ] {
        assert!(docs.contains(required), "docs must mention {required}");
    }
}
