# OCR Model Deployment Config Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add cross-platform OCR model directory deployment configuration, read-only model status checks, and an explicit maintenance pull boundary while preserving non-default `franken-ocr` gating.

**Architecture:** Keep deployment resolution inside the feature-gated `ocr-runtime::models` boundary so default builds remain light. Add a small configuration type that converts explicit roots, environment roots, bundle roots, platform defaults, and upstream cache fallback into `FrankenModelRegistryConfig`. Enhance the status example into a read-only status command and document a future explicit pull CLI boundary without invoking downloads from runtime code.

**Tech Stack:** Rust 2024, `ocr-runtime`, `franken_ocr` behind `franken-ocr`, std path/env APIs, existing `serde_json` feature-gated example output.

---

## File Structure

- Modify: `crates/ocr-runtime/src/models.rs`
  - Add `FrankenModelDeploymentConfig` and root resolution helpers.
  - Keep `FrankenModelRegistry` verification behavior intact.
- Modify: `crates/ocr-runtime/src/lib.rs`
  - Re-export the deployment config type behind `franken-ocr`.
- Modify: `crates/ocr-runtime/examples/franken-model-status.rs`
  - Add read-only arguments for bundle root, no platform defaults, no upstream cache, manifest, require sha256, and model/quant.
  - Keep default behavior read-only.
- Modify: `crates/ocr-runtime/tests/franken_model_registry.rs`
  - Add TDD tests for root priority and registry config conversion.
- Create: `crates/ocr-runtime/tests/franken_model_status_cli.rs`
  - Add CLI status tests proving missing-model output is read-only and reports roots.
- Modify: `docs/20-modules/ocr-runtime/README.md`
  - Document runtime bundle, platform defaults, Docker volume, status, and explicit pull policy.
- Modify: `docs/superpowers/plans/2026-07-26-ocr-model-deployment-config.md`
  - Mark task checkboxes as implementation proceeds.

---

### Task 1: Add failing deployment root resolution tests

**Files:**
- Modify: `crates/ocr-runtime/tests/franken_model_registry.rs`

- [ ] **Step 1: Add tests for deployment root priority**

Append this code to `crates/ocr-runtime/tests/franken_model_registry.rs`:

```rust
#[test]
fn deployment_config_resolves_explicit_env_bundle_platform_and_cache_roots_in_order() {
    let root = temp_root("deployment-root-priority");
    let explicit = root.join("explicit");
    let env_a = root.join("env-a");
    let env_b = root.join("env-b");
    let bundle = root.join("bundle");
    let platform = root.join("platform-default");
    let upstream = root.join("upstream-cache");

    let config = FrankenModelDeploymentConfig {
        explicit_roots: vec![explicit.clone()],
        env_model_dirs: Some(vec![env_a.clone(), env_b.clone()]),
        bundle_root: Some(bundle.clone()),
        platform_default_root: Some(platform.clone()),
        upstream_cache_root: Some(upstream.clone()),
        use_platform_defaults: true,
        use_upstream_cache_fallback: true,
        manifest_path: Some(root.join("manifest.json")),
        require_sha256: true,
    };

    let registry = config.into_registry_config();

    assert_eq!(
        registry.roots,
        vec![
            explicit,
            env_a,
            env_b,
            bundle.join("models").join("ocr"),
            platform,
            upstream,
        ]
    );
    assert_eq!(registry.manifest_path, Some(root.join("manifest.json")));
    assert!(registry.require_sha256);
}

#[test]
fn deployment_config_deduplicates_roots_without_reordering_first_occurrence() {
    let root = temp_root("deployment-root-dedupe");
    let shared = root.join("shared");
    let bundle = root.join("bundle");
    let bundle_models = bundle.join("models").join("ocr");

    let config = FrankenModelDeploymentConfig {
        explicit_roots: vec![shared.clone(), bundle_models.clone()],
        env_model_dirs: Some(vec![shared.clone()]),
        bundle_root: Some(bundle),
        platform_default_root: Some(shared.clone()),
        upstream_cache_root: Some(bundle_models.clone()),
        use_platform_defaults: true,
        use_upstream_cache_fallback: true,
        manifest_path: None,
        require_sha256: false,
    };

    let registry = config.into_registry_config();

    assert_eq!(registry.roots, vec![shared, bundle_models]);
}
```

- [ ] **Step 2: Import the not-yet-existing type**

Change the import near the top of `crates/ocr-runtime/tests/franken_model_registry.rs` from:

```rust
use ocr_runtime::{
    FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus, FrankenModelVerification,
};
```

to:

```rust
use ocr_runtime::{
    FrankenModelDeploymentConfig, FrankenModelRegistry, FrankenModelRegistryConfig,
    FrankenModelStatus, FrankenModelVerification,
};
```

