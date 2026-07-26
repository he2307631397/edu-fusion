#![cfg(feature = "franken-ocr")]

use fusion_core::FusionErrorKind;
use ocr_runtime::{
    FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus, FrankenModelVerification,
};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn temp_root(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("edufusion-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).expect("create temp root");
    root
}

fn sha256_hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn write_manifest(root: &std::path::Path, filename: &str, size: u64, sha256: &str) -> PathBuf {
    let manifest_path = root.join("franken-models.json");
    fs::write(
        &manifest_path,
        format!(
            r#"{{
  "models": [{{
    "model": "unlimited-ocr",
    "license_notice": "user supplied test license",
    "quants": {{
      "int8": {{
        "focrq": {{
          "filename": "{filename}",
          "size": {size},
          "sha256": "{sha256}"
        }}
      }}
    }}
  }}]
}}"#
        ),
    )
    .expect("write manifest");
    manifest_path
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

#[test]
fn verifies_manifest_model_with_matching_sha256() {
    let root = temp_root("verified-franken-model");
    let filename = "unlimited-ocr.v0.7.0.int8.focrq";
    let bytes = b"manifest verified placeholder";
    fs::write(root.join(filename), bytes).expect("write model placeholder");
    let manifest_path = write_manifest(&root, filename, bytes.len() as u64, &sha256_hex(bytes));

    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig {
        roots: vec![root.clone()],
        manifest_path: Some(manifest_path),
        require_sha256: true,
    });

    let status = registry.status("unlimited-ocr", "int8");

    let FrankenModelStatus::Ready(model) = status else {
        panic!("expected ready model, got {status:?}");
    };
    assert_eq!(model.path, root.join(filename));
    assert_eq!(model.expected_size_bytes, Some(bytes.len() as u64));
    assert_eq!(model.expected_sha256, Some(sha256_hex(bytes)));
    assert_eq!(
        model.license_notice,
        Some("user supplied test license".to_string())
    );
    assert_eq!(model.verification, FrankenModelVerification::VerifiedSha256);
}

#[test]
fn reports_invalid_manifest_model_on_sha256_mismatch() {
    let root = temp_root("invalid-sha-franken-model");
    let filename = "unlimited-ocr.v0.7.0.int8.focrq";
    fs::write(root.join(filename), b"different bytes").expect("write model placeholder");
    let manifest_path = write_manifest(&root, filename, 15, &"0".repeat(64));

    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig {
        roots: vec![root.clone()],
        manifest_path: Some(manifest_path),
        require_sha256: true,
    });

    let status = registry.status("unlimited-ocr", "int8");

    assert_eq!(
        status,
        FrankenModelStatus::Invalid {
            path: root.join(filename),
            reason: "sha256 mismatch".to_string(),
        }
    );
}

#[test]
fn reports_invalid_manifest_model_on_size_mismatch() {
    let root = temp_root("invalid-size-franken-model");
    let filename = "unlimited-ocr.v0.7.0.int8.focrq";
    let bytes = b"short";
    fs::write(root.join(filename), bytes).expect("write model placeholder");
    let manifest_path = write_manifest(&root, filename, 999, &sha256_hex(bytes));

    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig {
        roots: vec![root.clone()],
        manifest_path: Some(manifest_path),
        require_sha256: true,
    });

    let status = registry.status("unlimited-ocr", "int8");

    assert_eq!(
        status,
        FrankenModelStatus::Invalid {
            path: root.join(filename),
            reason: "size mismatch".to_string(),
        }
    );
}

#[test]
fn requiring_sha256_without_manifest_entry_fails_closed() {
    let root = temp_root("required-sha-without-manifest-entry");
    let filename = "unlimited-ocr.v0.7.0.int8.focrq";
    fs::write(root.join(filename), b"present but unverified").expect("write model placeholder");

    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig {
        roots: vec![root.clone()],
        manifest_path: None,
        require_sha256: true,
    });

    assert_eq!(
        registry.status("unlimited-ocr", "int8"),
        FrankenModelStatus::Invalid {
            path: root.join(filename),
            reason: "sha256 verification required but no manifest entry".to_string(),
        }
    );
}

#[test]
fn franken_model_status_example_reports_missing_json_for_empty_root() {
    let root = temp_root("status-example-empty-root");
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_string());
    let workspace_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|crates_dir| crates_dir.parent())
        .expect("ocr-runtime lives under workspace/crates")
        .to_path_buf();

    let output = Command::new(cargo)
        .current_dir(workspace_root)
        .env("EDUFUSION_OCR_MODEL_DIR", &root)
        .args([
            "run",
            "-p",
            "ocr-runtime",
            "--no-default-features",
            "--features",
            "franken-ocr",
            "--example",
            "franken-model-status",
            "--locked",
            "--quiet",
        ])
        .output()
        .expect("run franken-model-status example");

    assert!(
        output.status.success(),
        "example failed: status={:?}\nstdout={}\nstderr={}",
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );

    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("example prints valid JSON");
    assert_eq!(value["status"], "missing");
    assert_eq!(value["model_id"], "unlimited-ocr");
    assert_eq!(value["quant"], "int8");
    let searched_roots = value["searched_roots"]
        .as_array()
        .expect("searched_roots is an array");
    assert!(searched_roots.iter().any(|entry| {
        entry
            .as_str()
            .is_some_and(|path| PathBuf::from(path) == root)
    }));
}
