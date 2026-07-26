# Phase 2 OCR Runtime Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add an optional OCR runtime boundary with deterministic backends and exam-runtime composition, without adding a real OCR model dependency or changing the default OMR path.

**Architecture:** Create a new lightweight `ocr-runtime` crate that owns OCR DTOs, request validation, `OcrBackend`, `NoopOcrBackend`, and `StaticFixtureOcrBackend`. `exam-runtime` depends on `ocr-runtime` and composes answer-sheet OMR results with OCR results only through explicit combined requests. `omr-engine` remains independent and must not depend on `ocr-runtime`.

**Tech Stack:** Rust workspace, `serde`, `serde_json`, `fusion-core` shared `ImageSize`/`Region`/`Confidence`/`ImageArtifact`/`FusionError`, existing `omr-engine::GrayImageBuffer` only at the `exam-runtime` adapter boundary, deterministic unit and integration tests, cargo metadata dependency checks.

---

## Scope Rules

- Default workspace builds must include only lightweight OCR DTOs and deterministic test backends.
- Do not add `franken_ocr`, model files, Python, command runners, HTTP service code, database models, scoring, UI, batch import, or production PDF ingestion.
- `omr-engine` must not depend on `ocr-runtime`.
- `ocr-runtime` must not depend on `omr-engine`; it defines its own `OcrImage` DTO so the OCR boundary can later accept images from API, SDK, or runtime adapters.
- `exam-runtime` may convert existing normalized `GrayImageBuffer` values into `ocr-runtime::OcrImage` for combined OMR plus OCR operations.
- OCR failures must not force OMR failure in the default combined path. OMR success plus OCR warnings is valid.
- Real OCR adapter work is documented as future `franken-ocr` feature-gated work only.

## File Structure

Create:

- `crates/ocr-runtime/Cargo.toml`  
  Defines the new crate, default-empty features, a reserved `franken-ocr` feature with no dependencies, and workspace lint inheritance.

- `crates/ocr-runtime/src/lib.rs`  
  Public crate facade. Exports DTOs, validation helpers, backend trait, deterministic backends, and a small `OcrRuntime` facade.

- `crates/ocr-runtime/src/types.rs`  
  Owns `OcrImage`, `OcrRequest`, `OcrOptions`, `OcrRegion`, `OcrRegionKind`, `OcrTextResult`, `OcrTextStatus`, `OcrEvidence`, `OcrWarning`, and `OcrError`.

- `crates/ocr-runtime/src/backend.rs`  
  Owns `OcrBackend`, `NoopOcrBackend`, `StaticFixtureOcrBackend`, and `StaticFixtureText`.

- `crates/ocr-runtime/tests/request_validation.rs`  
  Integration tests for image validation, region bounds, duplicate region IDs, and confidence threshold validation.

- `crates/ocr-runtime/tests/deterministic_backends.rs`  
  Integration tests for noop warnings and deterministic static fixture behavior.

- `crates/exam-runtime/src/ocr.rs`  
  Composition layer for explicit OCR requests and combined answer-sheet plus OCR output.

- `crates/exam-runtime/tests/answer_sheet_ocr_composition.rs`  
  Tests combined OMR plus OCR serialization and proves OCR warnings do not erase OMR success.

- `docs/20-modules/ocr-runtime/README.md`  
  Long-lived module documentation for the OCR runtime crate and future feature-gated adapter.

- `docs/30-phases/phase2-ocr-runtime/design.md`  
  Phase delivery documentation, boundaries, testing gates, and delivered Phase 1.8/1.9 prerequisite reminders.

Modify:

- `Cargo.toml`  
  Add `crates/ocr-runtime` to workspace members.

- `crates/exam-runtime/Cargo.toml`  
  Add `ocr-runtime = { path = "../ocr-runtime" }`.

- `crates/exam-runtime/src/lib.rs`  
  Export `pub mod ocr;` and add `answer-sheet-ocr` to `ExamRuntime::supported_pipelines()`.

- `docs/README.md`  
  Link the Phase 2 plan, phase doc, and OCR runtime module doc. Add `crates/ocr-runtime` to the module ownership table.

## Public API Shape

The first implementation should converge on these names and signatures. If implementation reveals a compile-time mismatch, update every call site and test in the same task.

```rust
pub struct OcrRuntime;

impl OcrRuntime {
    pub fn new() -> Self;
    pub fn capability(&self) -> &'static str;
    pub fn recognize<B: OcrBackend>(&self, backend: &B, request: OcrRequest) -> FusionResult<Vec<OcrTextResult>>;
}

pub trait OcrBackend {
    fn backend_id(&self) -> &'static str;
    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>>;
}
```

`OcrRuntime::recognize()` validates the request before calling the backend.

Core DTOs should serialize with snake_case enum variants:

```rust
pub struct OcrImage {
    pub image_id: String,
    pub size: ImageSize,
    pub pixels: Vec<u8>,
}

pub struct OcrRequest {
    pub image: OcrImage,
    pub regions: Vec<OcrRegion>,
    pub options: OcrOptions,
    pub source_image: Option<ImageArtifact>,
}

pub struct OcrOptions {
    pub low_confidence_threshold: f32,
    pub expected_language: Option<String>,
}

pub struct OcrRegion {
    pub region_id: String,
    pub label: String,
    pub kind: OcrRegionKind,
    pub rect: Region,
    pub expected_language: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

pub enum OcrRegionKind {
    StudentName,
    SchoolName,
    ClassName,
    SubjectiveAnswer,
    Other,
}

pub struct OcrTextResult {
    pub region_id: String,
    pub text: String,
    pub confidence: Confidence,
    pub backend: String,
    pub evidence: OcrEvidence,
    pub warnings: Vec<OcrWarning>,
    pub status: OcrTextStatus,
}

pub enum OcrTextStatus {
    Recognized,
    Blank,
    LowConfidence,
    BackendUnavailable,
    Failed,
}

pub struct OcrEvidence {
    pub region: Region,
    pub source_image: Option<ImageArtifact>,
}

pub enum OcrWarning {
    NoBackendConfigured { region_id: String },
    NoFixtureText { region_id: String },
    LowConfidence { region_id: String, confidence: Confidence, threshold: f32 },
    BackendMessage { region_id: String, message: String },
}

pub enum OcrError {
    EmptyImageId,
    EmptyImageData,
    PixelCountMismatch { expected: usize, actual: usize },
    EmptyRegionId,
    DuplicateRegionId { region_id: String },
    RegionOutOfBounds { region_id: String },
    InvalidLowConfidenceThreshold,
    BackendUnavailable { backend: String },
    BackendFailed { backend: String, message: String },
}
```

