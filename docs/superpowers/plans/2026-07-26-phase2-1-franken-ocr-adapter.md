# Phase 2.1 Franken OCR Adapter Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a non-default real OCR backend for `ocr-runtime` using `franken_ocr::OcrEngine`, with EduFusion-owned model registry/status handling, fail-closed model validation, and an ignored real-OCR fixture test that the user can enable after provisioning the model offline.

**Architecture:** Keep default `ocr-runtime` lightweight. Under `--features franken-ocr`, add a model registry that discovers and verifies local `.focrq` files, then a `FrankenOcrBackend` that consumes a verified model file and recognizes requested OCR regions. Recognition never downloads models.

**Tech Stack:** Rust workspace, `franken_ocr` path dependency behind a feature, `image` PNG support behind the same feature, `sha2` behind the same feature for model verification, existing `fusion-core` error model, `serde_json` tests, gated integration tests, cargo tree boundary checks.

---

## Scope Rules

- No model bytes are committed.
- No network download occurs during tests or recognition.
- `franken-ocr` remains disabled by default.
- Default workspace builds must not include `franken_ocr`, OpenCV, Tesseract, Python, CUDA, or model-management heavy dependencies.
- `omr-engine` must not depend on `ocr-runtime`.
- `ocr-runtime` must not depend on `omr-engine`.
- `exam-runtime` may compose OCR only through the existing `OcrBackend` trait.
- The real OCR test is ignored by default and only runs when `EDUFUSION_FRANKEN_OCR_MODEL` points to an existing `.focrq`.

## File Structure

Create:

- `crates/ocr-runtime/src/models.rs`  
  Feature-gated EduFusion model registry types and model status resolution.

- `crates/ocr-runtime/src/backend/franken.rs` or split existing `backend.rs` with `backend/mod.rs` plus `backend/franken.rs`  
  Feature-gated `FrankenOcrConfig`, `FrankenModelSource`, and `FrankenOcrBackend`.

- `crates/ocr-runtime/tests/franken_model_registry.rs`  
  Feature-gated tests for registry roots, explicit path validation, missing/corrupt model status, size/SHA verification, and environment resolution.

- `crates/ocr-runtime/tests/franken_backend_config.rs`  
  Feature-gated tests proving backend construction fails closed for missing models and exposes resolved model metadata for present unchecked files.

- `crates/ocr-runtime/tests/franken_image_adapter.rs`  
  Feature-gated tests for grayscale OCR region crop and PNG temp-file encoding without loading a model.

- `crates/ocr-runtime/examples/franken-model-status.rs`  
  Feature-gated operator status example that prints deterministic JSON with searched roots and model statuses.

- `crates/ocr-runtime/tests/franken_real_ocr.rs`  
  Ignored feature-gated real OCR smoke test using `EDUFUSION_FRANKEN_OCR_MODEL`.

- `fixtures/ocr/text-region/simple-name.png`  
  Small generated PNG fixture with printed high-contrast text for the real OCR smoke test.

Modify:

- `crates/ocr-runtime/Cargo.toml`  
  Add feature-gated dependencies and test/example declarations. Keep default features empty.

- `crates/ocr-runtime/src/lib.rs`  
  Export feature-gated model registry and franken backend symbols.

- `crates/ocr-runtime/src/backend.rs` or `crates/ocr-runtime/src/backend/mod.rs`  
  Preserve existing deterministic backend exports and attach the feature-gated franken module.

- `docs/20-modules/ocr-runtime/README.md`  
  Document model registry, offline provisioning, and real OCR commands.

- `docs/30-phases/phase2-ocr-runtime/design.md`  
  Add Phase 2.1 note without rewriting Phase 2 delivery history.

- `docs/README.md`  
  Link the Phase 2.1 design and implementation plan.

## Public API Target

