#[cfg(feature = "franken-ocr")]
use ocr_runtime::{FrankenModelDeploymentConfig, FrankenModelRegistry, FrankenModelStatus};
#[cfg(feature = "franken-ocr")]
use serde_json::json;
#[cfg(feature = "franken-ocr")]
use std::path::PathBuf;

#[cfg(feature = "franken-ocr")]
#[derive(Debug, Clone, PartialEq, Eq)]
struct StatusArgs {
    model_id: String,
    quant: String,
    explicit_roots: Vec<PathBuf>,
    bundle_root: Option<PathBuf>,
    manifest_path: Option<PathBuf>,
    require_sha256: bool,
    use_platform_defaults: bool,
    use_upstream_cache_fallback: bool,
}

#[cfg(feature = "franken-ocr")]
impl Default for StatusArgs {
    fn default() -> Self {
        Self {
            model_id: "unlimited-ocr".to_string(),
            quant: "int8".to_string(),
            explicit_roots: Vec::new(),
            bundle_root: None,
            manifest_path: None,
            require_sha256: false,
            use_platform_defaults: true,
            use_upstream_cache_fallback: true,
        }
    }
}

#[cfg(feature = "franken-ocr")]
fn parse_args() -> Result<StatusArgs, String> {
    let mut parsed = StatusArgs::default();
    let mut positional = Vec::new();
    let mut args = std::env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--model-dir" => parsed
                .explicit_roots
                .push(next_path(&mut args, "--model-dir")?),
            "--bundle-root" => parsed.bundle_root = Some(next_path(&mut args, "--bundle-root")?),
            "--manifest" => parsed.manifest_path = Some(next_path(&mut args, "--manifest")?),
            "--require-sha256" => parsed.require_sha256 = true,
            "--no-platform-defaults" => parsed.use_platform_defaults = false,
            "--no-upstream-cache" => parsed.use_upstream_cache_fallback = false,
            "--help" | "-h" => return Err(usage()),
            value if value.starts_with('-') => {
                return Err(format!("unknown argument: {value}\n{}", usage()));
            }
            value => positional.push(value.to_string()),
        }
    }

    if let Some(model_id) = positional.first() {
        parsed.model_id = model_id.clone();
    }
    if let Some(quant) = positional.get(1) {
        parsed.quant = quant.clone();
    }
    if positional.len() > 2 {
        return Err(format!("too many positional arguments\n{}", usage()));
    }

    Ok(parsed)
}

#[cfg(feature = "franken-ocr")]
fn next_path(args: &mut impl Iterator<Item = String>, flag: &str) -> Result<PathBuf, String> {
    args.next()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .ok_or_else(|| format!("{flag} requires a path argument"))
}

#[cfg(feature = "franken-ocr")]
fn usage() -> String {
    "usage: franken-model-status [model_id] [quant] [--model-dir PATH] [--bundle-root PATH] [--manifest PATH] [--require-sha256] [--no-platform-defaults] [--no-upstream-cache]".to_string()
}

#[cfg(feature = "franken-ocr")]
fn main() {
    let args = match parse_args() {
        Ok(args) => args,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };

    let deployment = FrankenModelDeploymentConfig {
        explicit_roots: args.explicit_roots,
        bundle_root: args.bundle_root,
        manifest_path: args.manifest_path,
        require_sha256: args.require_sha256,
        use_platform_defaults: args.use_platform_defaults,
        use_upstream_cache_fallback: args.use_upstream_cache_fallback,
        ..FrankenModelDeploymentConfig::default()
    };
    let registry = FrankenModelRegistry::new(deployment.into_registry_config());

    let payload = match registry.status(&args.model_id, &args.quant) {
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
            "remediation": "Provision a franken OCR .focrq model into one searched root or run an explicit maintenance pull command outside EduFusion request handling. The status command is read-only and does not download models."
        }),
        FrankenModelStatus::Invalid { path, reason } => json!({
            "status": "invalid",
            "path": path,
            "reason": reason,
            "remediation": "Replace the local OCR model with the operator-approved file that matches the EduFusion manifest size and SHA-256. The status command is read-only and does not download models."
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