Validation maps these errors into `FusionError::invalid_input(...)`, `FusionError::unsupported(...)`, or `FusionError::recognition_failed(...)` at the public `FusionResult` boundary. Keep `OcrError` serializable and comparable for API compatibility, but do not replace the existing workspace error model.

## Task 1: Scaffold `ocr-runtime` with request validation

**Files:**
- Create: `crates/ocr-runtime/Cargo.toml`
- Create: `crates/ocr-runtime/src/lib.rs`
- Create: `crates/ocr-runtime/src/types.rs`
- Create: `crates/ocr-runtime/tests/request_validation.rs`
- Modify: `Cargo.toml`

- [ ] **Step 1: Write failing validation tests**

Create `crates/ocr-runtime/tests/request_validation.rs`:

```rust
use fusion_core::{FusionErrorKind, ImageSize, Region};
use ocr_runtime::{OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest, OcrRuntime};
use std::collections::BTreeMap;

fn image() -> OcrImage {
    OcrImage {
        image_id: "normalized-page-1".to_string(),
        size: ImageSize::new(100, 80).expect("size"),
        pixels: vec![240; 100 * 80],
    }
}

fn region(region_id: &str, rect: Region) -> OcrRegion {
    OcrRegion {
        region_id: region_id.to_string(),
        label: region_id.to_string(),
        kind: OcrRegionKind::StudentName,
        rect,
        expected_language: Some("zh-Hans".to_string()),
        metadata: BTreeMap::new(),
    }
}

#[test]
fn validates_non_empty_image_data() {
    let mut request = OcrRequest {
        image: image(),
        regions: vec![],
        options: OcrOptions::default(),
        source_image: None,
    };
    request.image.pixels.clear();

    let error = OcrRuntime::validate_request(&request).expect_err("empty image is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("image pixels must not be empty"));
}

#[test]
fn validates_pixel_count_matches_image_size() {
    let mut request = OcrRequest {
        image: image(),
        regions: vec![],
        options: OcrOptions::default(),
        source_image: None,
    };
    request.image.pixels.pop();

    let error = OcrRuntime::validate_request(&request).expect_err("wrong pixel count is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR image pixel count must be 8000, got 7999"));
}

#[test]
fn validates_region_bounds() {
    let request = OcrRequest {
        image: image(),
        regions: vec![region(
            "student_name",
            Region::new(95.0, 70.0, 10.0, 8.0).expect("region"),
        )],
        options: OcrOptions::default(),
        source_image: None,
    };

    let error = OcrRuntime::validate_request(&request).expect_err("region is out of bounds");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR region student_name is outside image bounds"));
}

#[test]
fn validates_duplicate_region_ids() {
    let request = OcrRequest {
        image: image(),
        regions: vec![
            region("student_name", Region::new(1.0, 1.0, 20.0, 10.0).expect("region")),
            region("student_name", Region::new(1.0, 20.0, 20.0, 10.0).expect("region")),
        ],
        options: OcrOptions::default(),
        source_image: None,
    };

    let error = OcrRuntime::validate_request(&request).expect_err("duplicate id is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("duplicate OCR region id: student_name"));
}

#[test]
fn validates_low_confidence_threshold() {
    let request = OcrRequest {
        image: image(),
        regions: vec![],
        options: OcrOptions {
            low_confidence_threshold: f32::NAN,
            expected_language: None,
        },
        source_image: None,
    };

    let error = OcrRuntime::validate_request(&request).expect_err("nan threshold is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR low confidence threshold must be finite and between 0.0 and 1.0"));
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p ocr-runtime --test request_validation
```

Expected: FAIL because package `ocr-runtime` does not exist yet.

- [ ] **Step 3: Add the crate manifest and workspace member**

Modify root `Cargo.toml` members:

```toml
members = [
    "crates/fusion-core",
    "crates/omr-engine",
    "crates/answer-sheet-engine",
    "crates/ocr-runtime",
    "crates/exam-runtime",
    "crates/fusion-api",
    "crates/fusion-sdk",
]
```

Create `crates/ocr-runtime/Cargo.toml`:

```toml
[package]
name = "ocr-runtime"
version = "0.1.0"
edition.workspace = true
license.workspace = true
repository.workspace = true

[features]
default = []
franken-ocr = []

[dependencies]
fusion-core = { path = "../fusion-core" }
serde = { workspace = true }

[lints]
workspace = true
```

- [ ] **Step 4: Implement DTOs and validation**

Create `crates/ocr-runtime/src/lib.rs`:

```rust
//! Optional OCR runtime boundary.

pub mod backend;
pub mod types;

pub use backend::{NoopOcrBackend, OcrBackend, StaticFixtureOcrBackend, StaticFixtureText};
pub use types::{
    OcrError, OcrEvidence, OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest,
    OcrTextResult, OcrTextStatus, OcrWarning,
};

use fusion_core::{FusionError, FusionResult};
use std::collections::BTreeSet;

/// OCR runtime facade for validating requests before dispatching to a backend.
#[derive(Debug, Default, Clone, Copy)]
pub struct OcrRuntime;

impl OcrRuntime {
    pub fn new() -> Self {
        Self
    }

    pub fn capability(&self) -> &'static str {
        "text-region-ocr"
    }

    pub fn validate_request(request: &OcrRequest) -> FusionResult<()> {
        if request.image.image_id.trim().is_empty() {
            return Err(FusionError::invalid_input("OCR image id must not be empty"));
        }
        if request.image.pixels.is_empty() {
            return Err(FusionError::invalid_input("OCR image pixels must not be empty"));
        }
        let expected = request.image.size.width as usize * request.image.size.height as usize;
        let actual = request.image.pixels.len();
        if actual != expected {
            return Err(FusionError::invalid_input(format!(
                "OCR image pixel count must be {expected}, got {actual}"
            )));
        }
        if !request.options.low_confidence_threshold.is_finite()
            || !(0.0..=1.0).contains(&request.options.low_confidence_threshold)
        {
            return Err(FusionError::invalid_input(
                "OCR low confidence threshold must be finite and between 0.0 and 1.0",
            ));
        }

        let mut region_ids = BTreeSet::new();
        for region in &request.regions {
            if region.region_id.trim().is_empty() {
                return Err(FusionError::invalid_input("OCR region id must not be empty"));
            }
            if !region_ids.insert(region.region_id.clone()) {
                return Err(FusionError::invalid_input(format!(
                    "duplicate OCR region id: {}",
                    region.region_id
                )));
            }
            if !region.rect.fits_in(request.image.size) {
                return Err(FusionError::invalid_input(format!(
                    "OCR region {} is outside image bounds",
                    region.region_id
                )));
            }
        }

        Ok(())
    }

    pub fn recognize<B: OcrBackend>(
        &self,
        backend: &B,
        request: OcrRequest,
    ) -> FusionResult<Vec<OcrTextResult>> {
        Self::validate_request(&request)?;
        backend.recognize_text(&request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ocr_runtime_reports_phase_two_scope() {
        assert_eq!(OcrRuntime::new().capability(), "text-region-ocr");
    }
}
```

Create `crates/ocr-runtime/src/types.rs`:

```rust
use fusion_core::{Confidence, ImageArtifact, ImageSize, Region};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrImage {
    pub image_id: String,
    pub size: ImageSize,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrRequest {
    pub image: OcrImage,
    pub regions: Vec<OcrRegion>,
    pub options: OcrOptions,
    pub source_image: Option<ImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrOptions {
    pub low_confidence_threshold: f32,
    pub expected_language: Option<String>,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            low_confidence_threshold: 0.85,
            expected_language: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrRegion {
    pub region_id: String,
    pub label: String,
    pub kind: OcrRegionKind,
    pub rect: Region,
    pub expected_language: Option<String>,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrRegionKind {
    StudentName,
    SchoolName,
    ClassName,
    SubjectiveAnswer,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrTextResult {
    pub region_id: String,
    pub text: String,
    pub confidence: Confidence,
    pub backend: String,
    pub evidence: OcrEvidence,
    pub warnings: Vec<OcrWarning>,
    pub status: OcrTextStatus,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrTextStatus {
    Recognized,
    Blank,
    LowConfidence,
    BackendUnavailable,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OcrEvidence {
    pub region: Region,
    pub source_image: Option<ImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrWarning {
    NoBackendConfigured { region_id: String },
    NoFixtureText { region_id: String },
    LowConfidence {
        region_id: String,
        confidence: Confidence,
        threshold: f32,
    },
    BackendMessage { region_id: String, message: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OcrError {
    EmptyImageId,
    EmptyImageData,
    PixelCountMismatch { expected: usize, actual: usize },
    EmptyRegionId,
    DuplicateRegionId { region_id: String },
    RegionOutOfBounds { region_id: String },
    InvalidLowConfidenceThreshold,
    BackendUnavailable { backend: String },
    BackendFailed { backend: String, message: String },
}
```

Create a temporary `crates/ocr-runtime/src/backend.rs` stub so the crate compiles until Task 2:

```rust
use crate::{OcrRequest, OcrTextResult};
use fusion_core::FusionResult;

pub trait OcrBackend {
    fn backend_id(&self) -> &'static str;
    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopOcrBackend;

#[derive(Debug, Default, Clone)]
pub struct StaticFixtureOcrBackend;

#[derive(Debug, Clone, PartialEq)]
pub struct StaticFixtureText;

impl OcrBackend for NoopOcrBackend {
    fn backend_id(&self) -> &'static str {
        "noop"
    }

    fn recognize_text(&self, _request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(Vec::new())
    }
}

impl OcrBackend for StaticFixtureOcrBackend {
    fn backend_id(&self) -> &'static str {
        "static-fixture"
    }

    fn recognize_text(&self, _request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(Vec::new())
    }
}
```

- [ ] **Step 5: Run validation tests**

Run:

```bash
rtk cargo test -p ocr-runtime --test request_validation
```

Expected: PASS, 5 tests pass.

- [ ] **Step 6: Run default workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: PASS. Existing OMR tests still pass, and `ocr-runtime` adds only lightweight compile/test work.

- [ ] **Step 7: Commit**

Run:

```bash
rtk git status --short
git add Cargo.toml crates/ocr-runtime
git commit -m "feat: add ocr runtime validation boundary"
```

Expected: Commit includes only Task 1 files.

## Task 2: Implement deterministic OCR backends

