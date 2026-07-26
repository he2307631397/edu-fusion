#[cfg(feature = "franken-ocr")]
use ocr_runtime::{FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus};
#[cfg(feature = "franken-ocr")]
use serde_json::json;

#[cfg(feature = "franken-ocr")]
fn main() {
    let model_id = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "unlimited-ocr".to_string());
    let quant = std::env::args()
        .nth(2)
        .unwrap_or_else(|| "int8".to_string());
    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig::default());

    let payload = match registry.status(&model_id, &quant) {
        FrankenModelStatus::Ready(model) => json!({
            "status": "ready",
            "model_id": model.model_id,
            "quant": model.quant,
            "path": model.path,
            "filename": model.filename,
            "verification": format!("{:?}", model.verification),
            "expected_sha256": model.expected_sha256,
            "expected_size_bytes": model.expected_size_bytes,
            "license_notice": model.license_notice,
        }),
        FrankenModelStatus::Missing {
            model_id,
            quant,
            searched_roots,
        } => json!({
            "status": "missing",
            "model_id": model_id,
            "quant": quant,
            "searched_roots": searched_roots,
            "remediation": "Set EDUFUSION_OCR_MODEL_DIR to a directory containing the offline franken OCR .focrq model, or provide an explicit model path in runtime configuration. EduFusion never downloads OCR models at runtime."
        }),
        FrankenModelStatus::Invalid { path, reason } => json!({
            "status": "invalid",
            "path": path,
            "reason": reason,
            "remediation": "Replace the local OCR model with the operator-approved file that matches the EduFusion manifest size and SHA-256."
        }),
    };

    println!(
        "{}",
        serde_json::to_string_pretty(&payload).expect("status JSON should serialize")
    );
}

#[cfg(not(feature = "franken-ocr"))]
fn main() {
    eprintln!("franken-model-status requires --features franken-ocr");
    std::process::exit(2);
}
