# Phase 1 Answer Sheet Recognition Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build EduFusion Phase 1 answer-sheet OMR recognition as a template-driven, CPU-runnable, testable foundational API service, following the OMRChecker analysis for template expansion, marker alignment, ROI sampling, global/local thresholding, and review assets.

**Architecture:** Implement the OMRChecker-inspired pipeline as pure Rust service boundaries rather than a file-system batch tool. `answer-sheet-engine` owns template parsing and field-block expansion, `omr-engine` owns image normalization and bubble classification, `exam-runtime` composes one recognition request, and `fusion-api`/`fusion-sdk` expose stable DTOs without scoring or school-specific workflows.

**Tech Stack:** Rust 2021 workspace, `serde`/`serde_json` for stable contracts, `image` for MVP grayscale and synthetic image tests, optional later OpenCV binding behind a feature for marker template matching and perspective correction, Cargo tests for regression coverage.

---

## 1. Hard Scope Decisions

### 1.1 Phase 1 includes

1. OMRChecker-style template system:
   - page dimensions
   - default bubble dimensions
   - field blocks
   - `q1..50` field range expansion
   - built-in field types equivalent to `QTYPE_MCQ4`, `QTYPE_MCQ5`, integer bubbles, and custom bubbles
   - field-block expansion into per-bubble ROI specs
2. OMRChecker-style image and recognition pipeline:
   - image decode to grayscale
   - normalize to template page size for deterministic ROI sampling
   - four-corner marker alignment abstraction based on `CropOnMarkers`
   - page contour fallback abstraction based on `CropPage`, not required as the first working path
   - rectangular ROI mean-gray sampling
   - global threshold based on sorted bubble means and largest jump
   - local per-field threshold based on OMRChecker `get_local_threshold`
   - marked decision using `mean_gray < threshold`
   - single-choice, multiple-choice, blank, ambiguous, and multi-marked status handling
3. Foundational API output:
   - request DTO
   - response DTO
   - field-level answers
   - per-bubble evidence
   - quality metrics
   - warnings and review-needed flags
4. Review assets as abstract artifact references:
   - normalized image reference
   - marked image reference
   - debug metrics
   - no direct business decision about storage backend
5. Tests:
   - pure unit tests for templates and thresholds
   - synthetic grayscale image tests for ROI sampling
   - runtime contract tests
   - API serialization tests

### 1.2 Phase 1 excludes

1. No teacher review UI.
2. No scoring, answer keys, grade calculation, section scoring, or exam result business logic.
3. No school, class, student, paper, or question-bank database model.
4. No CSV append workflow copied from OMRChecker.
5. No file moving side effects like `Manual/MultiMarkedFiles`.
6. No OCR main-chain implementation.
7. No VLM or LLM recognition chain.
8. No hard dependency on one deployment storage layout.

### 1.3 OCR policy

OCR is not part of Phase 1 OMR recognition. Future OCR capabilities should be integrated through a narrow adapter boundary that delegates to `franken_ocr`. If EduFusion needs more OCR models, the preferred path is to extend or contribute adapters to the open-source `franken_ocr` project, then consume them through EduFusion's OCR boundary. EduFusion itself should not become an OCR model zoo.

---

## 2. OMRChecker Reference Mapping

| OMRChecker reference | EduFusion implementation target | Phase 1 decision |
| --- | --- | --- |
| `src/template.py` `Template` and `FieldBlock` | `answer-sheet-engine::template` and `answer-sheet-engine::layout` | Reimplement clean Rust types and validation |
| `src/utils/parsing.py` field ranges | `answer-sheet-engine::field_range` | Support `prefixN..M`, for example `q1..50` |
| `src/processors/CropOnMarkers.py` | `omr-engine::normalize::MarkerAligner` | Primary alignment abstraction |
| `src/processors/CropPage.py` | `omr-engine::normalize::PageContourAligner` | Later fallback, interface first |
| `ImageUtils.four_point_transform` | `omr-engine::geometry::PerspectiveTransform` | Keep pure interface, implementation may start deterministic/no-op in synthetic tests |
| `ImageInstanceOps.read_omr_response()` | `omr-engine::recognize::OmrEngine::recognize` | Core pipeline |
| `get_global_threshold` | `omr-engine::threshold::global_threshold` | Implement immediately |
| `get_local_threshold` | `omr-engine::threshold::local_threshold` | Implement immediately |
| detection overlay image | `omr-engine::review::ReviewRenderer` | Produce artifact abstraction first, image writing optional |
| `evaluation.py` | Out of scope | Do not implement in Phase 1 |
| CSV and directory recursion | Out of scope | Do not implement in Phase 1 |

---

## 3. File Structure

### 3.1 Workspace configuration

- Modify: `Cargo.toml`
  - Add shared workspace dependencies.
- Modify: `crates/*/Cargo.toml`
  - Add local dependencies only where used.

### 3.2 `fusion-core`

- Modify: `crates/fusion-core/src/lib.rs`
- Optional split when file grows:
  - Create: `crates/fusion-core/src/geometry.rs`
  - Create: `crates/fusion-core/src/error.rs`
  - Create: `crates/fusion-core/src/artifact.rs`

Responsibilities:
- shared geometry and confidence primitives
- artifact references
- evidence model
- error kinds and result alias

### 3.3 `answer-sheet-engine`

- Modify: `crates/answer-sheet-engine/src/lib.rs`
- Create: `crates/answer-sheet-engine/src/template.rs`
- Create: `crates/answer-sheet-engine/src/field_range.rs`
- Create: `crates/answer-sheet-engine/src/layout.rs`
- Create: `crates/answer-sheet-engine/src/aggregate.rs`

Responsibilities:
- parse/validate answer-sheet templates
- expand field labels and field blocks
- group raw bubble results into field answers
- no scoring and no business entities

### 3.4 `omr-engine`

- Modify: `crates/omr-engine/src/lib.rs`
- Create: `crates/omr-engine/src/config.rs`
- Create: `crates/omr-engine/src/geometry.rs`
- Create: `crates/omr-engine/src/image_buffer.rs`
- Create: `crates/omr-engine/src/normalize.rs`
- Create: `crates/omr-engine/src/sampling.rs`
- Create: `crates/omr-engine/src/threshold.rs`
- Create: `crates/omr-engine/src/classify.rs`
- Create: `crates/omr-engine/src/review.rs`

Responsibilities:
- pure OMR algorithm types and pipeline
- grayscale image buffer abstraction
- marker/page normalization interfaces
- ROI sampling
- threshold calculation
- bubble classification
- review artifact metadata

### 3.5 `exam-runtime`

- Modify: `crates/exam-runtime/src/lib.rs`
- Create: `crates/exam-runtime/src/answer_sheet.rs`

Responsibilities:
- compose one recognition request
- call template expansion
- call OMR engine
- aggregate field answers
- return stable result
- no scoring, DB, queue, or school workflow

### 3.6 `fusion-api`

- Modify: `crates/fusion-api/src/lib.rs`
- Create: `crates/fusion-api/src/answer_sheet.rs`

Responsibilities:
- public DTOs for answer-sheet recognition
- JSON serialization contract tests
- map runtime status to API status
- no HTTP server required in Phase 1 unless explicitly approved later

### 3.7 `fusion-sdk`

- Modify: `crates/fusion-sdk/src/lib.rs`
- Create: `crates/fusion-sdk/src/answer_sheet.rs`

Responsibilities:
- typed client request builder
- endpoint path constants
- no network client required in initial Phase 1 unless explicitly approved later

---

## 4. Implementation Tasks

### Task 1: Workspace dependencies and shared serialization baseline

**Files:**
- Modify: `Cargo.toml`
- Modify: `crates/fusion-core/Cargo.toml`
- Modify: `crates/omr-engine/Cargo.toml`
- Modify: `crates/answer-sheet-engine/Cargo.toml`
- Modify: `crates/exam-runtime/Cargo.toml`
- Modify: `crates/fusion-api/Cargo.toml`
- Modify: `crates/fusion-sdk/Cargo.toml`

- [ ] **Step 1: Add workspace dependencies**

Add this to root `Cargo.toml` after `[workspace.package]`:

```toml
[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }
thiserror = "1"
```