- [ ] **Step 3: Run the tests to verify RED**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked deployment_config_
```

Expected: compile failure containing `no FrankenModelDeploymentConfig in the root` or equivalent unresolved import.

---

### Task 2: Implement deployment config and exports

**Files:**
- Modify: `crates/ocr-runtime/src/models.rs`
- Modify: `crates/ocr-runtime/src/lib.rs`

- [ ] **Step 1: Add deployment config to `models.rs`**

Insert this code in `crates/ocr-runtime/src/models.rs` after `impl Default for FrankenModelRegistryConfig`:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelDeploymentConfig {
    pub explicit_roots: Vec<PathBuf>,
    pub env_model_dirs: Option<Vec<PathBuf>>,
    pub bundle_root: Option<PathBuf>,
    pub platform_default_root: Option<PathBuf>,
    pub upstream_cache_root: Option<PathBuf>,
    pub use_platform_defaults: bool,
    pub use_upstream_cache_fallback: bool,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}

impl Default for FrankenModelDeploymentConfig {
    fn default() -> Self {
        Self {
            explicit_roots: Vec::new(),
            env_model_dirs: env_model_dirs(),
            bundle_root: None,
            platform_default_root: platform_default_model_root(),
            upstream_cache_root: franken_ocr::dist::cache_models_dir().ok(),
            use_platform_defaults: true,
            use_upstream_cache_fallback: true,
            manifest_path: None,
            require_sha256: false,
        }
    }
}

impl FrankenModelDeploymentConfig {
    pub fn into_registry_config(self) -> FrankenModelRegistryConfig {
        let mut roots = Vec::new();
        push_unique_roots(&mut roots, self.explicit_roots);
        if let Some(env_roots) = self.env_model_dirs {
            push_unique_roots(&mut roots, env_roots);
        }
        if let Some(bundle_root) = self.bundle_root {
            push_unique_root(&mut roots, bundle_root.join("models").join("ocr"));
        }
        if self.use_platform_defaults {
            if let Some(platform_root) = self.platform_default_root {
                push_unique_root(&mut roots, platform_root);
            }
        }
        if self.use_upstream_cache_fallback {
            if let Some(upstream_cache_root) = self.upstream_cache_root {
                push_unique_root(&mut roots, upstream_cache_root);
            }
        }
        FrankenModelRegistryConfig {
            roots,
            manifest_path: self.manifest_path,
            require_sha256: self.require_sha256,
        }
    }
}

fn env_model_dirs() -> Option<Vec<PathBuf>> {
    std::env::var_os("EDUFUSION_OCR_MODEL_DIR")
        .filter(|value| !value.is_empty())
        .map(|value| std::env::split_paths(&value).collect())
}

fn push_unique_roots(roots: &mut Vec<PathBuf>, candidates: Vec<PathBuf>) {
    for candidate in candidates {
        push_unique_root(roots, candidate);
    }
}

fn push_unique_root(roots: &mut Vec<PathBuf>, candidate: PathBuf) {
    if !roots.iter().any(|root| root == &candidate) {
        roots.push(candidate);
    }
}

fn platform_default_model_root() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        Some(PathBuf::from("/var/lib/edufusion/models/ocr"))
    }
    #[cfg(target_os = "macos")]
    {
        std::env::var_os("HOME").map(|home| {
            PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("EduFusion")
                .join("models")
                .join("ocr")
        })
    }
    #[cfg(target_os = "windows")]
    {
        std::env::var_os("ProgramData")
            .map(PathBuf::from)
            .map(|root| root.join("EduFusion").join("models").join("ocr"))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        None
    }
}
```

- [ ] **Step 2: Make the default registry use the deployment config**

Replace `impl Default for FrankenModelRegistryConfig` in `crates/ocr-runtime/src/models.rs` with:

```rust
impl Default for FrankenModelRegistryConfig {
    fn default() -> Self {
        FrankenModelDeploymentConfig::default().into_registry_config()
    }
}
```

- [ ] **Step 3: Remove obsolete default root helper**

Delete the old `default_model_roots()` function from `crates/ocr-runtime/src/models.rs`:

```rust
fn default_model_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(value) = std::env::var_os("EDUFUSION_OCR_MODEL_DIR") {
        roots.extend(std::env::split_paths(&value));
    }
    if let Ok(upstream_cache) = franken_ocr::dist::cache_models_dir() {
        if !roots.iter().any(|root| root == &upstream_cache) {
            roots.push(upstream_cache);
        }
    }
    if let Some(home) = std::env::var_os("HOME") {
        let legacy_cache = PathBuf::from(home)
            .join(".cache")
            .join("franken_ocr")
            .join("models");
        if !roots.iter().any(|root| root == &legacy_cache) {
            roots.push(legacy_cache);
        }
    }
    roots
}
```

- [ ] **Step 4: Re-export the deployment config**

Change the re-export in `crates/ocr-runtime/src/lib.rs` from:

