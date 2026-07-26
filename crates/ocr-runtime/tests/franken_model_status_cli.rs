#![cfg(feature = "franken-ocr")]

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_root(name: &str) -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time is after unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("edufusion-{name}-{nonce}"));
    std::fs::create_dir_all(&root).expect("temp root created");
    root
}

fn status_command() -> Command {
    if let Some(path) = option_env!("CARGO_BIN_EXE_franken-model-status") {
        return Command::new(path);
    }

    let mut command = Command::new("cargo");
    command.args([
        "run",
        "-p",
        "ocr-runtime",
        "--features",
        "franken-ocr",
        "--locked",
        "--example",
        "franken-model-status",
        "--",
    ]);
    command
}

fn assert_first_searched_root(payload: &serde_json::Value, expected: &Path) {
    assert_eq!(
        payload["searched_roots"]
            .as_array()
            .expect("roots array")
            .first()
            .expect("at least one searched root"),
        &serde_json::json!(expected)
    );
}

#[test]
fn status_example_accepts_bundle_root_and_reports_missing_without_download() {
    let bundle_root = temp_root("status-bundle-root");
    let expected_model_root = bundle_root.join("models").join("ocr");

    let output = status_command()
        .arg("--bundle-root")
        .arg(&bundle_root)
        .arg("--no-platform-defaults")
        .arg("--no-upstream-cache")
        .env_remove("EDUFUSION_OCR_MODEL_DIR")
        .output()
        .expect("status example runs");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("status JSON parses");

    assert_eq!(payload["status"], "missing");
    assert_eq!(payload["model_id"], "unlimited-ocr");
    assert_eq!(payload["quant"], "int8");
    assert_first_searched_root(&payload, &expected_model_root);
    assert_eq!(
        payload["searched_roots"]
            .as_array()
            .expect("roots array")
            .len(),
        1,
        "disabled platform defaults and upstream cache must avoid fallback roots"
    );
    let remediation = payload["remediation"].as_str().expect("remediation string");
    assert!(remediation.contains("read-only"), "{remediation}");
    assert!(remediation.contains("does not download"), "{remediation}");
}

#[test]
fn status_example_accepts_manifest_and_require_sha256_flags() {
    let root = temp_root("status-manifest");
    let manifest = root.join("manifest.json");
    std::fs::write(&manifest, r#"{"models":[]}"#).expect("manifest written");

    let output = status_command()
        .arg("--model-dir")
        .arg(&root)
        .arg("--manifest")
        .arg(&manifest)
        .arg("--require-sha256")
        .arg("--no-platform-defaults")
        .arg("--no-upstream-cache")
        .env_remove("EDUFUSION_OCR_MODEL_DIR")
        .output()
        .expect("status example runs");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("status JSON parses");

    assert_eq!(payload["status"], "missing");
    assert_first_searched_root(&payload, &root);
    assert_eq!(
        payload["searched_roots"]
            .as_array()
            .expect("roots array")
            .len(),
        1,
        "disabled platform defaults and upstream cache must avoid fallback roots"
    );
}