**Files:**
- Modify: `crates/ocr-runtime/src/backend.rs`
- Create: `crates/ocr-runtime/tests/deterministic_backends.rs`

- [ ] **Step 1: Write failing backend tests**

Create `crates/ocr-runtime/tests/deterministic_backends.rs`:

```rust
use fusion_core::{Confidence, ImageSize, Region};
use ocr_runtime::{
    NoopOcrBackend, OcrBackend, OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest,
    OcrRuntime, OcrTextStatus, OcrWarning, StaticFixtureOcrBackend, StaticFixtureText,
};
use std::collections::BTreeMap;

fn request() -> OcrRequest {
    OcrRequest {
        image: OcrImage {
            image_id: "normalized-page-1".to_string(),
            size: ImageSize::new(100, 80).expect("size"),
            pixels: vec![240; 100 * 80],
        },
        regions: vec![
            OcrRegion {
                region_id: "student_name".to_string(),
                label: "Student name".to_string(),
                kind: OcrRegionKind::StudentName,
                rect: Region::new(10.0, 10.0, 30.0, 12.0).expect("region"),
                expected_language: Some("zh-Hans".to_string()),
                metadata: BTreeMap::new(),
            },
            OcrRegion {
                region_id: "class_name".to_string(),
                label: "Class".to_string(),
                kind: OcrRegionKind::ClassName,
                rect: Region::new(10.0, 30.0, 30.0, 12.0).expect("region"),
                expected_language: Some("zh-Hans".to_string()),
                metadata: BTreeMap::new(),
            },
        ],
        options: OcrOptions {
            low_confidence_threshold: 0.85,
            expected_language: Some("zh-Hans".to_string()),
        },
        source_image: None,
    }
}

#[test]
fn noop_backend_returns_blank_results_with_clear_warnings() {
    let results = OcrRuntime::new()
        .recognize(&NoopOcrBackend, request())
        .expect("noop recognition");

    assert_eq!(results.len(), 2);
    assert_eq!(results[0].region_id, "student_name");
    assert_eq!(results[0].text, "");
    assert_eq!(results[0].confidence.value(), 0.0);
    assert_eq!(results[0].backend, "noop");
    assert_eq!(results[0].status, OcrTextStatus::BackendUnavailable);
    assert_eq!(
        results[0].warnings,
        vec![OcrWarning::NoBackendConfigured {
            region_id: "student_name".to_string()
        }]
    );
}

#[test]
fn static_fixture_backend_returns_configured_text() {
    let backend = StaticFixtureOcrBackend::new(vec![
        StaticFixtureText {
            region_id: "student_name".to_string(),
            text: "张三".to_string(),
            confidence: Confidence::new(0.96).expect("confidence"),
        },
        StaticFixtureText {
            region_id: "class_name".to_string(),
            text: "三年二班".to_string(),
            confidence: Confidence::new(0.91).expect("confidence"),
        },
    ])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(backend.backend_id(), "static-fixture");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].region_id, "student_name");
    assert_eq!(results[0].text, "张三");
    assert_eq!(results[0].confidence.value(), 0.96);
    assert_eq!(results[0].status, OcrTextStatus::Recognized);
    assert!(results[0].warnings.is_empty());
    assert_eq!(results[1].text, "三年二班");
}

#[test]
fn static_fixture_backend_reports_missing_fixture_text_per_region() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.96).expect("confidence"),
    }])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(results.len(), 2);
    assert_eq!(results[1].region_id, "class_name");
    assert_eq!(results[1].text, "");
    assert_eq!(results[1].status, OcrTextStatus::Blank);
    assert_eq!(
        results[1].warnings,
        vec![OcrWarning::NoFixtureText {
            region_id: "class_name".to_string()
        }]
    );
}

#[test]
fn static_fixture_backend_marks_low_confidence_results() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.5).expect("confidence"),
    }])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(results[0].status, OcrTextStatus::LowConfidence);
    assert_eq!(
        results[0].warnings,
        vec![OcrWarning::LowConfidence {
            region_id: "student_name".to_string(),
            confidence: Confidence::new(0.5).expect("confidence"),
            threshold: 0.85,
        }]
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p ocr-runtime --test deterministic_backends
```

Expected: FAIL because `StaticFixtureOcrBackend::new()` and backend result behavior are not implemented.

- [ ] **Step 3: Implement deterministic backends**

Replace `crates/ocr-runtime/src/backend.rs` with:

```rust
use crate::{
    OcrEvidence, OcrRequest, OcrTextResult, OcrTextStatus, OcrWarning,
};
use fusion_core::{Confidence, FusionError, FusionResult};
use std::collections::{BTreeMap, BTreeSet};

pub trait OcrBackend {
    fn backend_id(&self) -> &'static str;
    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopOcrBackend;

impl OcrBackend for NoopOcrBackend {
    fn backend_id(&self) -> &'static str {
        "noop"
    }

    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(request
            .regions
            .iter()
            .map(|region| OcrTextResult {
                region_id: region.region_id.clone(),
                text: String::new(),
                confidence: Confidence::clamp(0.0),
                backend: self.backend_id().to_string(),
                evidence: OcrEvidence {
                    region: region.rect,
                    source_image: request.source_image.clone(),
                },
                warnings: vec![OcrWarning::NoBackendConfigured {
                    region_id: region.region_id.clone(),
                }],
                status: OcrTextStatus::BackendUnavailable,
            })
            .collect())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticFixtureText {
    pub region_id: String,
    pub text: String,
    pub confidence: Confidence,
}

#[derive(Debug, Default, Clone)]
pub struct StaticFixtureOcrBackend {
    texts: BTreeMap<String, StaticFixtureText>,
}

impl StaticFixtureOcrBackend {
    pub fn new(texts: Vec<StaticFixtureText>) -> FusionResult<Self> {
        let mut seen = BTreeSet::new();
        let mut by_region = BTreeMap::new();
        for text in texts {
            if text.region_id.trim().is_empty() {
                return Err(FusionError::invalid_input(
                    "static OCR fixture region id must not be empty",
                ));
            }
            if !seen.insert(text.region_id.clone()) {
                return Err(FusionError::invalid_input(format!(
                    "duplicate static OCR fixture region id: {}",
                    text.region_id
                )));
            }
            by_region.insert(text.region_id.clone(), text);
        }
        Ok(Self { texts: by_region })
    }
}

impl OcrBackend for StaticFixtureOcrBackend {
    fn backend_id(&self) -> &'static str {
        "static-fixture"
    }

    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(request
            .regions
            .iter()
            .map(|region| match self.texts.get(&region.region_id) {
                Some(text) => {
                    let mut warnings = Vec::new();
                    let status = if text.confidence.value() < request.options.low_confidence_threshold {
                        warnings.push(OcrWarning::LowConfidence {
                            region_id: region.region_id.clone(),
                            confidence: text.confidence,
                            threshold: request.options.low_confidence_threshold,
                        });
                        OcrTextStatus::LowConfidence
                    } else if text.text.is_empty() {
                        OcrTextStatus::Blank
                    } else {
                        OcrTextStatus::Recognized
                    };
                    OcrTextResult {
                        region_id: region.region_id.clone(),
                        text: text.text.clone(),
                        confidence: text.confidence,
                        backend: self.backend_id().to_string(),
                        evidence: OcrEvidence {
                            region: region.rect,
                            source_image: request.source_image.clone(),
                        },
                        warnings,
                        status,
                    }
                }
                None => OcrTextResult {
                    region_id: region.region_id.clone(),
                    text: String::new(),
                    confidence: Confidence::clamp(0.0),
                    backend: self.backend_id().to_string(),
                    evidence: OcrEvidence {
                        region: region.rect,
                        source_image: request.source_image.clone(),
                    },
                    warnings: vec![OcrWarning::NoFixtureText {
                        region_id: region.region_id.clone(),
                    }],
                    status: OcrTextStatus::Blank,
                },
            })
            .collect())
    }
}
```

- [ ] **Step 4: Run backend tests**

Run:

```bash
rtk cargo test -p ocr-runtime --test deterministic_backends
```

Expected: PASS, 4 tests pass.

- [ ] **Step 5: Run all OCR runtime tests**

Run:

```bash
rtk cargo test -p ocr-runtime
```

Expected: PASS. Unit test and both integration test files pass.

- [ ] **Step 6: Commit**

Run:

```bash
rtk git status --short
git add crates/ocr-runtime/src/backend.rs crates/ocr-runtime/tests/deterministic_backends.rs
git commit -m "feat: add deterministic ocr backends"
```

Expected: Commit includes only Task 2 files.

## Task 3: Add explicit exam-runtime OCR composition

**Files:**
- Create: `crates/exam-runtime/src/ocr.rs`
- Create: `crates/exam-runtime/tests/answer_sheet_ocr_composition.rs`
- Modify: `crates/exam-runtime/Cargo.toml`
- Modify: `crates/exam-runtime/src/lib.rs`

- [ ] **Step 1: Write failing composition tests**

Create `crates/exam-runtime/tests/answer_sheet_ocr_composition.rs`:

```rust
use answer_sheet_engine::aggregate::FieldAnswer;
use exam_runtime::answer_sheet::{AnswerSheetRecognitionResult, AnswerSheetRecognitionStatus};
use exam_runtime::ocr::{recognize_answer_sheet_with_ocr, AnswerSheetOcrRequest};
use fusion_core::{Confidence, ImageSize, Region};
use ocr_runtime::{
    OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest, OcrTextStatus, OcrWarning,
    StaticFixtureOcrBackend, StaticFixtureText,
};
use std::collections::BTreeMap;

fn answer_sheet_result() -> AnswerSheetRecognitionResult {
    AnswerSheetRecognitionResult {
        status: AnswerSheetRecognitionStatus::Recognized,
        template_id: "real-answer-sheet-template".to_string(),
        answers: Vec::<FieldAnswer>::new(),
        source_image: None,
        normalized_image: None,
        marked_image: None,
        warnings: Vec::new(),
    }
}

fn ocr_request() -> OcrRequest {
    OcrRequest {
        image: OcrImage {
            image_id: "normalized-page-1".to_string(),
            size: ImageSize::new(100, 80).expect("size"),
            pixels: vec![240; 100 * 80],
        },
        regions: vec![OcrRegion {
            region_id: "student_name".to_string(),
            label: "Student name".to_string(),
            kind: OcrRegionKind::StudentName,
            rect: Region::new(10.0, 10.0, 30.0, 12.0).expect("region"),
            expected_language: Some("zh-Hans".to_string()),
            metadata: BTreeMap::new(),
        }],
        options: OcrOptions::default(),
        source_image: None,
    }
}

#[test]
fn combines_answer_sheet_omr_with_static_ocr_results() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.96).expect("confidence"),
    }])
    .expect("backend");

    let result = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("combined recognition");

    assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
    assert_eq!(result.answer_sheet.template_id, "real-answer-sheet-template");
    assert_eq!(result.ocr_text.len(), 1);
    assert_eq!(result.ocr_text[0].region_id, "student_name");
    assert_eq!(result.ocr_text[0].text, "张三");
    assert_eq!(result.ocr_text[0].status, OcrTextStatus::Recognized);
    assert!(result.warnings.is_empty());
}

#[test]
fn optional_ocr_warning_does_not_fail_successful_omr() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.50).expect("confidence"),
    }])
    .expect("backend");

    let result = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("combined recognition");

    assert_eq!(result.status, AnswerSheetRecognitionStatus::RecognizedWithWarnings);
    assert_eq!(result.answer_sheet.status, AnswerSheetRecognitionStatus::Recognized);
    assert_eq!(result.ocr_text[0].status, OcrTextStatus::LowConfidence);
    assert_eq!(
        result.ocr_text[0].warnings,
        vec![OcrWarning::LowConfidence {
            region_id: "student_name".to_string(),
            confidence: Confidence::new(0.50).expect("confidence"),
            threshold: 0.85,
        }]
    );
    assert_eq!(
        result.warnings,
        vec!["OCR region student_name requires review: low_confidence".to_string()]
    );
}

#[test]
fn combined_result_serializes_stable_omr_and_ocr_payload() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.96).expect("confidence"),
    }])
    .expect("backend");

    let result = recognize_answer_sheet_with_ocr(
        &backend,
        AnswerSheetOcrRequest {
            answer_sheet: answer_sheet_result(),
            ocr: ocr_request(),
            ocr_required: false,
        },
    )
    .expect("combined recognition");

    let json = serde_json::to_value(&result).expect("json");

    assert_eq!(json["status"], "recognized");
    assert_eq!(json["answer_sheet"]["template_id"], "real-answer-sheet-template");
    assert_eq!(json["ocr_text"][0]["region_id"], "student_name");
    assert_eq!(json["ocr_text"][0]["text"], "张三");
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p exam-runtime --test answer_sheet_ocr_composition
```