```rust
pub use models::{
    FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus,
    FrankenModelVerification,
};
```

to:

```rust
pub use models::{
    FrankenModelDeploymentConfig, FrankenModelFile, FrankenModelRegistry,
    FrankenModelRegistryConfig, FrankenModelStatus, FrankenModelVerification,
};
```

- [ ] **Step 5: Run the targeted tests**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked deployment_config_
```

Expected: both deployment config tests pass.

- [ ] **Step 6: Commit Task 1 and Task 2**

Run:

```bash
git add crates/ocr-runtime/src/models.rs crates/ocr-runtime/src/lib.rs crates/ocr-runtime/tests/franken_model_registry.rs
git commit -m "feat(ocr): resolve deployed franken model roots"
```

---

### Task 3: Add read-only model status CLI tests

**Files:**
- Create: `crates/ocr-runtime/tests/franken_model_status_cli.rs`

- [ ] **Step 1: Create failing CLI test file**

Create `crates/ocr-runtime/tests/franken_model_status_cli.rs` with this content:

```rust
#![cfg(feature = "franken-ocr")]

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_root(name: &str) -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("system time is after unix epoch")
        .as_nanos();
    let root = std::env::temp_dir().join(format!("edufusion-{name}-{nonce}"));
    std::fs::create_dir_all(&root).expect("temp root created");
    root
}

#[test]
fn status_example_accepts_bundle_root_and_reports_missing_without_download() {
    let bundle_root = temp_root("status-bundle-root");
    let output = Command::new(env!("CARGO_BIN_EXE_franken-model-status"))
        .arg("--bundle-root")
        .arg(&bundle_root)
        .arg("--no-platform-defaults")
        .arg("--no-upstream-cache")
        .env_remove("EDUFUSION_OCR_MODEL_DIR")
        .output()
        .expect("status example runs");

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("status JSON parses");

    assert_eq!(payload["status"], "missing");
    assert_eq!(payload["model_id"], "unlimited-ocr");
    assert_eq!(payload["quant"], "int8");
    assert_eq!(
        payload["searched_roots"].as_array().expect("roots array")[0],
        serde_json::json!(bundle_root.join("models").join("ocr"))
    );
    assert!(
        payload["remediation"]
            .as_str()
            .expect("remediation string")
            .contains("does not download")
    );
}

