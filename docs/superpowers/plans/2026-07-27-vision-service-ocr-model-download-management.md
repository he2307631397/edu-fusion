# Vision Service OCR Model Download Management Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Ship the approved first-version OCR model download management feature with config-gated `/admin` endpoints, async job progress, a configurable model store, built-in Franken manifest only, restart-required semantics, tests, docs, and commits.

**Architecture:** Add a structured `franken_ocr::dist` pull API that accepts an explicit destination directory and progress events. Re-export a small wrapper from `ocr-runtime`, then add `vision-service` config, in-memory job manager, Axum handlers, and documentation. Business OCR recognition remains read-only and never triggers downloads.

**Tech Stack:** Rust, Axum, Tokio, Serde, `tracing`, Franken OCR path dependency, `tower` route tests, `tempfile` unit tests.

---

## File Structure

- Modify `/Volumes/wdata/work/tech/franken_ocr/src/dist.rs`: add `PullOptions`, `PullProgressEvent`, `PullProgressPhase`, `pull_with_options`, and structured progress hooks while preserving existing `pull` behavior.
- Modify `/Volumes/wdata/work/tech/franken_ocr/src/lib.rs`: keep `dist` public, no new module required.
- Modify `/Volumes/wdata/work/tech/edu-fusion/crates/ocr-runtime/src/models.rs`: add a safe `FrankenModelDownloadSpec` and `pull_franken_model_to_dir` wrapper behind `franken-ocr`.
- Modify `/Volumes/wdata/work/tech/edu-fusion/crates/ocr-runtime/src/lib.rs`: export the new wrapper types.
- Modify `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/config.rs`: add `OcrModelDownloadConfig` with TOML support and validation.
- Create `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/ocr_model_admin.rs`: in-memory job manager, request/response DTOs, downloader trait, Franken downloader implementation, and tests.
- Modify `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/server/mod.rs`: include the job manager in `AppState` and mount admin routes.
- Modify `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/server/handlers.rs`: add status, start-download, and get-job handlers.
- Modify `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/error.rs`: add conflict, not found, and service unavailable HTTP errors.
- Modify `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/lib.rs`: export `ocr_model_admin`.
- Add tests in `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/tests/ocr_model_admin.rs` and extend config tests.
- Update `/Volumes/wdata/work/tech/edu-fusion/docs/40-services/vision-service/README.md` and `/Volumes/wdata/work/tech/edu-fusion/docs/20-modules/ocr-runtime/README.md`.

---

### Task 1: Franken OCR structured pull API

**Files:**
- Modify: `/Volumes/wdata/work/tech/franken_ocr/src/dist.rs`

- [ ] **Step 1: Write failing upstream tests**

Add tests inside `src/dist.rs` test module:

```rust
#[test]
fn pull_options_installs_into_explicit_models_dir() {
    let root = std::env::temp_dir().join(format!(
        "focr_pull_options_explicit_dir_{}_{}",
        std::process::id(),
        STAGING_NONCE.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&root).expect("create root");
    let events = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let seen = events.clone();
    let options = PullOptions {
        model: Some("unlimited-ocr"),
        quant: DEFAULT_QUANT,
        manifest_source: DEFAULT_MANIFEST_SOURCE,
        quiet: true,
        models_dir: Some(root.clone()),
    };

    let outcome = pull_with_options(options, |event| {
        seen.lock().unwrap().push(event.phase);
    });

    assert!(outcome.is_err(), "real network is not expected in this unit test");
    assert!(root.exists());
    assert!(events.lock().unwrap().contains(&PullProgressPhase::ManifestLoaded));
    let _ = std::fs::remove_dir_all(root);
}
```

- [ ] **Step 2: Run upstream focused test and verify RED**

Run:

```bash
cd /Volumes/wdata/work/tech/franken_ocr
rtk cargo test pull_options_installs_into_explicit_models_dir
```

Expected: fail to compile because `PullOptions`, `PullProgressPhase`, and `pull_with_options` do not exist.

- [ ] **Step 3: Add minimal structured API**

Add public types near `PullOutcome`:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PullProgressPhase {
    ManifestLoaded,
    CheckingCache,
    Downloading,
    Verifying,
    Installing,
    Installed,
    Cached,
}