Expected: FAIL because `exam_runtime::ocr` and the `ocr-runtime` dependency do not exist in `exam-runtime` yet.

- [ ] **Step 3: Add `ocr-runtime` dependency and module export**

Modify `crates/exam-runtime/Cargo.toml` dependencies:

```toml
[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine" }
fusion-core = { path = "../fusion-core" }
omr-engine = { path = "../omr-engine" }
ocr-runtime = { path = "../ocr-runtime" }
serde = { workspace = true }
serde_json = { workspace = true }
```

Modify `crates/exam-runtime/src/lib.rs`:

```rust
//! Exam scenario orchestration boundary.

pub mod answer_sheet;
pub mod ocr;

/// Exam runtime facade for composing recognition pipelines.
#[derive(Debug, Default, Clone, Copy)]
pub struct ExamRuntime;

impl ExamRuntime {
    /// Creates a new exam runtime facade.
    pub fn new() -> Self {
        Self
    }

    /// Lists stable pipeline identifiers exposed by the current scaffold.
    pub fn supported_pipelines(&self) -> &'static [&'static str] {
        &["answer-sheet-recognition", "answer-sheet-ocr"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exam_runtime_exposes_answer_sheet_pipeline() {
        let runtime = ExamRuntime::new();
        assert!(runtime
            .supported_pipelines()
            .contains(&"answer-sheet-recognition"));
    }

    #[test]
    fn exam_runtime_exposes_explicit_answer_sheet_ocr_pipeline() {
        let runtime = ExamRuntime::new();
        assert!(runtime.supported_pipelines().contains(&"answer-sheet-ocr"));
    }
}
```

- [ ] **Step 4: Implement composition layer**

Create `crates/exam-runtime/src/ocr.rs`:

```rust
use crate::answer_sheet::{AnswerSheetRecognitionResult, AnswerSheetRecognitionStatus};
use fusion_core::{FusionError, FusionResult};
use ocr_runtime::{OcrBackend, OcrRequest, OcrRuntime, OcrTextResult, OcrTextStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq)]
pub struct AnswerSheetOcrRequest {
    pub answer_sheet: AnswerSheetRecognitionResult,
    pub ocr: OcrRequest,
    pub ocr_required: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetOcrResult {
    pub status: AnswerSheetRecognitionStatus,
    pub answer_sheet: AnswerSheetRecognitionResult,
    pub ocr_text: Vec<OcrTextResult>,
    pub warnings: Vec<String>,
}

pub fn recognize_answer_sheet_with_ocr<B: OcrBackend>(
    backend: &B,
    request: AnswerSheetOcrRequest,
) -> FusionResult<AnswerSheetOcrResult> {
    let ocr_text = OcrRuntime::new().recognize(backend, request.ocr)?;
    let warnings = collect_ocr_review_warnings(&ocr_text);

    if request.ocr_required && !warnings.is_empty() {
        return Err(FusionError::recognition_failed(format!(
            "required OCR failed review gate: {}",
            warnings.join("; ")
        )));
    }

    let status = map_combined_status(&request.answer_sheet, &warnings);
    Ok(AnswerSheetOcrResult {
        status,
        answer_sheet: request.answer_sheet,
        ocr_text,
        warnings,
    })
}

fn map_combined_status(
    answer_sheet: &AnswerSheetRecognitionResult,
    ocr_warnings: &[String],
) -> AnswerSheetRecognitionStatus {
    if !ocr_warnings.is_empty()
        && matches!(
            answer_sheet.status,
            AnswerSheetRecognitionStatus::Recognized
                | AnswerSheetRecognitionStatus::RecognizedWithWarnings
        )
    {
        AnswerSheetRecognitionStatus::RecognizedWithWarnings
    } else {
        answer_sheet.status.clone()
    }
}

fn collect_ocr_review_warnings(ocr_text: &[OcrTextResult]) -> Vec<String> {
    ocr_text
        .iter()
        .filter_map(|result| match result.status {
            OcrTextStatus::Recognized | OcrTextStatus::Blank => None,
            OcrTextStatus::LowConfidence => Some(format!(
                "OCR region {} requires review: low_confidence",
                result.region_id
            )),
            OcrTextStatus::BackendUnavailable => Some(format!(
                "OCR region {} requires review: backend_unavailable",
                result.region_id
            )),
            OcrTextStatus::Failed => Some(format!(
                "OCR region {} requires review: failed",
                result.region_id
            )),
        })
        .collect()
}
```