#[test]
fn status_example_accepts_manifest_and_require_sha256_flags() {
    let root = temp_root("status-manifest");
    let manifest = root.join("manifest.json");
    std::fs::write(&manifest, r#"{"models":[]}"#).expect("manifest written");

    let output = Command::new(env!("CARGO_BIN_EXE_franken-model-status"))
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

    assert!(output.status.success(), "stderr: {}", String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8(output.stdout).expect("stdout is utf8");
    let payload: serde_json::Value = serde_json::from_str(&stdout).expect("status JSON parses");

    assert_eq!(payload["status"], "missing");
    assert_eq!(payload["searched_roots"].as_array().expect("roots array")[0], serde_json::json!(root));
}
```

- [ ] **Step 2: Run CLI tests to verify RED**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_status_cli --locked
```

Expected: compile or runtime failure because `--bundle-root`, `--model-dir`, `--manifest`, `--require-sha256`, `--no-platform-defaults`, and `--no-upstream-cache` are not implemented.

---

### Task 4: Enhance franken-model-status example

**Files:**
- Modify: `crates/ocr-runtime/examples/franken-model-status.rs`

- [ ] **Step 1: Replace the example with argument parsing and deployment config**

Replace `crates/ocr-runtime/examples/franken-model-status.rs` with:

```rust
#[cfg(feature = "franken-ocr")]
use ocr_runtime::{
    FrankenModelDeploymentConfig, FrankenModelRegistry, FrankenModelStatus,
};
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
            "--model-dir" => parsed.explicit_roots.push(next_path(&mut args, "--model-dir")?),
            "--bundle-root" => parsed.bundle_root = Some(next_path(&mut args, "--bundle-root")?),
            "--manifest" => parsed.manifest_path = Some(next_path(&mut args, "--manifest")?),
            "--require-sha256" => parsed.require_sha256 = true,
            "--no-platform-defaults" => parsed.use_platform_defaults = false,
            "--no-upstream-cache" => parsed.use_upstream_cache_fallback = false,
            "--help" | "-h" => return Err(usage()),
            value if value.starts_with('-') => return Err(format!("unknown argument: {value}\n{}", usage())),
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
```

- [ ] **Step 2: Run CLI tests**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_status_cli --locked
```

Expected: 2 tests pass.

- [ ] **Step 3: Run existing registry tests**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked
```

Expected: all registry tests pass.

- [ ] **Step 4: Commit Task 3 and Task 4**

Run:

```bash
git add crates/ocr-runtime/examples/franken-model-status.rs crates/ocr-runtime/tests/franken_model_status_cli.rs
git commit -m "feat(ocr): report deployed franken model status"
```

---

### Task 5: Document deployment directories and explicit pull boundary

**Files:**
- Modify: `docs/20-modules/ocr-runtime/README.md`

- [ ] **Step 1: Update the model registry documentation**

Replace the `## Model registry and runtime downloads` section in `docs/20-modules/ocr-runtime/README.md` with:

```markdown
## Model registry, deployment directories, and downloads

EduFusion uses its own `FrankenModelRegistry` boundary to report model readiness before constructing the OCR backend. The registry is read-only during normal status checks, service startup, and request handling.

Model lookup order and metadata behavior:

1. Explicit EduFusion manifest entries win. If `FrankenModelRegistryConfig::manifest_path` points at an EduFusion manifest, matching entries provide filename, size, sha256, and license notice.
2. If no EduFusion manifest entry matches and the `franken-ocr` feature is enabled, EduFusion adapts `franken_ocr::dist::builtin_manifest()` metadata for the selected model and quant.
3. Deployment roots are resolved in this order: explicit configuration roots, `EDUFUSION_OCR_MODEL_DIR`, bundle-relative `models/ocr`, platform defaults, then upstream franken_ocr cache when enabled.

Recommended model directories:

| Deployment | OCR model directory |
| --- | --- |
| Runtime bundle | `<bundle-root>/models/ocr` |
| Linux server | `/var/lib/edufusion/models/ocr` |
| macOS app/dev | `~/Library/Application Support/EduFusion/models/ocr` |
| Windows service/app | `%ProgramData%\\EduFusion\\models\\ocr` |
| Docker/server volume | `/models/ocr` with `EDUFUSION_OCR_MODEL_DIR=/models/ocr` |

EduFusion production code never calls `franken_ocr::dist::pull`. Operators must provision model files out of band into an explicit path, an EduFusion registry root, or the upstream franken_ocr cache directory.

Read-only status example:

```bash
rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked -- \
  --bundle-root /opt/edufusion
```

Docker volume example:

```bash
EDUFUSION_OCR_MODEL_DIR=/models/ocr \
  rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked -- \
  --no-platform-defaults --no-upstream-cache
```

Explicit maintenance downloads are allowed only through a deliberate operator command or deployment script. A future EduFusion CLI may expose:

```bash
edufusion model status ocr
edufusion model pull ocr --model unlimited-ocr --quant int8 --output /models/ocr
edufusion model verify ocr --model unlimited-ocr --quant int8
```

`model status` and service startup must not download by default. Any future `--pull-if-missing` flag must be explicit and must remain outside request handling.
```

- [ ] **Step 2: Run docs/link checks**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re, sys
root=Path('docs')
missing=[]
for p in root.rglob('*.md'):
    text=p.read_text()
    for m in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        url=m.group(1).split('#',1)[0]
        if not url or re.match(r'^[a-z]+:', url) or url.startswith('#'):
            continue
        target=(p.parent/url).resolve()
        if not target.exists():
            missing.append((p, url))
if missing:
    for p,u in missing:
        print(f'{p}: missing {u}')
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 3: Commit docs**

Run:

```bash
git add docs/20-modules/ocr-runtime/README.md docs/superpowers/plans/2026-07-26-ocr-model-deployment-config.md
git commit -m "docs: document OCR model deployment management"
```

---

### Task 6: Final verification and closeout

**Files:**
- Verify all touched files.

- [ ] **Step 1: Run formatting**

Run:

```bash
rtk cargo fmt --check
```

Expected: success.

- [ ] **Step 2: Run franken model registry tests**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked
```

Expected: all tests pass.

- [ ] **Step 3: Run franken model status CLI tests**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_status_cli --locked
```

Expected: all tests pass.

- [ ] **Step 4: Run franken real OCR smoke target without ignored execution**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked
```

Expected: test target builds and reports `0 passed; 1 ignored`.

- [ ] **Step 5: Run full ocr-runtime tests with franken feature**

Run:

```bash
rtk cargo test -p ocr-runtime --features franken-ocr --locked
```

Expected: all non-ignored tests pass.

- [ ] **Step 6: Run default ocr-runtime tests**

Run:

```bash
rtk cargo test -p ocr-runtime --locked
```

Expected: default tests pass and do not compile real franken OCR dependency surfaces.

- [ ] **Step 7: Run diff and status checks**

Run:

```bash
git diff --check
rtk git status --short
```

Expected: no whitespace errors. `rtk git status --short` may show only known untracked `.codegraph/` if it existed before this plan; no task files should remain unstaged after final commits.

- [ ] **Step 8: Record final result**

Report the final commit SHAs, verification commands, pass counts, and the fact that model downloading remains explicit maintenance-only.