#[derive(Debug, Clone)]
pub struct PullProgressEvent {
    pub phase: PullProgressPhase,
    pub filename: Option<String>,
    pub part_index: Option<usize>,
    pub total_parts: Option<usize>,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct PullOptions<'a> {
    pub model: Option<&'a str>,
    pub quant: &'a str,
    pub manifest_source: &'a str,
    pub quiet: bool,
    pub models_dir: Option<PathBuf>,
}
```

Add `pull_with_options(options, event_sink)` and refactor `pull` to call it with `models_dir: None`, preserving line callbacks by mapping events to `event.message`.

- [ ] **Step 4: Add progress inside install and download**

Change internal `install_file` and `download_remote_file` to receive `&mut impl FnMut(PullProgressEvent)`. Emit:

```rust
PullProgressEvent { phase: PullProgressPhase::CheckingCache, filename: Some(file.filename.clone()), part_index: None, total_parts: Some(file.parts.len()), downloaded_bytes: None, total_bytes: Some(file.size), message: format!("checking cache for {}", file.filename) }
```

Emit chunk-level downloading events from `stream_url` sink after incrementing `received` with aggregate `committed + received`.

- [ ] **Step 5: Run upstream tests and commit Franken OCR change**

Run:

```bash
cd /Volumes/wdata/work/tech/franken_ocr
rtk cargo fmt
rtk cargo test pull_options_installs_into_explicit_models_dir
rtk cargo test dist
rtk git status --short
```

Commit only `src/dist.rs` if green:

```bash
git add src/dist.rs
git commit -m "feat: support explicit OCR model pull directory"
```

---

### Task 2: OCR runtime download wrapper

**Files:**
- Modify: `/Volumes/wdata/work/tech/edu-fusion/crates/ocr-runtime/src/models.rs`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/crates/ocr-runtime/src/lib.rs`
- Test: `/Volumes/wdata/work/tech/edu-fusion/crates/ocr-runtime/tests/franken_model_registry.rs`

- [ ] **Step 1: Write failing wrapper tests**

Add tests:

```rust
#[test]
fn download_spec_rejects_unknown_model_before_network() {
    let root = temp_root("download-unknown-model");
    let error = ocr_runtime::pull_franken_model_to_dir(
        ocr_runtime::FrankenModelDownloadSpec {
            model: Some("unknown-model".to_string()),
            quant: "int8".to_string(),
            store_dir: root,
        },
        |_| {},
    )
    .expect_err("unknown model must fail");
    assert!(error.to_string().contains("manifest has no model"));
}
```

- [ ] **Step 2: Verify RED**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo test -p ocr-runtime download_spec_rejects_unknown_model_before_network --features franken-ocr
```

Expected: compile failure because wrapper types/functions do not exist.

- [ ] **Step 3: Implement wrapper**

Add:

```rust
#[cfg(feature = "franken-ocr")]
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenModelDownloadSpec {
    pub model: Option<String>,
    pub quant: String,
    pub store_dir: std::path::PathBuf,
}

#[cfg(feature = "franken-ocr")]
pub type FrankenModelDownloadProgress = franken_ocr::dist::PullProgressEvent;

#[cfg(feature = "franken-ocr")]
pub fn pull_franken_model_to_dir(
    spec: FrankenModelDownloadSpec,
    progress: impl FnMut(FrankenModelDownloadProgress),
) -> Result<franken_ocr::dist::PullOutcome, franken_ocr::error::FocrError> {
    franken_ocr::dist::pull_with_options(
        franken_ocr::dist::PullOptions {
            model: spec.model.as_deref(),
            quant: &spec.quant,
            manifest_source: franken_ocr::dist::DEFAULT_MANIFEST_SOURCE,
            quiet: true,
            models_dir: Some(spec.store_dir),
        },
        progress,
    )
}
```

Export the types from `lib.rs`.

- [ ] **Step 4: Run wrapper tests and commit**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo fmt
rtk cargo test -p ocr-runtime download_spec_rejects_unknown_model_before_network --features franken-ocr
rtk cargo test -p ocr-runtime --features franken-ocr
```

Commit:

```bash
git add crates/ocr-runtime/src/models.rs crates/ocr-runtime/src/lib.rs crates/ocr-runtime/tests/franken_model_registry.rs
git commit -m "feat: expose Franken OCR model download wrapper"
```

---

### Task 3: Vision-service config support

**Files:**
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/config.rs`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/tests/ocr_model_config.rs`

- [ ] **Step 1: Write failing config tests**

Add tests:

```rust
#[test]
fn ocr_model_download_defaults_disabled() {
    let config = ServiceConfig::default();
    assert!(!config.models.ocr.download.enabled);
    assert!(config.models.ocr.download.store_dir.is_none());
    assert_eq!(config.models.ocr.download.max_concurrent_jobs, 1);
}

#[test]
fn ocr_model_download_requires_store_dir_when_enabled() {
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = false;
    config.models.ocr.download.enabled = true;
    let error = config.validate().expect_err("store_dir is required");
    assert!(error.to_string().contains("models.ocr.download.store_dir is required"));
}

#[test]
fn ocr_model_download_store_dir_must_be_in_ocr_dirs() {
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = false;
    config.models.ocr.download.enabled = true;
    config.models.ocr.download.store_dir = Some(PathBuf::from("/models/ocr"));
    config.models.ocr.dirs = vec![PathBuf::from("/other")];
    let error = config.validate().expect_err("store_dir must be searchable");
    assert!(error.to_string().contains("models.ocr.download.store_dir must also be listed in models.ocr.dirs"));
}
```

- [ ] **Step 2: Verify RED**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo test -p vision-service ocr_model_download --no-default-features
```

Expected: compile failure because `download` config field does not exist.

- [ ] **Step 3: Implement config structs and TOML parsing**

Add:

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OcrModelDownloadConfig {
    pub enabled: bool,
    pub store_dir: Option<PathBuf>,
    pub max_concurrent_jobs: usize,
}
```

Add `pub download: OcrModelDownloadConfig` to `OcrModelConfig`, defaults, `FileOcrModelDownloadConfig`, and validation for enabled/store_dir/max_concurrent_jobs/store_dir-in-dirs.

- [ ] **Step 4: Run config tests and commit**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo fmt
rtk cargo test -p vision-service ocr_model_download --no-default-features
```

Commit:

```bash
git add services/vision-service/src/config.rs services/vision-service/tests/ocr_model_config.rs
git commit -m "feat: configure OCR model downloads"
```

---

### Task 4: In-memory admin job manager

**Files:**
- Create: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/ocr_model_admin.rs`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/lib.rs`

- [ ] **Step 1: Write failing manager tests in the new file**

Create tests using a fake downloader that sends two progress events and succeeds. Verify `start_download` returns a job id, `job` transitions to `succeeded`, percent reaches `100.0`, and rejected URLs fail JSON deserialization with unknown fields.

- [ ] **Step 2: Verify RED**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo test -p vision-service ocr_model_admin --no-default-features
```

Expected: compile errors for missing manager implementation.

- [ ] **Step 3: Implement manager and DTOs**

Implement:

```rust
#[derive(Debug, Clone)]
pub struct OcrModelAdminState {
    pub config: OcrModelDownloadConfig,
    jobs: Arc<Mutex<OcrModelDownloadJobs>>,
    downloader: Arc<dyn OcrModelDownloader>,
}
```

Use `tokio::task::spawn` for the async job. Use `spawn_blocking` inside the real Franken downloader. Use `#[serde(deny_unknown_fields)]` on request DTO so `url` is rejected.

- [ ] **Step 4: Run manager tests and commit**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo fmt
rtk cargo test -p vision-service ocr_model_admin --no-default-features
```

Commit:

```bash
git add services/vision-service/src/ocr_model_admin.rs services/vision-service/src/lib.rs
git commit -m "feat: add OCR model download job manager"
```

---

### Task 5: Admin HTTP routes

**Files:**
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/server/mod.rs`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/server/handlers.rs`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/error.rs`
- Add: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/tests/ocr_model_admin.rs`

- [ ] **Step 1: Write failing route tests**

Add tests that build a router with download disabled and with a fake enabled state. Verify:

```rust
GET /admin/ocr-models/status -> enabled false on default router
POST /admin/ocr-models/downloads -> 503 when disabled
POST /admin/ocr-models/downloads with {"url":"https://example.com/model"} -> 400 unknown field
POST /admin/ocr-models/downloads with {} -> 202 and job_id
GET /admin/ocr-models/downloads/{job_id} -> 200 with queued/running/succeeded payload
GET /admin/ocr-models/downloads/missing -> 404
```

- [ ] **Step 2: Verify RED**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo test -p vision-service ocr_model_admin_routes --no-default-features
```