```rust
#[cfg(feature = "franken-ocr")]
pub use backend::franken::{FrankenModelSource, FrankenOcrBackend, FrankenOcrConfig};

#[cfg(feature = "franken-ocr")]
pub use models::{
    FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus,
    FrankenModelVerification,
};
```

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelSource {
    ExplicitPath(PathBuf),
    Environment,
    RegistryModel { model_id: String, quant: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenOcrConfig {
    pub model_source: FrankenModelSource,
    pub backend_id: String,
    pub registry: FrankenModelRegistryConfig,
}
```

## Task 1: Feature-gated dependency shell and RED config tests

**Files:**
- Modify: `crates/ocr-runtime/Cargo.toml`
- Modify: `crates/ocr-runtime/src/lib.rs`
- Create: `crates/ocr-runtime/src/models.rs`
- Create: `crates/ocr-runtime/tests/franken_model_registry.rs`

- [ ] **Step 1: Write failing model registry tests**

Create `crates/ocr-runtime/tests/franken_model_registry.rs`:

```rust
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

    let model = registry.resolve_explicit_model(model_path.clone()).expect("present model accepted");

    assert_eq!(model.path, model_path);
    assert_eq!(model.verification, FrankenModelVerification::PresentUnchecked);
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
```

- [ ] **Step 2: Run RED test**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked
```

Expected: FAIL because `FrankenModelRegistry` and related types do not exist.

- [ ] **Step 3: Add feature-gated dependencies and exports**

Modify `crates/ocr-runtime/Cargo.toml`:

```toml
[features]
default = []
franken-ocr = ["dep:franken_ocr", "dep:image", "dep:sha2"]

[dependencies]
fusion-core = { path = "../fusion-core" }
serde = { workspace = true }
franken_ocr = { path = "../../../../../franken_ocr", optional = true }
image = { workspace = true, optional = true }
sha2 = { version = "0.10", optional = true }
```

If the relative path differs in the active worktree, adjust it to the local `franken_ocr` checkout and document the final path in the commit message.

Modify `crates/ocr-runtime/src/lib.rs`:

```rust
#[cfg(feature = "franken-ocr")]
pub mod models;

#[cfg(feature = "franken-ocr")]
pub use models::{
    FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus,
    FrankenModelVerification,
};
```

- [ ] **Step 4: Implement minimal registry types**

Create `crates/ocr-runtime/src/models.rs`:

```rust
use fusion_core::{FusionError, FusionResult};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelRegistryConfig {
    pub roots: Vec<PathBuf>,
    pub manifest_path: Option<PathBuf>,
    pub require_sha256: bool,
}

impl Default for FrankenModelRegistryConfig {
    fn default() -> Self {
        Self { roots: default_model_roots(), manifest_path: None, require_sha256: false }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelFile {
    pub model_id: String,
    pub quant: String,
    pub path: PathBuf,
    pub filename: String,
    pub expected_sha256: Option<String>,
    pub expected_size_bytes: Option<u64>,
    pub license_notice: Option<String>,
    pub verification: FrankenModelVerification,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelVerification {
    VerifiedSha256,
    VerifiedSizeOnly,
    PresentUnchecked,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelStatus {
    Ready(FrankenModelFile),
    Missing { model_id: String, quant: String, searched_roots: Vec<PathBuf> },
    Invalid { path: PathBuf, reason: String },
}

#[derive(Debug, Clone)]
pub struct FrankenModelRegistry {
    config: FrankenModelRegistryConfig,
}

impl FrankenModelRegistry {
    pub fn new(config: FrankenModelRegistryConfig) -> Self { Self { config } }

    pub fn status(&self, model_id: &str, quant: &str) -> FrankenModelStatus {
        let filename = default_filename(model_id, quant);
        for root in &self.config.roots {
            let path = root.join(&filename);
            if path.exists() {
                return FrankenModelStatus::Ready(model_file(model_id, quant, path));
            }
        }
        FrankenModelStatus::Missing {
            model_id: model_id.to_string(),
            quant: quant.to_string(),
            searched_roots: self.config.roots.clone(),
        }
    }

    pub fn resolve_explicit_model(&self, path: impl AsRef<Path>) -> FusionResult<FrankenModelFile> {
        let path = path.as_ref();
        if !path.exists() {
            return Err(FusionError::invalid_input(format!(
                "OCR model file does not exist: {}",
                path.display()
            )));
        }
        Ok(model_file("explicit", "unknown", path.to_path_buf()))
    }
}

fn model_file(model_id: &str, quant: &str, path: PathBuf) -> FrankenModelFile {
    FrankenModelFile {
        model_id: model_id.to_string(),
        quant: quant.to_string(),
        filename: path.file_name().and_then(|name| name.to_str()).unwrap_or_default().to_string(),
        path,
        expected_sha256: None,
        expected_size_bytes: None,
        license_notice: None,
        verification: FrankenModelVerification::PresentUnchecked,
    }
}

fn default_filename(model_id: &str, quant: &str) -> String {
    if model_id == "unlimited-ocr" && quant == "int8" {
        "unlimited-ocr.v0.7.0.int8.focrq".to_string()
    } else {
        format!("{model_id}.{quant}.focrq")
    }
}

fn default_model_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    if let Some(value) = std::env::var_os("EDUFUSION_OCR_MODEL_DIR") {
        roots.extend(std::env::split_paths(&value));
    }
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".cache").join("franken_ocr").join("models"));
    }
    roots
}
```

- [ ] **Step 5: Run GREEN test and commit**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --locked
```

Expected: registry tests pass and default `ocr-runtime` tests still pass.

Commit:

```bash
rtk git add crates/ocr-runtime/Cargo.toml crates/ocr-runtime/src/lib.rs crates/ocr-runtime/src/models.rs crates/ocr-runtime/tests/franken_model_registry.rs
rtk git commit -m "feat(ocr): add franken model registry shell"
```

## Task 2: Model verification and operator status example

**Files:**
- Modify: `crates/ocr-runtime/src/models.rs`
- Create: `crates/ocr-runtime/examples/franken-model-status.rs`
- Modify: `crates/ocr-runtime/tests/franken_model_registry.rs`

- [ ] **Step 1: Add failing verification and status-output tests**

Append tests that create a local manifest JSON with filename, size, SHA256, and license, then assert `VerifiedSha256` for matching bytes and `Invalid` for mismatched bytes. Also add an example smoke assertion by running the example against an empty temp root and checking JSON contains `searched_roots` and `missing`.

- [ ] **Step 2: Run RED tests**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked
```

Expected: FAIL because manifest parsing, SHA verification, and the example do not exist.

- [ ] **Step 3: Implement verification**

Use `sha2::{Digest, Sha256}` in `models.rs`. If `manifest_path` is present, parse only the fields Phase 2.1 needs with internal `serde::Deserialize` structs: `model`, `license_notice`, `quants`, `focrq.filename`, `focrq.size`, and `focrq.sha256`. Compare file length and SHA256. Return `Invalid` with a reason containing `sha256 mismatch` or `size mismatch`.

- [ ] **Step 4: Add status example**

Create `crates/ocr-runtime/examples/franken-model-status.rs` that prints stable JSON:

```rust
#![cfg(feature = "franken-ocr")]

use ocr_runtime::{FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus};
use serde_json::json;

fn main() {
    let registry = FrankenModelRegistry::new(FrankenModelRegistryConfig::default());
    let status = registry.status("unlimited-ocr", "int8");
    let value = match status {
        FrankenModelStatus::Ready(model) => json!({
            "model_id": model.model_id,
            "quant": model.quant,
            "status": "ready",
            "path": model.path,
            "verification": format!("{:?}", model.verification),
        }),
        FrankenModelStatus::Missing { model_id, quant, searched_roots } => json!({
            "model_id": model_id,
            "quant": quant,
            "status": "missing",
            "searched_roots": searched_roots,
            "remediation": "Run focr pull outside EduFusion request handling or set FOCR_MODEL_PATH/EDUFUSION_OCR_MODEL_DIR to a prepared .focrq file."
        }),
        FrankenModelStatus::Invalid { path, reason } => json!({
            "status": "invalid",
            "path": path,
            "reason": reason,
        }),
    };
    println!("{}", serde_json::to_string_pretty(&value).expect("json"));
}
```

- [ ] **Step 5: Run GREEN and commit**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_model_registry --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked
```

Expected: tests pass and example prints valid JSON.

Commit:

```bash
rtk git add crates/ocr-runtime/src/models.rs crates/ocr-runtime/tests/franken_model_registry.rs crates/ocr-runtime/examples/franken-model-status.rs
rtk git commit -m "feat(ocr): verify and report franken OCR models"
```

## Task 3: Feature-gated backend configuration and fail-closed construction

**Files:**
- Modify or create: `crates/ocr-runtime/src/backend/franken.rs`
- Modify: `crates/ocr-runtime/src/backend.rs` or split to `backend/mod.rs`
- Modify: `crates/ocr-runtime/src/lib.rs`
- Create: `crates/ocr-runtime/tests/franken_backend_config.rs`

- [ ] **Step 1: Write failing backend config tests**

Create tests asserting:

1. `FrankenOcrBackend::new(FrankenOcrConfig::explicit_model(missing_path))` returns `InvalidInput` and message contains `OCR model file does not exist`.
2. `FrankenOcrConfig::from_environment()` returns an error when `FOCR_MODEL_PATH` is unset or nonexistent.
3. Constructing with a present placeholder `.focrq` resolves model metadata but does not call OCR yet.

- [ ] **Step 2: Run RED test**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_backend_config --locked
```

Expected: FAIL because `FrankenOcrBackend` does not exist.

- [ ] **Step 3: Implement configuration only**

Implement `FrankenModelSource`, `FrankenOcrConfig`, and `FrankenOcrBackend { config, model_file }`. Do not call `franken_ocr::OcrEngine` in this task. `backend_id()` returns `"franken-ocr"` unless config overrides it.

- [ ] **Step 4: Run GREEN and commit**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_backend_config --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --locked
```

Commit:

```bash
rtk git add crates/ocr-runtime/src/backend* crates/ocr-runtime/src/lib.rs crates/ocr-runtime/tests/franken_backend_config.rs
rtk git commit -m "feat(ocr): add fail-closed franken backend config"
```

## Task 4: Region crop and temporary PNG adapter

**Files:**
- Modify: `crates/ocr-runtime/src/backend/franken.rs`
- Create: `crates/ocr-runtime/tests/franken_image_adapter.rs`

- [ ] **Step 1: Write failing crop tests**

Test a 4x3 grayscale `OcrImage` with distinct pixel values and a region `(1, 1, 2, 1)`. Assert the adapter helper returns a 2x1 PNG whose decoded grayscale pixels equal the requested source pixels. Also test fractional coordinates are rounded outward safely after `OcrRuntime::validate_request` has accepted them.

- [ ] **Step 2: Run RED test**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_image_adapter --locked
```

Expected: FAIL because crop helper does not exist.

- [ ] **Step 3: Implement crop helper**

Implement an adapter-private function such as:

```rust
pub(crate) fn crop_region_to_png_bytes(image: &OcrImage, region: &OcrRegion) -> FusionResult<Vec<u8>>;
```

Use `image::ImageBuffer<image::Luma<u8>, Vec<u8>>` and `image::codecs::png::PngEncoder`. Do not depend on `omr-engine`.

- [ ] **Step 4: Run GREEN and commit**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_image_adapter --locked
```

Commit:

```bash
rtk git add crates/ocr-runtime/src/backend/franken.rs crates/ocr-runtime/tests/franken_image_adapter.rs
rtk git commit -m "feat(ocr): adapt OCR regions to franken PNG inputs"
```

## Task 5: Real `franken_ocr::OcrEngine` backend and ignored smoke test

**Files:**
- Modify: `crates/ocr-runtime/Cargo.toml`
- Modify: `crates/ocr-runtime/src/models.rs`
- Modify: `crates/ocr-runtime/src/backend/franken.rs`
- Create: `fixtures/ocr/text-region/simple-name.png`
- Create: `crates/ocr-runtime/tests/franken_real_ocr.rs`
- Modify: `docs/20-modules/ocr-runtime/README.md`

- [ ] **Step 1: Add the non-default local path dependency**

In `crates/ocr-runtime/Cargo.toml`, add `dep:franken_ocr` to the `franken-ocr` feature and add a path dependency to the local sibling checkout:

```toml
[features]
default = []
franken-ocr = ["dep:image", "dep:serde_json", "dep:sha2", "dep:franken_ocr"]

[dependencies]
franken_ocr = { path = "../../../../franken_ocr", optional = true }
```

This dependency is non-default. Because Cargo only honors `[patch.crates-io]` entries from the root manifest, EduFusion may add a root patch for the sibling `asupersync` checkout if the local `franken_ocr` stack requires it. That patch must be documented, must remain inert for default EduFusion builds, and must not replace EduFusion's non-default feature boundary. Do not modify the sibling `franken_ocr`, `frankentorch`, `frankensqlite`, or `asupersync` repositories.

- [ ] **Step 2: Adapt model registry metadata from `franken_ocr::dist`**

In `crates/ocr-runtime/src/models.rs`, keep the existing EduFusion registry policy, but under `#[cfg(feature = "franken-ocr")]` use public upstream metadata:

```rust
#[cfg(feature = "franken-ocr")]
fn upstream_cache_models_dir() -> Option<PathBuf> {
    franken_ocr::dist::cache_models_dir().ok()
}

#[cfg(not(feature = "franken-ocr"))]
fn upstream_cache_models_dir() -> Option<PathBuf> {
    None
}
```

Add a feature-enabled manifest lookup helper that calls `franken_ocr::dist::builtin_manifest()` and extracts the selected model's `focrq` file and license notice. If the upstream manifest cannot be parsed, fall back to the existing EduFusion manifest/default filename behavior and return normal `Missing` or `Invalid` statuses. Never call `franken_ocr::dist::pull`.

- [ ] **Step 3: Generate a small OCR fixture**

Create `fixtures/ocr/text-region/simple-name.png` with high-contrast text such as `Alice`. Prefer a deterministic Rust helper or a simple committed asset generated once. Do not commit model files.

- [ ] **Step 4: Write ignored real OCR test**

Create `crates/ocr-runtime/tests/franken_real_ocr.rs`:

```rust
#![cfg(feature = "franken-ocr")]

use fusion_core::{ImageSize, Region};
use ocr_runtime::{
    FrankenOcrBackend, FrankenOcrConfig, OcrImage, OcrOptions, OcrRegion, OcrRegionKind,
    OcrRequest, OcrRuntime, OcrTextStatus,
};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[test]
#[ignore = "requires EDUFUSION_FRANKEN_OCR_MODEL pointing to a real .focrq model"]
fn recognizes_text_from_committed_png_fixture() {
    let model = std::env::var_os("EDUFUSION_FRANKEN_OCR_MODEL")
        .map(PathBuf::from)
        .expect("set EDUFUSION_FRANKEN_OCR_MODEL");
    let backend = FrankenOcrBackend::new(FrankenOcrConfig::explicit_model(model)).expect("backend");
    let bytes = std::fs::read("fixtures/ocr/text-region/simple-name.png").expect("fixture");
    let decoded = image::load_from_memory(&bytes).expect("decode").to_luma8();
    let (width, height) = decoded.dimensions();

    let request = OcrRequest {
        image: OcrImage {
            image_id: "simple-name".to_string(),
            size: ImageSize::new(width, height).expect("size"),
            pixels: decoded.into_raw(),
        },
        regions: vec![OcrRegion {
            region_id: "name".to_string(),
            label: "Name".to_string(),
            kind: OcrRegionKind::StudentName,
            rect: Region::new(0.0, 0.0, width as f32, height as f32).expect("region"),
            expected_language: Some("en".to_string()),
            metadata: BTreeMap::new(),
        }],
        options: OcrOptions::default(),
        source_image: None,
    };

    let results = OcrRuntime::new().recognize(&backend, request).expect("ocr succeeds");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].status, OcrTextStatus::Recognized);
    assert!(!results[0].text.trim().is_empty());
}
```

- [ ] **Step 5: Run RED or blocked feature test**

Run without a model to prove the test is safely ignored:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked
```

Expected: test is ignored.

When the user has provisioned a model, run:

```bash
EDUFUSION_FRANKEN_OCR_MODEL=/path/to/unlimited-ocr.v0.7.0.int8.focrq PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked -- --ignored
```

Expected after model provisioning: PASS with non-empty OCR output.

- [ ] **Step 6: Implement real backend recognition**

`FrankenOcrBackend` should hold `std::sync::Mutex<franken_ocr::OcrEngine>` or `std::sync::Arc<std::sync::Mutex<_>>`. Construct the engine with `franken_ocr::OcrEngine::new()` in `FrankenOcrBackend::new` after EduFusion has resolved and verified `FrankenModelFile`.

For each region, crop through the existing adapter, decode the crop PNG back into `image::DynamicImage`, and call:

```rust
engine.recognize_dynamic_with_model(self.resolved_model_path(), dynamic_image)
```

Prefer this in-memory API over temporary files so EduFusion does not alter franken_ocr's file-path behavior or cache state. Trim output and map non-empty text to `OcrTextStatus::Recognized`, empty text to `OcrTextStatus::Blank`, with confidence `1.0` for recognized text because franken_ocr does not expose calibrated per-region confidence. Map upstream model/config/load errors to `FusionError::invalid_input` when they indicate configuration/model readiness, and to `FusionError::recognition_failed` for OCR execution failures.

Do not set or clear `FOCR_MODEL_PATH`, `FOCR_MODEL_DIR`, `FOCR_MANIFEST_URL`, or other `FOCR_*` environment variables. Do not call `franken_ocr::dist::pull`. Do not modify the upstream repositories.

- [ ] **Step 7: Run GREEN feature tests and commit**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_backend_config --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked
```

Commit:

```bash
rtk git add Cargo.toml Cargo.lock crates/ocr-runtime/Cargo.toml crates/ocr-runtime/src/models.rs crates/ocr-runtime/src/backend/franken.rs crates/ocr-runtime/tests/franken_real_ocr.rs fixtures/ocr/text-region/simple-name.png docs/20-modules/ocr-runtime/README.md
rtk git commit -m "feat(ocr): recognize regions with franken OCR backend"
```

## Task 6: Documentation, dependency boundaries, final verification, and review gates

**Files:**
- Modify: `docs/20-modules/ocr-runtime/README.md`
- Modify: `docs/30-phases/phase2-ocr-runtime/design.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Document model maintenance**

Add exact operator commands:

```bash
/path/to/focr pull
export FOCR_MODEL_PATH=/opt/edufusion/models/unlimited-ocr.v0.7.0.int8.focrq
export EDUFUSION_OCR_MODEL_DIR=/opt/edufusion/models
cargo run -p ocr-runtime --features franken-ocr --example franken-model-status --locked
EDUFUSION_FRANKEN_OCR_MODEL=/opt/edufusion/models/unlimited-ocr.v0.7.0.int8.focrq cargo test -p ocr-runtime --features franken-ocr --test franken_real_ocr --locked -- --ignored
```

State that normal recognition never downloads model files.

- [ ] **Step 2: Run full verification**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt --check
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p ocr-runtime --features franken-ocr --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test --workspace --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo tree -p ocr-runtime --no-default-features --locked | (! grep -E 'franken_ocr|opencv|tesseract')
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo tree -p omr-engine --locked | (! grep -E 'ocr-runtime|franken_ocr|answer-sheet-engine|fusion-api|fusion-sdk')
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git diff --check
```

Run the markdown link checker used by earlier phases:

```bash
python - <<'PY'
from pathlib import Path
import re, sys
root = Path('docs')
errors = []
for path in root.rglob('*.md'):
    text = path.read_text()
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        target = target.split('#', 1)[0]
        if not target:
            continue
        if not (path.parent / target).resolve().exists():
            errors.append(f'{path}:{target}')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: all commands pass. If the real model is not yet provisioned, document that the ignored real OCR command is pending user model provisioning rather than claiming real OCR output is locally verified.

- [ ] **Step 3: Request two independent reviews**

Request:

1. Spec compliance review: verify implementation satisfies Phase 2.1 design, model registry ownership, offline provisioning, and real-OCR test gate.
2. Code/documentation quality review: verify maintainability, feature gates, error messages, temp-file cleanup, dependency boundaries, and operator docs.

- [ ] **Step 4: Commit final docs and review fixes**

Commit:

```bash
rtk git add docs/20-modules/ocr-runtime/README.md docs/30-phases/phase2-ocr-runtime/design.md docs/README.md
rtk git commit -m "docs(ocr): document franken OCR model operations"
```

## Final Handoff

After implementation, report:

- Commit SHAs for each task.
- Exact verification command outputs.
- Whether `EDUFUSION_FRANKEN_OCR_MODEL ... -- --ignored` passed or is waiting for offline model provisioning.
- Final `rtk git status --short` output.
- Review gate outcomes.