- [ ] **Step 5: Run composition tests**

Run:

```bash
rtk cargo test -p exam-runtime --test answer_sheet_ocr_composition
```

Expected: PASS, 3 tests pass.

- [ ] **Step 6: Run targeted existing OMR regression**

Run:

```bash
rtk cargo test -p exam-runtime --test real_answer_sheet_fixture
```

Expected: PASS, existing real answer-sheet fixture tests still pass.

- [ ] **Step 7: Commit**

Run:

```bash
rtk git status --short
git add crates/exam-runtime/Cargo.toml crates/exam-runtime/src/lib.rs crates/exam-runtime/src/ocr.rs crates/exam-runtime/tests/answer_sheet_ocr_composition.rs
git commit -m "feat: compose answer sheet ocr results"
```

Expected: Commit includes only Task 3 files.

## Task 4: Add documentation for OCR runtime and Phase 2 delivery

**Files:**
- Create: `docs/20-modules/ocr-runtime/README.md`
- Create: `docs/30-phases/phase2-ocr-runtime/design.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Write OCR runtime module doc**

Create `docs/20-modules/ocr-runtime/README.md`:

```markdown
# OCR Runtime Module

`ocr-runtime` owns EduFusion's optional text-region recognition boundary.

## Responsibilities

- Define OCR request and result DTOs for application-provided text regions.
- Validate image size, pixel data, OCR region bounds, duplicate region IDs, and confidence thresholds.
- Expose the `OcrBackend` trait for real or deterministic OCR implementations.
- Provide deterministic `NoopOcrBackend` and `StaticFixtureOcrBackend` implementations for development and tests.

## Non-responsibilities

- It does not perform OMR bubble recognition.
- It does not own answer-sheet template expansion.
- It does not add teacher review UI, scoring, database workflows, or service endpoints.
- It does not ingest PDFs in production.
- It does not include a real OCR model in the default build.

## Dependency boundary

`ocr-runtime` depends on `fusion-core` and serialization crates only. It must not depend on `omr-engine`.

`exam-runtime` may compose OMR and OCR outputs by converting normalized images into `OcrImage` requests and calling an explicit `OcrBackend`.

`omr-engine` must not depend on `ocr-runtime`.

## Feature gates

The default build includes only DTOs, validation, `NoopOcrBackend`, and `StaticFixtureOcrBackend`.

The reserved `franken-ocr` feature is for a future adapter to `franken_ocr` or a process/service wrapper. That adapter must not become a default dependency.
```

- [ ] **Step 2: Write Phase 2 delivery doc**

Create `docs/30-phases/phase2-ocr-runtime/design.md`:

```markdown
# Phase 2 OCR Runtime Delivery

Phase 2 introduces an optional OCR runtime boundary for text regions while preserving the Phase 1 OMR production boundary.

## Delivered in Phase 2.0

- `crates/ocr-runtime` with OCR DTOs, request validation, `OcrBackend`, `NoopOcrBackend`, and `StaticFixtureOcrBackend`.
- `exam-runtime` composition for explicit answer-sheet OMR plus OCR output.
- Tests for OCR request validation, deterministic backends, combined serialization, and default OMR regression.
- Documentation for the future `franken-ocr` feature gate.

## Preserved boundaries

- Default OMR remains `template coordinates + PNG/JPEG -> recognition JSON`.
- OCR is optional and explicit.
- A real OCR model is not included in the default build.
- Production PDF ingestion remains out of scope.
- `omr-engine` must not depend on `ocr-runtime`.

## Delivered Phase 1.8 prerequisites

Phase 1.8 has been delivered and remains a prerequisite for future OCR-aware template extensions:

1. Formal `AnswerSheetTemplate` JSON Schema.
2. Template lint/check CLI.
3. Stabilized overlay generation commands.
4. Improved schema validation ergonomics for external template generators.
5. Canonical app-to-runtime template handoff contract.

## Delivered Phase 1.9 prerequisites

Phase 1.9 has been delivered and remains a prerequisite for any future OCR API exposure:

1. Minimal `fusion-api` service skeleton.
2. Public DTO and error-code versioning.
3. API compatibility tests.
4. SDK and end-to-end API demos.
5. Production deployment and request/response docs.

## Future `franken_ocr` adapter shape

A future adapter should implement `ocr_runtime::OcrBackend` behind a non-default `franken-ocr` feature. It may call a Rust library, external process, or service wrapper, but it must keep model/runtime dependencies out of the default workspace build.

The adapter should return `OcrTextResult` values with original region evidence, confidence, backend ID, status, and warnings rather than applying business decisions.
```

- [ ] **Step 3: Update docs index**

Modify `docs/README.md`:

Add these links under `### 阶段设计` after the Phase 2 boundary design link:

```markdown
- `Phase 2 OCR Runtime Implementation Plan` -> `superpowers/plans/2026-07-25-phase2-ocr-runtime.md`
- `Phase 2 OCR Runtime Delivery` -> `30-phases/phase2-ocr-runtime/design.md`
```

Add this link under `### 模块设计`:

```markdown
- `OCR runtime module` -> `20-modules/ocr-runtime/README.md`
```

Add this row to the module ownership table after `answer-sheet-engine`:

```markdown
| `crates/ocr-runtime` | `20-modules/ocr-runtime/` | OCR DTO、文本区域识别后端接口、确定性测试后端、未来 OCR 适配器边界 |
```