Expected: route not found or missing helper APIs.

- [ ] **Step 3: Implement route mounting and handlers**

Add constants:

```rust
pub const OCR_MODEL_STATUS_PATH: &str = "/admin/ocr-models/status";
pub const OCR_MODEL_DOWNLOADS_PATH: &str = "/admin/ocr-models/downloads";
pub const OCR_MODEL_DOWNLOAD_JOB_PATH: &str = "/admin/ocr-models/downloads/{job_id}";
```

Add state field `pub ocr_model_admin: OcrModelAdminState`. Mount handlers with generic `State<AppState<S, OCR, OMR>>`.

- [ ] **Step 4: Run route tests and commit**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo fmt
rtk cargo test -p vision-service ocr_model_admin --no-default-features
rtk cargo test -p vision-service http_routes --no-default-features
```

Commit:

```bash
git add services/vision-service/src/server/mod.rs services/vision-service/src/server/handlers.rs services/vision-service/src/error.rs services/vision-service/tests/ocr_model_admin.rs
git commit -m "feat: expose OCR model download admin API"
```

---

### Task 6: Real Franken downloader and documentation

**Files:**
- Modify: `/Volumes/wdata/work/tech/edu-fusion/services/vision-service/src/ocr_model_admin.rs`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/docs/40-services/vision-service/README.md`
- Modify: `/Volumes/wdata/work/tech/edu-fusion/docs/20-modules/ocr-runtime/README.md`

- [ ] **Step 1: Write failing test for progress mapping**

Add a unit test that feeds a synthetic `FrankenModelDownloadProgress` with `downloaded_bytes = 50`, `total_bytes = 100`, `part_index = 0`, `total_parts = 2`, and verifies the public job response has `percent = 50.0`, `current_part = 1`, `total_parts = 2`, and no local absolute path.

- [ ] **Step 2: Verify RED**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo test -p vision-service maps_franken_progress_to_safe_job_response
```

Expected: missing mapping helper or wrong fields.

- [ ] **Step 3: Implement real downloader**

Use `ocr_runtime::pull_franken_model_to_dir` behind `#[cfg(feature = "franken-ocr")]`. Under `#[cfg(not(feature = "franken-ocr"))]`, return a safe failure explaining the binary was built without Franken OCR. Log progress with `tracing::info!` using model, quant, phase, file basename, part, bytes, and percent.

- [ ] **Step 4: Update docs**

Document config, unauthenticated admin warning, example `curl`, polling, trusted-network exposure, and restart required.

- [ ] **Step 5: Run final verification and commit**

Run:

```bash
cd /Volumes/wdata/work/tech/edu-fusion
rtk cargo fmt
rtk cargo test -p vision-service
rtk cargo check -p vision-service --no-default-features
rtk cargo test -p ocr-runtime --features franken-ocr
rtk git status --short
```

Commit:

```bash
git add services/vision-service/src/ocr_model_admin.rs docs/40-services/vision-service/README.md docs/20-modules/ocr-runtime/README.md
git commit -m "docs: document OCR model download administration"
```

---

## Self-Review

- Spec coverage: Tasks cover config gating, `/admin` endpoints, built-in manifest only, async jobs, structured progress, safe responses/logs, configurable `store_dir`, no hot reload, restart-required response, tests, docs, and commits.
- Placeholder scan: no `TBD`, `TODO`, `implement later`, or vague unchecked sections remain.
- Type consistency: the plan consistently uses `OcrModelDownloadConfig`, `OcrModelAdminState`, `OcrModelDownloadRequest`, `PullOptions`, `PullProgressEvent`, and `FrankenModelDownloadSpec`.