- [ ] **Step 2: Add dependency references to crate manifests**

`crates/fusion-core/Cargo.toml`:

```toml
[dependencies]
serde = { workspace = true }
thiserror = { workspace = true }
```

`crates/omr-engine/Cargo.toml`:

```toml
[dependencies]
fusion-core = { path = "../fusion-core" }
image = { workspace = true }
serde = { workspace = true }
```

`crates/answer-sheet-engine/Cargo.toml`:

```toml
[dependencies]
fusion-core = { path = "../fusion-core" }
omr-engine = { path = "../omr-engine" }
serde = { workspace = true }
```

`crates/exam-runtime/Cargo.toml`:

```toml
[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine" }
fusion-core = { path = "../fusion-core" }
omr-engine = { path = "../omr-engine" }
serde = { workspace = true }
```

`crates/fusion-api/Cargo.toml`:

```toml
[dependencies]
fusion-core = { path = "../fusion-core" }
serde = { workspace = true }
```

`crates/fusion-sdk/Cargo.toml`:

```toml
[dependencies]
fusion-api = { path = "../fusion-api" }
serde = { workspace = true }
```

- [ ] **Step 3: Verify dependency graph**

Run:

```bash
cargo metadata --no-deps
```

Expected: command succeeds and all six workspace crates are listed.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml crates/*/Cargo.toml
git commit -m "chore: add phase 1 workspace dependencies"
```

### Task 2: Shared core primitives for geometry, artifacts, evidence, and errors

**Files:**
- Modify: `crates/fusion-core/src/lib.rs`

- [ ] **Step 1: Replace current core primitives with serializable service primitives**

Use this complete file content:

```rust
//! Shared primitives for EduFusion crates.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A confidence score normalized to the inclusive range `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Confidence(f32);

impl Confidence {
    pub fn new(value: f32) -> FusionResult<Self> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(FusionError::invalid_input(
                "confidence must be finite and between 0.0 and 1.0",
            ))
        }
    }

    pub fn clamp(value: f32) -> Self {
        Self(value.clamp(0.0, 1.0))
    }

    pub fn value(self) -> f32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

impl ImageSize {
    pub fn new(width: u32, height: u32) -> FusionResult<Self> {
        if width == 0 || height == 0 {
            return Err(FusionError::invalid_input(
                "image width and height must be greater than zero",
            ));
        }
        Ok(Self { width, height })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> FusionResult<Self> {
        if !x.is_finite() || !y.is_finite() {
            return Err(FusionError::invalid_input("point coordinates must be finite"));
        }
        Ok(Self { x, y })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Region {
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> FusionResult<Self> {
        if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
            return Err(FusionError::invalid_input("region coordinates must be finite"));
        }
        if width <= 0.0 || height <= 0.0 {
            return Err(FusionError::invalid_input(
                "region width and height must be greater than zero",
            ));
        }
        Ok(Self { x, y, width, height })
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn fits_in(self, size: ImageSize) -> bool {
        self.x >= 0.0
            && self.y >= 0.0
            && self.right() <= size.width as f32
            && self.bottom() <= size.height as f32
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageArtifact {
    pub artifact_ref: String,
    pub artifact_type: ImageArtifactType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageArtifactType {
    Source,
    Normalized,
    MarkedReview,
    Debug,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub page: u32,
    pub region: Region,
    pub confidence: Confidence,
    pub evidence_type: EvidenceType,
    pub metrics: Vec<EvidenceMetric>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceType {
    BubbleRoi,
    MarkerMatch,
    PageContour,
    ReviewImage,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceMetric {
    pub name: String,
    pub value: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FusionError {
    kind: FusionErrorKind,
    message: String,
}

impl FusionError {
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::InvalidInput, message)
    }

    pub fn template_invalid(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::TemplateInvalid, message)
    }

    pub fn template_mismatch(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::TemplateMismatch, message)
    }

    pub fn image_decode(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::ImageDecode, message)
    }

    pub fn marker_not_found(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::MarkerNotFound, message)
    }

    pub fn recognition_failed(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::RecognitionFailed, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::Unsupported, message)
    }

    fn new(kind: FusionErrorKind, message: impl Into<String>) -> Self {
        Self { kind, message: message.into() }
    }

    pub fn kind(&self) -> &FusionErrorKind {
        &self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for FusionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for FusionError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FusionErrorKind {
    InvalidInput,
    TemplateInvalid,
    TemplateMismatch,
    ImageDecode,
    MarkerNotFound,
    RecognitionFailed,
    Unsupported,
}

pub type FusionResult<T> = Result<T, FusionError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_accepts_values_between_zero_and_one() {
        let confidence = Confidence::new(0.95).expect("valid confidence");
        assert_eq!(confidence.value(), 0.95);
    }

    #[test]
    fn confidence_rejects_nan() {
        let error = Confidence::new(f32::NAN).expect_err("nan is invalid");
        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    }

    #[test]
    fn region_rejects_empty_dimensions() {
        let error = Region::new(0.0, 0.0, 0.0, 10.0).expect_err("zero width is invalid");
        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    }

    #[test]
    fn region_checks_image_bounds() {
        let region = Region::new(10.0, 10.0, 20.0, 30.0).expect("valid region");
        let size = ImageSize::new(40, 40).expect("valid size");
        assert!(region.fits_in(size));
    }
}
```

- [ ] **Step 2: Run core tests**

Run:

```bash
cargo test -p fusion-core
```

Expected: all `fusion-core` tests pass.

- [ ] **Step 3: Commit**

```bash
git add crates/fusion-core/src/lib.rs crates/fusion-core/Cargo.toml Cargo.toml
git commit -m "feat: add shared recognition primitives"
```

### Task 3: Answer-sheet field range expansion

**Files:**
- Create: `crates/answer-sheet-engine/src/field_range.rs`
- Modify: `crates/answer-sheet-engine/src/lib.rs`

- [ ] **Step 1: Create field range parser tests and implementation**

Create `crates/answer-sheet-engine/src/field_range.rs`:

```rust
use fusion_core::{FusionError, FusionResult};

pub fn expand_field_labels(labels: &[String]) -> FusionResult<Vec<String>> {
    let mut expanded = Vec::new();
    for label in labels {
        expanded.extend(expand_one_label(label)?);
    }
    Ok(expanded)
}

fn expand_one_label(label: &str) -> FusionResult<Vec<String>> {
    let trimmed = label.trim();
    if trimmed.is_empty() {
        return Err(FusionError::template_invalid("field label must not be empty"));
    }

    let Some((start, end)) = trimmed.split_once("..") else {
        return Ok(vec![trimmed.to_string()]);
    };

    let (start_prefix, start_number) = split_prefix_number(start)?;
    let (end_prefix, end_number) = split_prefix_number(end)?;

    if !end_prefix.is_empty() && start_prefix != end_prefix {
        return Err(FusionError::template_invalid(format!(
            "field range prefixes must match: {start}..{end}"
        )));
    }
    if start_number > end_number {
        return Err(FusionError::template_invalid(format!(
            "field range start must be less than or equal to end: {trimmed}"
        )));
    }

    Ok((start_number..=end_number)
        .map(|number| format!("{start_prefix}{number}"))
        .collect())
}

fn split_prefix_number(value: &str) -> FusionResult<(&str, u32)> {
    let split_at = value
        .char_indices()
        .find(|(_, ch)| ch.is_ascii_digit())
        .map(|(index, _)| index)
        .ok_or_else(|| FusionError::template_invalid(format!("field label has no number: {value}")))?;
    let (prefix, number) = value.split_at(split_at);
    if prefix.is_empty() {
        return Err(FusionError::template_invalid(format!(
            "field label prefix must not be empty: {value}"
        )));
    }
    let number = number
        .parse::<u32>()
        .map_err(|_| FusionError::template_invalid(format!("invalid field label number: {value}")))?;
    Ok((prefix, number))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expands_omrchecker_style_question_range() {
        let labels = vec!["q1..4".to_string()];
        assert_eq!(
            expand_field_labels(&labels).expect("range expands"),
            vec!["q1", "q2", "q3", "q4"]
        );
    }

    #[test]
    fn preserves_explicit_labels() {
        let labels = vec!["student_id".to_string(), "q1..2".to_string()];
        assert_eq!(
            expand_field_labels(&labels).expect("labels expand"),
            vec!["student_id", "q1", "q2"]
        );
    }

    #[test]
    fn rejects_descending_ranges() {
        let labels = vec!["q5..3".to_string()];
        let error = expand_field_labels(&labels).expect_err("descending range is invalid");
        assert!(error.message().contains("start must be less"));
    }
}
```

- [ ] **Step 2: Export module**

Modify `crates/answer-sheet-engine/src/lib.rs` by adding this at the top after the crate doc comment:

```rust
pub mod field_range;
```

- [ ] **Step 3: Run tests**

Run:

```bash
cargo test -p answer-sheet-engine field_range
```

Expected: field range tests pass.

- [ ] **Step 4: Commit**

```bash
git add crates/answer-sheet-engine/src/lib.rs crates/answer-sheet-engine/src/field_range.rs
git commit -m "feat: expand answer sheet field ranges"
```

### Task 4: Answer-sheet template model and field-block expansion

**Files:**
- Create: `crates/answer-sheet-engine/src/template.rs`
- Create: `crates/answer-sheet-engine/src/layout.rs`
- Modify: `crates/answer-sheet-engine/src/lib.rs`

- [ ] **Step 1: Create template types**

Create `crates/answer-sheet-engine/src/template.rs`:

```rust
use fusion_core::{ImageSize, Point, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetTemplate {
    pub template_id: String,
    pub version: String,
    pub page: ImageSize,
    pub defaults: TemplateDefaults,
    pub field_blocks: Vec<FieldBlock>,
    pub output_columns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDefaults {
    pub bubble_width: f32,
    pub bubble_height: f32,
    pub empty_value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldBlock {
    pub block_id: String,
    pub field_type: FieldType,
    pub field_labels: Vec<String>,
    pub bubble_values: Vec<String>,
    pub origin: Point,
    pub bubble_gap: Gap,
    pub label_gap: Gap,
    pub direction: BubbleDirection,
    pub bubble_size: Option<BubbleSize>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Gap {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BubbleSize {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldType {
    SingleChoice,
    MultipleChoice,
    DigitBubbles,
    CustomBubbles,
}

impl FieldType {
    pub fn allows_multiple(&self) -> bool {
        matches!(self, Self::MultipleChoice | Self::CustomBubbles)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BubbleDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleSpec {
    pub field_label: String,
    pub field_type: FieldType,
    pub value: String,
    pub region: Region,
}
```

- [ ] **Step 2: Create layout expansion implementation**

Create `crates/answer-sheet-engine/src/layout.rs`:

```rust
use crate::field_range::expand_field_labels;
use crate::template::{AnswerSheetTemplate, BubbleDirection, BubbleSize, BubbleSpec};
use fusion_core::{FusionError, FusionResult, Region};
use std::collections::HashSet;

pub fn expand_template_bubbles(template: &AnswerSheetTemplate) -> FusionResult<Vec<BubbleSpec>> {
    validate_template_identity(template)?;
    let mut seen = HashSet::new();
    let mut bubbles = Vec::new();

    for block in &template.field_blocks {
        if block.block_id.trim().is_empty() {
            return Err(FusionError::template_invalid("field block id must not be empty"));
        }
        if block.bubble_values.is_empty() {
            return Err(FusionError::template_invalid(format!(
                "field block {} must define bubble values",
                block.block_id
            )));
        }

        let labels = expand_field_labels(&block.field_labels)?;
        let bubble_size = block.bubble_size.unwrap_or(BubbleSize {
            width: template.defaults.bubble_width,
            height: template.defaults.bubble_height,
        });

        for (label_index, field_label) in labels.iter().enumerate() {
            if !seen.insert(field_label.clone()) {
                return Err(FusionError::template_invalid(format!(
                    "duplicate field label: {field_label}"
                )));
            }

            for (value_index, value) in block.bubble_values.iter().enumerate() {
                let region = bubble_region(template, block, label_index, value_index, bubble_size)?;
                bubbles.push(BubbleSpec {
                    field_label: field_label.clone(),
                    field_type: block.field_type.clone(),
                    value: value.clone(),
                    region,
                });
            }
        }
    }

    Ok(bubbles)
}

fn validate_template_identity(template: &AnswerSheetTemplate) -> FusionResult<()> {
    if template.template_id.trim().is_empty() {
        return Err(FusionError::template_invalid("template_id must not be empty"));
    }
    if template.version.trim().is_empty() {
        return Err(FusionError::template_invalid("template version must not be empty"));
    }
    if template.defaults.bubble_width <= 0.0 || template.defaults.bubble_height <= 0.0 {
        return Err(FusionError::template_invalid(
            "default bubble dimensions must be greater than zero",
        ));
    }
    Ok(())
}

fn bubble_region(
    template: &AnswerSheetTemplate,
    block: &crate::template::FieldBlock,
    label_index: usize,
    value_index: usize,
    bubble_size: BubbleSize,
) -> FusionResult<Region> {
    let label_offset_x = block.label_gap.x * label_index as f32;
    let label_offset_y = block.label_gap.y * label_index as f32;

    let (value_offset_x, value_offset_y) = match block.direction {
        BubbleDirection::Horizontal => (block.bubble_gap.x * value_index as f32, block.bubble_gap.y * value_index as f32),
        BubbleDirection::Vertical => (block.bubble_gap.x * value_index as f32, block.bubble_gap.y * value_index as f32),
    };

    let region = Region::new(
        block.origin.x + label_offset_x + value_offset_x,
        block.origin.y + label_offset_y + value_offset_y,
        bubble_size.width,
        bubble_size.height,
    )?;

    if !region.fits_in(template.page) {
        return Err(FusionError::template_invalid(format!(
            "bubble ROI for block {} is outside template page",
            block.block_id
        )));
    }

    Ok(region)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::template::{BubbleDirection, FieldBlock, FieldType, Gap, TemplateDefaults};
    use fusion_core::{ImageSize, Point};

    fn sample_template() -> AnswerSheetTemplate {
        AnswerSheetTemplate {
            template_id: "standard-choice-sheet-v1".to_string(),
            version: "1.0.0".to_string(),
            page: ImageSize { width: 300, height: 300 },
            defaults: TemplateDefaults {
                bubble_width: 10.0,
                bubble_height: 10.0,
                empty_value: "".to_string(),
            },
            field_blocks: vec![FieldBlock {
                block_id: "choice_block_1".to_string(),
                field_type: FieldType::SingleChoice,
                field_labels: vec!["q1..2".to_string()],
                bubble_values: vec!["A".to_string(), "B".to_string()],
                origin: Point { x: 20.0, y: 30.0 },
                bubble_gap: Gap { x: 15.0, y: 0.0 },
                label_gap: Gap { x: 0.0, y: 20.0 },
                direction: BubbleDirection::Horizontal,
                bubble_size: None,
            }],
            output_columns: vec!["q1..2".to_string()],
        }
    }

    #[test]
    fn expands_field_blocks_to_bubble_specs() {
        let bubbles = expand_template_bubbles(&sample_template()).expect("template expands");
        assert_eq!(bubbles.len(), 4);
        assert_eq!(bubbles[0].field_label, "q1");
        assert_eq!(bubbles[0].value, "A");
        assert_eq!(bubbles[1].region.x, 35.0);
        assert_eq!(bubbles[2].field_label, "q2");
        assert_eq!(bubbles[2].region.y, 50.0);
    }

    #[test]
    fn rejects_out_of_bounds_bubble() {
        let mut template = sample_template();
        template.field_blocks[0].origin.x = 295.0;
        let error = expand_template_bubbles(&template).expect_err("out of bounds is invalid");
        assert!(error.message().contains("outside template page"));
    }
}
```

- [ ] **Step 3: Export modules and compatibility type**

Modify `crates/answer-sheet-engine/src/lib.rs` to include:

```rust
pub mod field_range;
pub mod layout;
pub mod template;

pub use template::AnswerSheetTemplate;
```

Keep the existing smoke tests if they still compile, or update them to use `template::AnswerSheetTemplate` with public fields.

- [ ] **Step 4: Run tests**

Run:

```bash
cargo test -p answer-sheet-engine
```

Expected: all answer-sheet template and layout tests pass.

- [ ] **Step 5: Commit**

```bash
git add crates/answer-sheet-engine/src/lib.rs crates/answer-sheet-engine/src/template.rs crates/answer-sheet-engine/src/layout.rs
git commit -m "feat: expand answer sheet templates into bubble specs"
```

### Task 5: OMR grayscale image buffer and ROI sampling

**Files:**
- Create: `crates/omr-engine/src/image_buffer.rs`
- Create: `crates/omr-engine/src/sampling.rs`
- Modify: `crates/omr-engine/src/lib.rs`

- [ ] **Step 1: Create grayscale image abstraction**

Create `crates/omr-engine/src/image_buffer.rs`:

```rust
use fusion_core::{FusionError, FusionResult, ImageSize};

#[derive(Debug, Clone, PartialEq)]
pub struct GrayImageBuffer {
    size: ImageSize,
    pixels: Vec<u8>,
}

impl GrayImageBuffer {
    pub fn new(size: ImageSize, pixels: Vec<u8>) -> FusionResult<Self> {
        let expected = size.width as usize * size.height as usize;
        if pixels.len() != expected {
            return Err(FusionError::invalid_input(format!(
                "gray image pixel count must be {expected}, got {}",
                pixels.len()
            )));
        }
        Ok(Self { size, pixels })
    }

    pub fn filled(width: u32, height: u32, value: u8) -> FusionResult<Self> {
        let size = ImageSize::new(width, height)?;
        Self::new(size, vec![value; width as usize * height as usize])
    }

    pub fn size(&self) -> ImageSize {
        self.size
    }

    pub fn get(&self, x: u32, y: u32) -> Option<u8> {
        if x >= self.size.width || y >= self.size.height {
            return None;
        }
        Some(self.pixels[y as usize * self.size.width as usize + x as usize])
    }

    pub fn set(&mut self, x: u32, y: u32, value: u8) -> FusionResult<()> {
        if x >= self.size.width || y >= self.size.height {
            return Err(FusionError::invalid_input("pixel coordinate is outside image"));
        }
        let index = y as usize * self.size.width as usize + x as usize;
        self.pixels[index] = value;
        Ok(())
    }
}
```

- [ ] **Step 2: Create ROI mean-gray sampler**

Create `crates/omr-engine/src/sampling.rs`:

```rust
use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, Region};

pub fn mean_gray(image: &GrayImageBuffer, region: Region) -> FusionResult<f32> {
    if !region.fits_in(image.size()) {
        return Err(FusionError::template_mismatch("ROI is outside normalized image"));
    }

    let x0 = region.x.round() as u32;
    let y0 = region.y.round() as u32;
    let x1 = region.right().round() as u32;
    let y1 = region.bottom().round() as u32;

    let mut sum = 0u64;
    let mut count = 0u64;
    for y in y0..y1 {
        for x in x0..x1 {
            sum += image.get(x, y).expect("bounds checked") as u64;
            count += 1;
        }
    }

    if count == 0 {
        return Err(FusionError::invalid_input("ROI contains no pixels"));
    }

    Ok(sum as f32 / count as f32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fusion_core::{ImageSize, Region};

    #[test]
    fn samples_mean_gray_from_rectangular_roi() {
        let mut image = GrayImageBuffer::filled(4, 4, 200).expect("image");
        image.set(1, 1, 50).expect("set");
        image.set(2, 1, 50).expect("set");
        image.set(1, 2, 50).expect("set");
        image.set(2, 2, 50).expect("set");
        let region = Region::new(1.0, 1.0, 2.0, 2.0).expect("region");
        assert_eq!(mean_gray(&image, region).expect("mean"), 50.0);
    }

    #[test]
    fn rejects_roi_outside_image() {
        let image = GrayImageBuffer::filled(4, 4, 200).expect("image");
        let region = Region::new(3.0, 3.0, 2.0, 2.0).expect("region");
        let error = mean_gray(&image, region).expect_err("outside ROI rejected");
        assert_eq!(error.kind(), &fusion_core::FusionErrorKind::TemplateMismatch);
        assert!(ImageSize::new(4, 4).is_ok());
    }
}
```

- [ ] **Step 3: Export modules**

Modify `crates/omr-engine/src/lib.rs` to include:

```rust
pub mod image_buffer;
pub mod sampling;
```

- [ ] **Step 4: Run tests**

Run:

```bash
cargo test -p omr-engine sampling
```

Expected: sampling tests pass.

- [ ] **Step 5: Commit**

```bash
git add crates/omr-engine/src/lib.rs crates/omr-engine/src/image_buffer.rs crates/omr-engine/src/sampling.rs
git commit -m "feat: sample OMR bubble ROI grayscale values"
```

### Task 6: OMRChecker-style global and local thresholding

**Files:**
- Create: `crates/omr-engine/src/config.rs`
- Create: `crates/omr-engine/src/threshold.rs`
- Modify: `crates/omr-engine/src/lib.rs`

- [ ] **Step 1: Create threshold configuration**

Create `crates/omr-engine/src/config.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ThresholdConfig {
    pub min_gap: f32,
    pub min_jump: f32,
    pub confident_surplus: f32,
    pub white_page_fallback_threshold: f32,
    pub black_page_fallback_threshold: f32,
    pub page_type: PageType,
}

impl Default for ThresholdConfig {
    fn default() -> Self {
        Self {
            min_gap: 30.0,
            min_jump: 25.0,
            confident_surplus: 5.0,
            white_page_fallback_threshold: 200.0,
            black_page_fallback_threshold: 100.0,
            page_type: PageType::White,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PageType {
    White,
    Black,
}
```

- [ ] **Step 2: Create threshold implementation**

Create `crates/omr-engine/src/threshold.rs`:

```rust
use crate::config::{PageType, ThresholdConfig};
use fusion_core::{FusionError, FusionResult};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThresholdDecision {
    pub threshold: f32,
    pub source: ThresholdSource,
    pub jump: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThresholdSource {
    LargestJump,
    LocalMinMax,
    GlobalFallback,
    PageFallback,
}

pub fn global_threshold(values: &[f32], config: ThresholdConfig) -> FusionResult<ThresholdDecision> {
    if values.is_empty() {
        return Err(FusionError::recognition_failed(
            "global threshold requires at least one bubble value",
        ));
    }

    let mut sorted = finite_sorted(values)?;
    if sorted.len() < 2 {
        return Ok(page_fallback(config));
    }

    let (index, jump) = largest_jump(&sorted);
    if jump >= config.min_jump {
        Ok(ThresholdDecision {
            threshold: (sorted[index] + sorted[index + 1]) / 2.0,
            source: ThresholdSource::LargestJump,
            jump,
        })
    } else {
        Ok(page_fallback(config))
    }
}

pub fn local_threshold(values: &[f32], global: f32, config: ThresholdConfig) -> FusionResult<ThresholdDecision> {
    if values.is_empty() {
        return Err(FusionError::recognition_failed(
            "local threshold requires at least one bubble value",
        ));
    }

    let sorted = finite_sorted(values)?;
    if sorted.len() < 2 {
        return Ok(ThresholdDecision {
            threshold: global,
            source: ThresholdSource::GlobalFallback,
            jump: 0.0,
        });
    }

    let min = sorted[0];
    let max = sorted[sorted.len() - 1];
    if sorted.len() < 3 {
        let gap = max - min;
        if gap >= config.min_gap {
            return Ok(ThresholdDecision {
                threshold: (min + max) / 2.0,
                source: ThresholdSource::LocalMinMax,
                jump: gap,
            });
        }
        return Ok(ThresholdDecision {
            threshold: global,
            source: ThresholdSource::GlobalFallback,
            jump: gap,
        });
    }

    let (index, jump) = largest_jump(&sorted);
    if jump >= config.min_jump {
        Ok(ThresholdDecision {
            threshold: (sorted[index] + sorted[index + 1]) / 2.0,
            source: ThresholdSource::LargestJump,
            jump,
        })
    } else {
        Ok(ThresholdDecision {
            threshold: global,
            source: ThresholdSource::GlobalFallback,
            jump,
        })
    }
}

fn finite_sorted(values: &[f32]) -> FusionResult<Vec<f32>> {
    if values.iter().any(|value| !value.is_finite()) {
        return Err(FusionError::recognition_failed("threshold values must be finite"));
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|left, right| left.partial_cmp(right).expect("finite values sort"));
    Ok(sorted)
}

fn largest_jump(sorted: &[f32]) -> (usize, f32) {
    sorted
        .windows(2)
        .enumerate()
        .map(|(index, pair)| (index, pair[1] - pair[0]))
        .max_by(|left, right| left.1.partial_cmp(&right.1).expect("finite jumps sort"))
        .expect("at least two values")
}

fn page_fallback(config: ThresholdConfig) -> ThresholdDecision {
    ThresholdDecision {
        threshold: match config.page_type {
            PageType::White => config.white_page_fallback_threshold,
            PageType::Black => config.black_page_fallback_threshold,
        },
        source: ThresholdSource::PageFallback,
        jump: 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn global_threshold_uses_largest_jump() {
        let decision = global_threshold(&[210.0, 205.0, 80.0, 82.0], ThresholdConfig::default())
            .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::LargestJump);
        assert_eq!(decision.threshold, 143.5);
    }

    #[test]
    fn global_threshold_falls_back_for_flat_values() {
        let decision = global_threshold(&[201.0, 205.0, 208.0], ThresholdConfig::default())
            .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::PageFallback);
        assert_eq!(decision.threshold, 200.0);
    }

    #[test]
    fn local_threshold_uses_min_max_for_two_options() {
        let decision = local_threshold(&[70.0, 210.0], 150.0, ThresholdConfig::default())
            .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::LocalMinMax);
        assert_eq!(decision.threshold, 140.0);
    }

    #[test]
    fn local_threshold_falls_back_to_global_when_jump_is_small() {
        let decision = local_threshold(&[180.0, 190.0, 195.0, 200.0], 150.0, ThresholdConfig::default())
            .expect("threshold");
        assert_eq!(decision.source, ThresholdSource::GlobalFallback);
        assert_eq!(decision.threshold, 150.0);
    }
}
```

- [ ] **Step 3: Export modules**

Modify `crates/omr-engine/src/lib.rs` to include:

```rust
pub mod config;
pub mod threshold;
```

- [ ] **Step 4: Run threshold tests**

Run:

```bash
cargo test -p omr-engine threshold
```

Expected: threshold tests pass.

- [ ] **Step 5: Commit**

```bash
git add crates/omr-engine/src/lib.rs crates/omr-engine/src/config.rs crates/omr-engine/src/threshold.rs
git commit -m "feat: add OMRChecker-style thresholding"
```

### Task 7: Bubble classification and field-level OMR output

**Files:**
- Create: `crates/omr-engine/src/classify.rs`
- Modify: `crates/omr-engine/src/lib.rs`

- [ ] **Step 1: Create classification types and implementation**

Create `crates/omr-engine/src/classify.rs`:

```rust
use fusion_core::{Confidence, Evidence, EvidenceMetric, EvidenceType, FusionResult, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleMeasurement {
    pub field_label: String,
    pub value: String,
    pub region: Region,
    pub mean_gray: f32,
    pub threshold: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BubbleResult {
    pub field_label: String,
    pub value: String,
    pub region: Region,
    pub mean_gray: f32,
    pub threshold: f32,
    pub marked: bool,
    pub confidence: Confidence,
    pub evidence: Evidence,
}

pub fn classify_bubble(measurement: BubbleMeasurement) -> FusionResult<BubbleResult> {
    let marked = measurement.mean_gray < measurement.threshold;
    let distance = (measurement.mean_gray - measurement.threshold).abs();
    let confidence = Confidence::clamp(distance / 80.0);
    let evidence = Evidence {
        page: 1,
        region: measurement.region,
        confidence,
        evidence_type: EvidenceType::BubbleRoi,
        metrics: vec![
            EvidenceMetric { name: "mean_gray".to_string(), value: measurement.mean_gray },
            EvidenceMetric { name: "threshold".to_string(), value: measurement.threshold },
            EvidenceMetric { name: "distance_from_threshold".to_string(), value: distance },
        ],
    };

    Ok(BubbleResult {
        field_label: measurement.field_label,
        value: measurement.value,
        region: measurement.region,
        mean_gray: measurement.mean_gray,
        threshold: measurement.threshold,
        marked,
        confidence,
        evidence,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_bubble_when_mean_gray_is_below_threshold() {
        let result = classify_bubble(BubbleMeasurement {
            field_label: "q1".to_string(),
            value: "A".to_string(),
            region: Region::new(0.0, 0.0, 10.0, 10.0).expect("region"),
            mean_gray: 80.0,
            threshold: 140.0,
        })
        .expect("classified");
        assert!(result.marked);
        assert!(result.confidence.value() > 0.7);
    }

    #[test]
    fn leaves_bubble_unmarked_when_mean_gray_is_above_threshold() {
        let result = classify_bubble(BubbleMeasurement {
            field_label: "q1".to_string(),
            value: "B".to_string(),
            region: Region::new(0.0, 0.0, 10.0, 10.0).expect("region"),
            mean_gray: 210.0,
            threshold: 140.0,
        })
        .expect("classified");
        assert!(!result.marked);
    }
}
```

- [ ] **Step 2: Export module**

Modify `crates/omr-engine/src/lib.rs` to include:

```rust
pub mod classify;
```

- [ ] **Step 3: Run tests**

Run:

```bash
cargo test -p omr-engine classify
```

Expected: classification tests pass.

- [ ] **Step 4: Commit**

```bash
git add crates/omr-engine/src/lib.rs crates/omr-engine/src/classify.rs
git commit -m "feat: classify OMR bubble measurements"
```

### Task 8: OMR engine pipeline for pre-normalized images

**Files:**
- Modify: `crates/omr-engine/src/lib.rs`

- [ ] **Step 1: Add pre-normalized recognition API**

Extend `crates/omr-engine/src/lib.rs` with this public API while keeping module exports from earlier tasks:

```rust
use crate::classify::{classify_bubble, BubbleMeasurement, BubbleResult};
use crate::config::ThresholdConfig;
use crate::image_buffer::GrayImageBuffer;
use crate::sampling::mean_gray;
use crate::threshold::{global_threshold, local_threshold};
use fusion_core::{FusionResult, ImageArtifact};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Default, Clone, Copy)]
pub struct OmrEngine;

impl OmrEngine {
    pub fn new() -> Self { Self }

    pub fn capability(&self) -> &'static str { "answer-sheet-omr" }

    pub fn recognize_normalized(&self, input: OmrInput) -> FusionResult<OmrOutput> {
        let mut means_by_field: BTreeMap<String, Vec<(usize, f32)>> = BTreeMap::new();
        let mut raw_means = Vec::new();

        for (index, bubble) in input.bubbles.iter().enumerate() {
            let mean = mean_gray(&input.image, bubble.region)?;
            raw_means.push(mean);
            means_by_field.entry(bubble.field_label.clone()).or_default().push((index, mean));
        }

        let global = global_threshold(&raw_means, input.options.thresholds)?;
        let mut thresholds = vec![global.threshold; input.bubbles.len()];

        for values in means_by_field.values() {
            let local_values: Vec<f32> = values.iter().map(|(_, mean)| *mean).collect();
            let local = local_threshold(&local_values, global.threshold, input.options.thresholds)?;
            for (index, _) in values {
                thresholds[*index] = local.threshold;
            }
        }

        let mut bubble_results = Vec::with_capacity(input.bubbles.len());
        for (index, bubble) in input.bubbles.iter().enumerate() {
            bubble_results.push(classify_bubble(BubbleMeasurement {
                field_label: bubble.field_label.clone(),
                value: bubble.value.clone(),
                region: bubble.region,
                mean_gray: raw_means[index],
                threshold: thresholds[index],
            })?);
        }

        let low_confidence_count = bubble_results
            .iter()
            .filter(|result| result.confidence.value() < input.options.review_confidence_threshold)
            .count();

        Ok(OmrOutput {
            status: if low_confidence_count == 0 { OmrStatus::Recognized } else { OmrStatus::RecognizedWithWarnings },
            normalized_image: input.normalized_image_ref,
            marked_image: None,
            bubble_results,
            quality: RecognitionQuality {
                global_threshold: global.threshold,
                low_confidence_bubbles: low_confidence_count,
            },
            warnings: if low_confidence_count == 0 {
                Vec::new()
            } else {
                vec![OmrWarning::LowConfidenceBubbles { count: low_confidence_count }]
            },
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OmrInput {
    pub image: GrayImageBuffer,
    pub bubbles: Vec<answer_sheet_engine_types::BubbleSpec>,
    pub options: OmrOptions,
    pub normalized_image_ref: Option<ImageArtifact>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct OmrOptions {
    pub thresholds: ThresholdConfig,
    pub review_confidence_threshold: f32,
}

impl Default for OmrOptions {
    fn default() -> Self {
        Self { thresholds: ThresholdConfig::default(), review_confidence_threshold: 0.85 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OmrOutput {
    pub status: OmrStatus,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
    pub bubble_results: Vec<BubbleResult>,
    pub quality: RecognitionQuality,
    pub warnings: Vec<OmrWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrStatus {
    Recognized,
    RecognizedWithWarnings,
    MarkerNotFound,
    TemplateMismatch,
    ImageQualityLow,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognitionQuality {
    pub global_threshold: f32,
    pub low_confidence_bubbles: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OmrWarning {
    LowConfidenceBubbles { count: usize },
}

pub mod answer_sheet_engine_types {
    pub use fusion_core::Region;

    #[derive(Debug, Clone, PartialEq)]
    pub struct BubbleSpec {
        pub field_label: String,
        pub value: String,
        pub region: Region,
    }
}
```

Implementation note: This task intentionally uses a local `answer_sheet_engine_types::BubbleSpec` compatibility shim to avoid a circular dependency from `omr-engine` to `answer-sheet-engine`. Task 9 maps answer-sheet bubble specs into this lower-level OMR bubble spec.

- [ ] **Step 2: Add synthetic recognition test**

Add this test module to `crates/omr-engine/src/lib.rs`:

```rust
#[cfg(test)]
mod pipeline_tests {
    use super::*;
    use fusion_core::Region;

    #[test]
    fn recognizes_marked_bubble_from_synthetic_normalized_image() {
        let mut image = GrayImageBuffer::filled(40, 20, 220).expect("image");
        for y in 5..15 {
            for x in 5..15 {
                image.set(x, y, 60).expect("set marked bubble");
            }
        }

        let input = OmrInput {
            image,
            bubbles: vec![
                answer_sheet_engine_types::BubbleSpec {
                    field_label: "q1".to_string(),
                    value: "A".to_string(),
                    region: Region::new(5.0, 5.0, 10.0, 10.0).expect("region"),
                },
                answer_sheet_engine_types::BubbleSpec {
                    field_label: "q1".to_string(),
                    value: "B".to_string(),
                    region: Region::new(20.0, 5.0, 10.0, 10.0).expect("region"),
                },
            ],
            options: OmrOptions { review_confidence_threshold: 0.5, ..OmrOptions::default() },
            normalized_image_ref: None,
        };

        let output = OmrEngine::new().recognize_normalized(input).expect("recognized");
        assert_eq!(output.status, OmrStatus::Recognized);
        assert!(output.bubble_results[0].marked);
        assert!(!output.bubble_results[1].marked);
    }
}
```

- [ ] **Step 3: Run tests**

Run:

```bash
cargo test -p omr-engine
```

Expected: all OMR tests pass.

- [ ] **Step 4: Commit**

```bash
git add crates/omr-engine/src/lib.rs
git commit -m "feat: recognize normalized OMR bubbles"
```

### Task 9: Answer aggregation without scoring or business coupling

**Files:**
- Create: `crates/answer-sheet-engine/src/aggregate.rs`
- Modify: `crates/answer-sheet-engine/src/lib.rs`

- [ ] **Step 1: Create aggregation model**

Create `crates/answer-sheet-engine/src/aggregate.rs`:

```rust
use crate::template::FieldType;
use fusion_core::{Confidence, Evidence};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FieldAnswer {
    pub field_label: String,
    pub selected: Vec<String>,
    pub status: FieldAnswerStatus,
    pub confidence: Confidence,
    pub evidence: Vec<Evidence>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldAnswerStatus {
    Recognized,
    Blank,
    MultipleMarked,
    Ambiguous,
    NeedsReview,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AggregationBubble {
    pub field_label: String,
    pub field_type: FieldType,
    pub value: String,
    pub marked: bool,
    pub confidence: Confidence,
    pub evidence: Evidence,
}

pub fn aggregate_answers(bubbles: Vec<AggregationBubble>, review_threshold: f32) -> Vec<FieldAnswer> {
    let mut grouped: BTreeMap<String, Vec<AggregationBubble>> = BTreeMap::new();
    for bubble in bubbles {
        grouped.entry(bubble.field_label.clone()).or_default().push(bubble);
    }

    grouped
        .into_iter()
        .map(|(field_label, bubbles)| aggregate_one(field_label, bubbles, review_threshold))
        .collect()
}

fn aggregate_one(field_label: String, bubbles: Vec<AggregationBubble>, review_threshold: f32) -> FieldAnswer {
    let selected: Vec<String> = bubbles
        .iter()
        .filter(|bubble| bubble.marked)
        .map(|bubble| bubble.value.clone())
        .collect();
    let min_confidence = bubbles
        .iter()
        .map(|bubble| bubble.confidence.value())
        .fold(1.0_f32, f32::min);
    let allows_multiple = bubbles
        .first()
        .map(|bubble| bubble.field_type.allows_multiple())
        .unwrap_or(false);

    let status = if min_confidence < review_threshold {
        FieldAnswerStatus::NeedsReview
    } else if selected.is_empty() {
        FieldAnswerStatus::Blank
    } else if selected.len() > 1 && !allows_multiple {
        FieldAnswerStatus::MultipleMarked
    } else {
        FieldAnswerStatus::Recognized
    };

    FieldAnswer {
        field_label,
        selected,
        status,
        confidence: Confidence::clamp(min_confidence),
        evidence: bubbles.into_iter().map(|bubble| bubble.evidence).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fusion_core::{EvidenceType, Region};

    fn bubble(value: &str, marked: bool, field_type: FieldType) -> AggregationBubble {
        let confidence = Confidence::new(0.95).expect("confidence");
        AggregationBubble {
            field_label: "q1".to_string(),
            field_type,
            value: value.to_string(),
            marked,
            confidence,
            evidence: Evidence {
                page: 1,
                region: Region::new(0.0, 0.0, 10.0, 10.0).expect("region"),
                confidence,
                evidence_type: EvidenceType::BubbleRoi,
                metrics: Vec::new(),
            },
        }
    }

    #[test]
    fn aggregates_single_choice_answer() {
        let answers = aggregate_answers(
            vec![bubble("A", true, FieldType::SingleChoice), bubble("B", false, FieldType::SingleChoice)],
            0.8,
        );
        assert_eq!(answers[0].selected, vec!["A"]);
        assert_eq!(answers[0].status, FieldAnswerStatus::Recognized);
    }

    #[test]
    fn flags_multi_marked_single_choice() {
        let answers = aggregate_answers(
            vec![bubble("A", true, FieldType::SingleChoice), bubble("B", true, FieldType::SingleChoice)],
            0.8,
        );
        assert_eq!(answers[0].status, FieldAnswerStatus::MultipleMarked);
    }
}
```

- [ ] **Step 2: Export aggregate module**

Modify `crates/answer-sheet-engine/src/lib.rs` to include:

```rust
pub mod aggregate;
```

- [ ] **Step 3: Run tests**

Run:

```bash
cargo test -p answer-sheet-engine aggregate
```

Expected: aggregation tests pass.

- [ ] **Step 4: Commit**

```bash
git add crates/answer-sheet-engine/src/lib.rs crates/answer-sheet-engine/src/aggregate.rs
git commit -m "feat: aggregate OMR bubbles into field answers"
```

### Task 10: Runtime recognition request composition

**Files:**
- Create: `crates/exam-runtime/src/answer_sheet.rs`
- Modify: `crates/exam-runtime/src/lib.rs`

- [ ] **Step 1: Create runtime request and result contract**

Create `crates/exam-runtime/src/answer_sheet.rs`:

```rust
use answer_sheet_engine::aggregate::{aggregate_answers, AggregationBubble, FieldAnswer};
use answer_sheet_engine::layout::expand_template_bubbles;
use answer_sheet_engine::template::AnswerSheetTemplate;
use fusion_core::{FusionResult, ImageArtifact};
use omr_engine::answer_sheet_engine_types;
use omr_engine::image_buffer::GrayImageBuffer;
use omr_engine::{OmrEngine, OmrInput, OmrOptions, OmrStatus};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetRequest {
    pub template: AnswerSheetTemplate,
    pub normalized_image: GrayImageBuffer,
    pub source_image: Option<ImageArtifact>,
    pub options: OmrOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetRecognitionResult {
    pub status: AnswerSheetRecognitionStatus,
    pub template_id: String,
    pub answers: Vec<FieldAnswer>,
    pub source_image: Option<ImageArtifact>,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AnswerSheetRecognitionStatus {
    Recognized,
    RecognizedWithWarnings,
    NeedsReview,
    TemplateMismatch,
    MarkerNotFound,
    Failed,
}

pub fn recognize_answer_sheet(request: RecognizeAnswerSheetRequest) -> FusionResult<AnswerSheetRecognitionResult> {
    let expanded = expand_template_bubbles(&request.template)?;
    let omr_bubbles: Vec<answer_sheet_engine_types::BubbleSpec> = expanded
        .iter()
        .map(|bubble| answer_sheet_engine_types::BubbleSpec {
            field_label: bubble.field_label.clone(),
            value: bubble.value.clone(),
            region: bubble.region,
        })
        .collect();

    let output = OmrEngine::new().recognize_normalized(OmrInput {
        image: request.normalized_image,
        bubbles: omr_bubbles,
        options: request.options,
        normalized_image_ref: None,
    })?;

    let aggregation_bubbles = output
        .bubble_results
        .iter()
        .zip(expanded.iter())
        .map(|(result, spec)| AggregationBubble {
            field_label: result.field_label.clone(),
            field_type: spec.field_type.clone(),
            value: result.value.clone(),
            marked: result.marked,
            confidence: result.confidence,
            evidence: result.evidence.clone(),
        })
        .collect();
    let answers = aggregate_answers(aggregation_bubbles, request.options.review_confidence_threshold);
    let needs_review = answers.iter().any(|answer| {
        !matches!(
            answer.status,
            answer_sheet_engine::aggregate::FieldAnswerStatus::Recognized
                | answer_sheet_engine::aggregate::FieldAnswerStatus::Blank
        )
    });

    Ok(AnswerSheetRecognitionResult {
        status: map_status(output.status, needs_review),
        template_id: request.template.template_id,
        answers,
        source_image: request.source_image,
        normalized_image: output.normalized_image,
        marked_image: output.marked_image,
        warnings: output.warnings.iter().map(|warning| format!("{warning:?}")).collect(),
    })
}

fn map_status(status: OmrStatus, needs_review: bool) -> AnswerSheetRecognitionStatus {
    match status {
        OmrStatus::Recognized if !needs_review => AnswerSheetRecognitionStatus::Recognized,
        OmrStatus::Recognized | OmrStatus::RecognizedWithWarnings => AnswerSheetRecognitionStatus::NeedsReview,
        OmrStatus::MarkerNotFound => AnswerSheetRecognitionStatus::MarkerNotFound,
        OmrStatus::TemplateMismatch => AnswerSheetRecognitionStatus::TemplateMismatch,
        OmrStatus::ImageQualityLow | OmrStatus::Failed => AnswerSheetRecognitionStatus::Failed,
    }
}
```

- [ ] **Step 2: Export runtime module**

Modify `crates/exam-runtime/src/lib.rs` to include:

```rust
pub mod answer_sheet;
```

- [ ] **Step 3: Add integration-style runtime test**

Add a test in `crates/exam-runtime/src/answer_sheet.rs` that builds a two-option synthetic image and confirms `q1` selects `A`. Use the sample template structure from Task 4 and the synthetic image pattern from Task 8.

- [ ] **Step 4: Run tests**

Run:

```bash
cargo test -p exam-runtime
```

Expected: runtime recognition test passes.

- [ ] **Step 5: Commit**

```bash
git add crates/exam-runtime/src/lib.rs crates/exam-runtime/src/answer_sheet.rs
git commit -m "feat: compose answer sheet recognition runtime"
```

### Task 11: Public API DTOs for foundational answer-sheet recognition service

**Files:**
- Create: `crates/fusion-api/src/answer_sheet.rs`
- Modify: `crates/fusion-api/src/lib.rs`

- [ ] **Step 1: Create API DTOs**

Create `crates/fusion-api/src/answer_sheet.rs`:

```rust
use fusion_core::{ImageArtifact, ImageSize, Region};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizeAnswerSheetApiRequest {
    pub template_id: String,
    pub image_ref: String,
    pub options: RecognizeAnswerSheetApiOptions,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizeAnswerSheetApiOptions {
    pub save_marked_image: bool,
    pub save_normalized_image: bool,
    pub include_debug: bool,
    pub review_confidence_threshold: f32,
}

impl Default for RecognizeAnswerSheetApiOptions {
    fn default() -> Self {
        Self {
            save_marked_image: true,
            save_normalized_image: true,
            include_debug: false,
            review_confidence_threshold: 0.85,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizeAnswerSheetApiResponse {
    pub status: String,
    pub template_id: String,
    pub image: RecognizedImageRefs,
    pub answers: Vec<ApiFieldAnswer>,
    pub quality: ApiRecognitionQuality,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecognizedImageRefs {
    pub source: String,
    pub normalized_image: Option<ImageArtifact>,
    pub marked_image: Option<ImageArtifact>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiFieldAnswer {
    pub field_label: String,
    pub selected: Vec<String>,
    pub status: String,
    pub confidence: f32,
    pub evidence: Vec<ApiBubbleEvidence>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiBubbleEvidence {
    pub value: Option<String>,
    pub region: Region,
    pub mean_gray: Option<f32>,
    pub threshold: Option<f32>,
    pub confidence: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiRecognitionQuality {
    pub page_size: Option<ImageSize>,
    pub global_threshold: Option<f32>,
    pub low_confidence_bubbles: usize,
    pub multi_marked_fields: Vec<String>,
    pub blank_fields: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_foundational_request_contract() {
        let request = RecognizeAnswerSheetApiRequest {
            template_id: "standard-choice-sheet-v1".to_string(),
            image_ref: "file://sheet.png".to_string(),
            options: RecognizeAnswerSheetApiOptions::default(),
        };
        let json = serde_json::to_string(&request).expect("serialize request");
        assert!(json.contains("standard-choice-sheet-v1"));
        assert!(json.contains("review_confidence_threshold"));
    }
}
```

- [ ] **Step 2: Export module**

Modify `crates/fusion-api/src/lib.rs` to include:

```rust
pub mod answer_sheet;
```

- [ ] **Step 3: Run API tests**

Run:

```bash
cargo test -p fusion-api
```

Expected: API serialization test passes.

- [ ] **Step 4: Commit**

```bash
git add crates/fusion-api/src/lib.rs crates/fusion-api/src/answer_sheet.rs
git commit -m "feat: add answer sheet recognition API DTOs"
```

### Task 12: SDK request builder without business workflow

**Files:**
- Create: `crates/fusion-sdk/src/answer_sheet.rs`
- Modify: `crates/fusion-sdk/src/lib.rs`

- [ ] **Step 1: Create SDK request builder**

Create `crates/fusion-sdk/src/answer_sheet.rs`:

```rust
use fusion_api::answer_sheet::{RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest};

pub const RECOGNIZE_ANSWER_SHEET_PATH: &str = "/v1/answer-sheets:recognize";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecognizeAnswerSheetBuilder {
    template_id: String,
    image_ref: String,
}

impl RecognizeAnswerSheetBuilder {
    pub fn new(template_id: impl Into<String>, image_ref: impl Into<String>) -> Self {
        Self { template_id: template_id.into(), image_ref: image_ref.into() }
    }

    pub fn build(self) -> RecognizeAnswerSheetApiRequest {
        RecognizeAnswerSheetApiRequest {
            template_id: self.template_id,
            image_ref: self.image_ref,
            options: RecognizeAnswerSheetApiOptions::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_foundational_recognition_request() {
        let request = RecognizeAnswerSheetBuilder::new("template-v1", "file://sheet.png").build();
        assert_eq!(RECOGNIZE_ANSWER_SHEET_PATH, "/v1/answer-sheets:recognize");
        assert_eq!(request.template_id, "template-v1");
        assert_eq!(request.image_ref, "file://sheet.png");
    }
}
```

- [ ] **Step 2: Export module**

Modify `crates/fusion-sdk/src/lib.rs` to include:

```rust
pub mod answer_sheet;
```

- [ ] **Step 3: Run SDK tests**

Run:

```bash
cargo test -p fusion-sdk
```

Expected: SDK request builder test passes.

- [ ] **Step 4: Commit**

```bash
git add crates/fusion-sdk/src/lib.rs crates/fusion-sdk/src/answer_sheet.rs
git commit -m "feat: add answer sheet recognition SDK builder"
```

### Task 13: OCR boundary documentation through franken_ocr

**Files:**
- Create: `docs/20-modules/exam-runtime/ocr-boundary.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Write OCR boundary doc**

Create `docs/20-modules/exam-runtime/ocr-boundary.md`:

```markdown
# OCR Boundary for EduFusion Runtime

EduFusion Phase 1 answer-sheet recognition does not implement OCR in the OMR path. Fixed-layout answer bubbles are recognized by the OMR pipeline documented in `../../30-phases/phase1-answer-sheet-recognition/design.md` and implemented through `omr-engine`.

Future OCR features should enter EduFusion through a narrow adapter boundary:

```text
exam-runtime
  -> OcrRuntimePort
      -> franken_ocr adapter
          -> concrete OCR model backend
```

Rules:

1. EduFusion should call OCR through an adapter interface instead of embedding model-specific logic into answer-sheet recognition.
2. If more OCR models are needed, the preferred contribution path is to extend the open-source `franken_ocr` ecosystem and consume it from EduFusion.
3. OCR output should be treated as evidence for upper-layer applications, not as a school-specific business workflow.
4. OCR must remain optional for Phase 1 OMR. Marker alignment, ROI sampling, and threshold classification must work without OCR.

Initial future OCR use cases:

- student name region extraction
- admission number fallback when digit bubbles are unavailable
- subjective-answer crop transcription
- scanned exam document parsing
```

- [ ] **Step 2: Link from docs README**

Add under module docs or current core docs in `docs/README.md`:

```markdown
- OCR runtime boundary: `20-modules/exam-runtime/ocr-boundary.md`
```

- [ ] **Step 3: Commit**

```bash
git add docs/README.md docs/20-modules/exam-runtime/ocr-boundary.md
git commit -m "docs: define OCR boundary through franken_ocr"
```

### Task 14: End-to-end verification and acceptance report

**Files:**
- Create: `docs/30-phases/phase1-answer-sheet-recognition/acceptance.md`

- [ ] **Step 1: Run full verification**

Run:

```bash
cargo fmt --check
cargo test --workspace
cargo metadata --no-deps
```

Expected:

```text
cargo fmt --check exits 0
cargo test --workspace exits 0
cargo metadata --no-deps exits 0
```

- [ ] **Step 2: Verify docs links**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path('docs')
missing = []
for path in root.rglob('*.md'):
    text = path.read_text()
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#'):
            continue
        target_path = (path.parent / target.split('#')[0]).resolve()
        if target.split('#')[0] and not target_path.exists():
            missing.append((str(path), target))
if missing:
    for item in missing:
        print(f'missing link: {item[0]} -> {item[1]}')
    raise SystemExit(1)
print('markdown_links=ok')
PY
```

Expected:

```text
markdown_links=ok
```

- [ ] **Step 3: Write acceptance report**

Create `docs/30-phases/phase1-answer-sheet-recognition/acceptance.md`:

```markdown
# Phase 1 Answer Sheet Recognition Acceptance Report

## Scope verified

- Template field range expansion supports OMRChecker-style labels such as `q1..50`.
- Template field blocks expand into per-bubble ROI specs.
- OMR recognition samples rectangular ROI mean-gray values.
- Global threshold uses sorted values and largest jump, with page fallback.
- Local threshold uses per-field largest jump or global fallback.
- Bubble classification uses `mean_gray < threshold`.
- Runtime returns structured field answers, evidence, status, and warnings.
- API and SDK expose foundational answer-sheet recognition contracts.
- OCR remains outside Phase 1 OMR and is documented as a future `franken_ocr` adapter boundary.

## Explicit non-goals verified

- No scoring implementation.
- No teacher review UI.
- No school/class/student business database model.
- No CSV append workflow.
- No directory recursion batch mode.
- No file moving side effects.
- No OCR model implementation inside EduFusion.

## Verification commands

```bash
cargo fmt --check
cargo test --workspace
cargo metadata --no-deps
```

## Documentation link check

```text
markdown_links=ok
```
```

- [ ] **Step 4: Commit**

```bash
git add docs/30-phases/phase1-answer-sheet-recognition/acceptance.md
git commit -m "docs: add phase 1 acceptance report"
```

---

## 5. Acceptance Criteria

Phase 1 implementation is accepted only when all of the following are true:

1. `cargo fmt --check` passes.
2. `cargo test --workspace` passes.
3. `cargo metadata --no-deps` passes.
4. Template expansion supports OMRChecker-style `q1..50` ranges.
5. Bubble ROI expansion rejects out-of-bounds template regions.
6. Synthetic grayscale image tests prove ROI sampling and threshold classification work.
7. Global threshold and local threshold unit tests match the OMRChecker analysis behavior.
8. Runtime can recognize a synthetic normalized answer sheet and return selected answers.
9. API DTOs serialize without introducing scoring or school-specific fields.
10. SDK exposes only foundational recognition request construction.
11. OCR is documented as a future `franken_ocr` adapter boundary.
12. No Phase 1 code implements scoring, teacher UI, CSV batch output, or database workflows.

## 6. Review Checklist Before Implementation Starts

Before executing this plan, confirm these design choices are still approved:

1. The first working algorithm path is pre-normalized image plus ROI sampling and thresholding.
2. Four-corner marker matching is the primary normalization strategy, but the first code iteration can keep the marker aligner as an interface while synthetic normalized tests validate the core OMR logic.
3. OpenCV or another native CV backend can be added behind a feature after the pure Rust service contracts are stable.
4. EduFusion remains a foundational API service and does not absorb exam business-layer workflow in Phase 1.
5. OCR remains outside the OMR path and future model expansion happens through `franken_ocr`.

## 7. Plan Self-Review

### 7.1 Spec coverage

- Phase 1 scope maps to Tasks 1 through 14.
- OMRChecker template expansion maps to Tasks 3 and 4.
- OMRChecker ROI mean-gray sampling maps to Task 5.
- OMRChecker global/local thresholding maps to Task 6.
- OMRChecker marked decision maps to Task 7.
- Service-style pipeline maps to Tasks 8, 9, and 10.
- Foundational API and SDK maps to Tasks 11 and 12.
- OCR through `franken_ocr` maps to Task 13.
- Verification and acceptance maps to Task 14.

### 7.2 Placeholder scan

This plan intentionally does not contain unresolved implementation placeholders. Where functionality is deferred, the plan states an explicit non-goal or a later interface boundary.

### 7.3 Business-layer exclusion check

No task implements scoring, answer-key management, grade calculation, teacher review UI, school roster management, question-bank mapping, database persistence, CSV batch workflow, or file-moving side effects.

### 7.4 Known implementation caution

Task 8's compatibility `BubbleSpec` is intentionally used to avoid a circular crate dependency. If the implementation later introduces a shared low-level bubble spec in `fusion-core`, update both `answer-sheet-engine` and `omr-engine` in one focused refactor and rerun the full workspace tests.