- [ ] **Step 4: Run markdown link check**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re, sys
root = Path('docs')
errors = []
for md in root.rglob('*.md'):
    text = md.read_text(encoding='utf-8')
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path = target.split('#', 1)[0]
        if not path:
            continue
        resolved = (md.parent / path).resolve()
        if not resolved.exists():
            errors.append(f'{md}:{match.start()}: missing {target}')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 5: Commit**

Run:

```bash
rtk git status --short
git add docs/20-modules/ocr-runtime/README.md docs/30-phases/phase2-ocr-runtime/design.md docs/README.md
git commit -m "docs: document phase2 ocr runtime"
```

Expected: Commit includes only Task 4 documentation files.

## Task 5: Final Phase 2 boundary verification

**Files:**
- No source files should be modified in this task unless a verification command exposes a concrete bug from Tasks 1-4.

- [ ] **Step 1: Run formatting check**

Run:

```bash
rtk cargo fmt --check
```

Expected: PASS. If it fails, run `rtk cargo fmt`, inspect the diff, then rerun `rtk cargo fmt --check`.

- [ ] **Step 2: Run targeted OCR runtime tests**

Run:

```bash
rtk cargo test -p ocr-runtime
```

Expected: PASS. Request validation and deterministic backend tests pass.

- [ ] **Step 3: Run targeted exam-runtime tests**

Run:

```bash
rtk cargo test -p exam-runtime --test answer_sheet_ocr_composition
rtk cargo test -p exam-runtime --test real_answer_sheet_fixture
```

Expected: PASS. OCR composition tests and existing real answer-sheet regression tests pass.

- [ ] **Step 4: Run full workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: PASS. Existing OMR, answer-sheet, API, SDK, and new OCR runtime tests all pass.

- [ ] **Step 5: Prove default build has no heavy OCR dependency**

Run:

```bash
cargo tree -p ocr-runtime --no-default-features | tee /tmp/ocr-runtime-tree.txt
python3 - <<'PY'
from pathlib import Path
text = Path('/tmp/ocr-runtime-tree.txt').read_text()
for forbidden in ['franken', 'tesseract', 'opencv', 'ort', 'onnx', 'tokenizers', 'torch']:
    if forbidden in text.lower():
        raise SystemExit(f'forbidden default OCR dependency found: {forbidden}')
print('default_ocr_dependency_boundary=ok')
PY
```

Expected: `default_ocr_dependency_boundary=ok`.

- [ ] **Step 6: Prove dependency direction boundaries**

Run:

```bash
cargo metadata --format-version 1 --no-deps > /tmp/edufusion-metadata.json
python3 - <<'PY'
import json
from pathlib import Path
metadata = json.loads(Path('/tmp/edufusion-metadata.json').read_text())
packages = {pkg['name']: pkg for pkg in metadata['packages']}

def deps(name):
    return {dep['name'] for dep in packages[name]['dependencies']}

checks = [
    ('omr-engine', 'ocr-runtime'),
    ('omr-engine', 'answer-sheet-engine'),
    ('ocr-runtime', 'omr-engine'),
]
for source, forbidden in checks:
    if forbidden in deps(source):
        raise SystemExit(f'{source} must not depend on {forbidden}')
if 'ocr-runtime' not in deps('exam-runtime'):
    raise SystemExit('exam-runtime should depend on ocr-runtime for explicit OCR composition')
print('dependency_boundary=ok')
PY
```

Expected: `dependency_boundary=ok`.

- [ ] **Step 7: Run markdown link check**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re, sys
root = Path('docs')
errors = []
for md in root.rglob('*.md'):
    text = md.read_text(encoding='utf-8')
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path = target.split('#', 1)[0]
        if not path:
            continue
        resolved = (md.parent / path).resolve()
        if not resolved.exists():
            errors.append(f'{md}:{match.start()}: missing {target}')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 8: Commit verification fixes if needed**

If Steps 1-7 required source or doc fixes, commit only those fixes:

```bash
rtk git status --short
git add Cargo.toml crates/ocr-runtime crates/exam-runtime docs/20-modules/ocr-runtime/README.md docs/30-phases/phase2-ocr-runtime/design.md docs/README.md
git commit -m "fix: close phase2 ocr runtime verification gaps"
```

Expected: No commit is needed if all previous task commits already satisfy final verification.

## Final Review Checklist

Before claiming Phase 2.0 complete, verify every item below with command output or committed files:

- `crates/ocr-runtime` exists and is a workspace member.
- `OcrBackend`, `NoopOcrBackend`, and `StaticFixtureOcrBackend` are implemented and tested.
- OCR request validation rejects empty images, pixel count mismatch, duplicate region IDs, out-of-bounds regions, and invalid confidence thresholds.
- `exam-runtime` exposes explicit `answer-sheet-ocr` composition.
- Existing real answer-sheet OMR fixture tests still pass.
- Default dependency checks show no real OCR/model/OpenCV dependency in `ocr-runtime`.
- Dependency metadata proves `omr-engine` does not depend on `ocr-runtime` or `answer-sheet-engine`, and `ocr-runtime` does not depend on `omr-engine`.
- Docs mention the delivered Phase 1.8 and Phase 1.9 prerequisites without describing them as deferred backlog.
- Docs mention the future non-default `franken-ocr` adapter boundary.
- Working tree is clean after final commits.

## Two-Stage Review Handoff

After implementation and verification, request two reviews:

1. **Spec compliance review:** Confirm Phase 2 scope, Phase 1.8/1.9 delivered prerequisite preservation, default OCR dependency boundary, and OMR independence.
2. **Code quality review:** Confirm idiomatic Rust, clean DTO design, deterministic tests, serialization stability, and maintainable module boundaries.

Do not merge or claim final completion until Critical and Important review findings are fixed or explicitly documented as non-blocking with evidence.
