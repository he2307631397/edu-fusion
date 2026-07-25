# Phase 1.6 Real Answer-Sheet Adaptation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a feature-gated Rust PDF rendering path so development can verify real answer-sheet PDFs through the existing template-coordinate OMR runtime.

**Architecture:** Keep the production image path unchanged. Add `omr-engine::pdf_render` behind a `pdf` feature, compose it in `exam-runtime` behind its own `pdf` feature, then expose a small example binary for one template, one PDF, and one page. Tests use TDD and keep default workspace tests independent from PDF support.

**Tech Stack:** Rust workspace, `image`, `pdfium-bundled`/`pdfium-render` behind optional features, existing `FusionResult`/`FusionError`, existing answer-sheet template and OMR runtime crates.

---

## File Structure

Create:

- `crates/omr-engine/src/pdf_render.rs`  
  Feature-gated PDF page rendering API. Owns PDF render options, metadata, result struct, and PDFium binding/rendering code.

- `crates/exam-runtime/examples/recognize_answer_sheet_pdf.rs`  
  Development example binary for `template.json + pdf + page + dpi -> recognition JSON`.

- `docs/30-phases/phase1-6-real-answer-sheet-adaptation/demo.md`  
  Phase demo documentation and scope notes.

Modify:

- `Cargo.toml`  
  Add optional workspace dependency on `pdfium-bundled` if the dependency spike confirms it compiles.

- `crates/omr-engine/Cargo.toml`  
  Add `pdf` feature and optional PDF dependency.

- `crates/omr-engine/src/lib.rs`  
  Export `pdf_render` behind `#[cfg(feature = "pdf")]`.

- `crates/exam-runtime/Cargo.toml`  
  Add `pdf` feature that enables `omr-engine/pdf`.

- `crates/exam-runtime/src/answer_sheet.rs`  
  Add `RecognizeAnswerSheetPdfRequest`, PDF render diagnostics types, and `recognize_answer_sheet_pdf` behind `#[cfg(feature = "pdf")]`.

- `docs/README.md`  
  Link the Phase 1.6 demo doc after it exists.

Do not modify or commit `docs/answersheet/` unless a later task explicitly decides which sample assets belong in git.

---

### Task 1: Dependency Spike and Feature Gates

**Files:**
- Modify: `Cargo.toml`
- Modify: `crates/omr-engine/Cargo.toml`
- Modify: `crates/omr-engine/src/lib.rs`
- Modify: `crates/exam-runtime/Cargo.toml`

- [ ] **Step 1: Add optional workspace dependency**

Edit root `Cargo.toml` `[workspace.dependencies]` to add:

```toml
pdfium-bundled = { version = "0.1.1+pdfium-7881", default-features = false }
```

Keep the existing lines unchanged:

```toml
serde = { version = "1", features = ["derive"] }
serde_json = "1"
image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }
thiserror = "1"
```

- [ ] **Step 2: Add `omr-engine` PDF feature**

Edit `crates/omr-engine/Cargo.toml` to this structure:

```toml
[package]
name = "omr-engine"
version = "0.1.0"
edition.workspace = true
license.workspace = true
repository.workspace = true

[features]
default = []
pdf = ["dep:pdfium-bundled"]

[dependencies]
fusion-core = { path = "../fusion-core" }
image = { workspace = true }
pdfium-bundled = { workspace = true, optional = true }
serde = { workspace = true }

[lints]
workspace = true
```

- [ ] **Step 3: Export the future PDF module behind the feature**

Edit `crates/omr-engine/src/lib.rs` near the module exports:

```rust
pub mod classify;
pub mod config;
pub mod image_buffer;
pub mod image_io;
pub mod normalize;
#[cfg(feature = "pdf")]
pub mod pdf_render;
pub mod sampling;
pub mod threshold;
```

- [ ] **Step 4: Add `exam-runtime` PDF feature**

Edit `crates/exam-runtime/Cargo.toml` to add feature declarations and enable the engine feature:

```toml
[package]
name = "exam-runtime"
version = "0.1.0"
edition.workspace = true
license.workspace = true
repository.workspace = true

[features]
default = []
pdf = ["omr-engine/pdf"]

[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine" }
fusion-core = { path = "../fusion-core" }
omr-engine = { path = "../omr-engine" }
serde = { workspace = true }
serde_json = { workspace = true }

[dev-dependencies]
image = { workspace = true }

[lints]
workspace = true
```

- [ ] **Step 5: Run default and feature metadata checks**

Run:

```bash
rtk cargo metadata --no-deps >/dev/null
rtk cargo metadata -p omr-engine --features pdf --no-deps >/dev/null
rtk cargo metadata -p exam-runtime --features pdf --no-deps >/dev/null
```

Expected: all commands exit 0. `Cargo.lock` may update with the new optional dependency.

- [ ] **Step 6: Run default tests to prove the normal path is unchanged**

Run:

```bash
rtk cargo test --workspace
```

Expected: existing 44 tests pass.

- [ ] **Step 7: Commit**

Run:

```bash
git add Cargo.toml Cargo.lock crates/omr-engine/Cargo.toml crates/omr-engine/src/lib.rs crates/exam-runtime/Cargo.toml
git commit -m "feat: gate PDF rendering dependencies"
```

---

### Task 2: OMR PDF Render API Errors and Options

**Files:**
- Create: `crates/omr-engine/src/pdf_render.rs`
- Test: `crates/omr-engine/src/pdf_render.rs`

- [ ] **Step 1: Write the failing API and validation tests**

Create `crates/omr-engine/src/pdf_render.rs` with the tests first and minimal type skeletons. Use this exact starting file:

```rust
use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, ImageSize};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfRenderOptions {
    pub page_number: u16,
    pub dpi: u16,
}

impl Default for PdfRenderOptions {
    fn default() -> Self {
        Self {
            page_number: 1,
            dpi: 200,
        }
    }
}

impl PdfRenderOptions {
    pub fn validate(self) -> FusionResult<Self> {
        if self.page_number == 0 {
            return Err(FusionError::invalid_input(
                "PDF page_number must be 1-based and greater than zero",
            ));
        }
        if self.dpi == 0 {
            return Err(FusionError::invalid_input("PDF render dpi must be greater than zero"));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfRenderMetadata {
    pub page_number: u16,
    pub page_count: u16,
    pub dpi: u16,
    pub rendered_size: ImageSize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfRenderedPage {
    pub image: GrayImageBuffer,
    pub metadata: PdfRenderMetadata,
}

pub fn render_pdf_page_file(
    _path: impl AsRef<Path>,
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    options.validate()?;
    Err(FusionError::unsupported(
        "PDF rendering is not implemented yet",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fusion_core::FusionErrorKind;

    #[test]
    fn render_options_reject_zero_page_number() {
        let error = PdfRenderOptions {
            page_number: 0,
            dpi: 200,
        }
        .validate()
        .expect_err("zero page is invalid");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error.message().contains("page_number"));
    }

    #[test]
    fn render_options_reject_zero_dpi() {
        let error = PdfRenderOptions {
            page_number: 1,
            dpi: 0,
        }
        .validate()
        .expect_err("zero dpi is invalid");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error.message().contains("dpi"));
    }

    #[test]
    fn render_pdf_page_file_reports_unreadable_file() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-missing-pdf-{}-{}.pdf",
            std::process::id(),
            "phase16"
        ));

        let error = render_pdf_page_file(&path, PdfRenderOptions::default())
            .expect_err("missing PDF must fail");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error.message().contains("could not be read"));
    }
}
```

- [ ] **Step 2: Run the focused test to verify it fails**

Run:

```bash
rtk cargo test -p omr-engine --features pdf pdf_render::tests::render_pdf_page_file_reports_unreadable_file
```

Expected: FAIL because `render_pdf_page_file` currently returns `Unsupported` instead of an unreadable-file `InvalidInput`.

- [ ] **Step 3: Implement file read validation**

Replace the `render_pdf_page_file` function with:

```rust
pub fn render_pdf_page_file(
    path: impl AsRef<Path>,
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    let options = options.validate()?;
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "PDF file {} could not be read: {error}",
            path.display()
        ))
    })?;

    render_pdf_page_bytes(&bytes, options)
}

pub fn render_pdf_page_bytes(
    _bytes: &[u8],
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    options.validate()?;
    Err(FusionError::unsupported(
        "PDF rendering is not implemented yet",
    ))
}
```

- [ ] **Step 4: Run the focused tests**

Run:

```bash
rtk cargo test -p omr-engine --features pdf pdf_render::tests
```

Expected: all three `pdf_render::tests` pass.

- [ ] **Step 5: Commit**

Run:

```bash
git add crates/omr-engine/src/pdf_render.rs
git commit -m "feat: add PDF render request validation"
```

---

### Task 3: PDFium Rendering Implementation

**Files:**
- Modify: `crates/omr-engine/src/pdf_render.rs`
- Test: `crates/omr-engine/src/pdf_render.rs`

- [ ] **Step 1: Add failing byte-render test for invalid PDF bytes**

Append this test inside the existing `#[cfg(test)] mod tests` in `crates/omr-engine/src/pdf_render.rs`:

```rust
#[test]
fn render_pdf_page_bytes_rejects_invalid_pdf_bytes() {
    let error = render_pdf_page_bytes(b"not a pdf", PdfRenderOptions::default())
        .expect_err("invalid PDF bytes must fail");

    assert_eq!(error.kind(), &FusionErrorKind::ImageDecode);
    assert!(error.message().contains("PDF bytes could not be loaded"));
}
```

- [ ] **Step 2: Run the focused test to verify it fails**

Run:

```bash
rtk cargo test -p omr-engine --features pdf render_pdf_page_bytes_rejects_invalid_pdf_bytes
```

Expected: FAIL because the stub returns `Unsupported`.

- [ ] **Step 3: Implement PDFium byte rendering**

Update the top imports in `crates/omr-engine/src/pdf_render.rs`:

```rust
use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, ImageSize};
use pdfium_bundled::pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
```

Replace `render_pdf_page_bytes` with:

```rust
pub fn render_pdf_page_bytes(
    bytes: &[u8],
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    let options = options.validate()?;
    let pdfium = pdfium_bundled::bind_pdfium_silent().map_err(|error| {
        FusionError::unsupported(format!("PDFium backend could not be initialized: {error}"))
    })?;

    let document = pdfium.load_pdf_from_byte_slice(bytes, None).map_err(|error| {
        FusionError::image_decode(format!("PDF bytes could not be loaded: {error}"))
    })?;
    let page_count = document.pages().len();
    let page_index = options.page_number - 1;
    if page_index >= page_count {
        return Err(FusionError::invalid_input(format!(
            "PDF page_number {} is out of range for document with {} pages",
            options.page_number, page_count
        )));
    }

    let page = document.pages().get(page_index).map_err(|error| {
        FusionError::image_decode(format!(
            "PDF page {} could not be loaded: {error}",
            options.page_number
        ))
    })?;
    let target_width = points_to_pixels(page.width().value, options.dpi)?;
    let target_height = points_to_pixels(page.height().value, options.dpi)?;
    let render_config = PdfRenderConfig::new()
        .set_target_width(target_width)
        .set_target_height(target_height);
    let dynamic = page
        .render_with_config(&render_config)
        .map_err(|error| {
            FusionError::image_decode(format!(
                "PDF page {} could not be rendered: {error}",
                options.page_number
            ))
        })?
        .as_image()
        .map_err(|error| {
            FusionError::image_decode(format!(
                "PDF page {} bitmap could not be converted to image: {error}",
                options.page_number
            ))
        })?;
    let gray = dynamic.to_luma8();
    let size = ImageSize::new(gray.width(), gray.height())?;
    let image = GrayImageBuffer::new(size, gray.into_raw())?;

    Ok(PdfRenderedPage {
        image,
        metadata: PdfRenderMetadata {
            page_number: options.page_number,
            page_count,
            dpi: options.dpi,
            rendered_size: size,
        },
    })
}

fn points_to_pixels(points: f32, dpi: u16) -> FusionResult<i32> {
    if !points.is_finite() || points <= 0.0 {
        return Err(FusionError::image_decode(
            "PDF page dimensions must be finite and greater than zero",
        ));
    }
    let pixels = (points * dpi as f32 / 72.0).round();
    if pixels < 1.0 || pixels > i32::MAX as f32 {
        return Err(FusionError::image_decode(
            "PDF page dimensions produced an invalid pixel size",
        ));
    }
    Ok(pixels as i32)
}
```

- [ ] **Step 4: Add pure conversion tests**

Append these tests inside `mod tests`:

```rust
#[test]
fn points_to_pixels_converts_pdf_points_to_dpi_pixels() {
    assert_eq!(points_to_pixels(72.0, 200).expect("pixels"), 200);
    assert_eq!(points_to_pixels(36.0, 200).expect("pixels"), 100);
}

#[test]
fn points_to_pixels_rejects_non_positive_dimensions() {
    let error = points_to_pixels(0.0, 200).expect_err("zero points invalid");

    assert_eq!(error.kind(), &FusionErrorKind::ImageDecode);
    assert!(error.message().contains("dimensions"));
}
```

- [ ] **Step 5: Run PDF feature tests**

Run:

```bash
rtk cargo test -p omr-engine --features pdf pdf_render::tests
```

Expected: all `pdf_render` tests pass. If the first run downloads PDFium, allow it to complete. If the backend cannot initialize, capture the exact error and update the dependency strategy before proceeding.

- [ ] **Step 6: Run default workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: default tests still pass without enabling `pdf`.

- [ ] **Step 7: Commit**

Run:

```bash
git add crates/omr-engine/src/pdf_render.rs Cargo.lock
git commit -m "feat: render PDF pages to grayscale images"
```

---

### Task 4: Runtime PDF Request Composition

**Files:**
- Modify: `crates/exam-runtime/src/answer_sheet.rs`
- Test: `crates/exam-runtime/src/answer_sheet.rs`

- [ ] **Step 1: Add the PDF request and diagnostics types**

Add these imports near the existing imports in `crates/exam-runtime/src/answer_sheet.rs`:

```rust
#[cfg(feature = "pdf")]
use omr_engine::pdf_render::{render_pdf_page_file, PdfRenderMetadata, PdfRenderOptions};
```

Add these types after `RecognizeAnswerSheetFilesRequest`:

```rust
#[cfg(feature = "pdf")]
#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetPdfRequest {
    pub template_path: PathBuf,
    pub pdf_path: PathBuf,
    pub page_number: u16,
    pub dpi: u16,
    pub options: OmrOptions,
}

#[cfg(feature = "pdf")]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetPdfRecognitionResult {
    pub recognition: AnswerSheetRecognitionResult,
    pub render: PdfRenderMetadata,
    pub diagnostics: AnswerSheetPdfDiagnostics,
}

#[cfg(feature = "pdf")]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnswerSheetPdfDiagnostics {
    pub rendered_size: fusion_core::ImageSize,
    pub template_size: fusion_core::ImageSize,
    pub scale_x: f32,
    pub scale_y: f32,
    pub warnings: Vec<String>,
}
```

- [ ] **Step 2: Add failing validation test for zero PDF page number**

Append this test inside `#[cfg(test)] mod tests` in `crates/exam-runtime/src/answer_sheet.rs`:

```rust
#[cfg(feature = "pdf")]
#[test]
fn recognize_answer_sheet_pdf_rejects_zero_page_number() {
    let error = recognize_answer_sheet_pdf(RecognizeAnswerSheetPdfRequest {
        template_path: PathBuf::from("missing-template.json"),
        pdf_path: PathBuf::from("missing.pdf"),
        page_number: 0,
        dpi: 200,
        options: OmrOptions::default(),
    })
    .expect_err("zero page number is invalid");

    assert_eq!(error.kind(), &fusion_core::FusionErrorKind::InvalidInput);
    assert!(error.message().contains("page_number"));
}
```

- [ ] **Step 3: Run the focused test to verify it fails to compile**

Run:

```bash
rtk cargo test -p exam-runtime --features pdf recognize_answer_sheet_pdf_rejects_zero_page_number
```

Expected: FAIL because `recognize_answer_sheet_pdf` does not exist yet.

- [ ] **Step 4: Implement runtime PDF composition**

Add this function before `recognize_answer_sheet`:

```rust
#[cfg(feature = "pdf")]
pub fn recognize_answer_sheet_pdf(
    request: RecognizeAnswerSheetPdfRequest,
) -> FusionResult<AnswerSheetPdfRecognitionResult> {
    let render_options = PdfRenderOptions {
        page_number: request.page_number,
        dpi: request.dpi,
    }
    .validate()?;

    let template = load_template_json_file(&request.template_path)?;
    let template_size = template.page;
    let rendered = render_pdf_page_file(&request.pdf_path, render_options)?;
    let rendered_size = rendered.image.size();
    let normalized_image = resize_nearest_gray(&rendered.image, template_size)?;
    let mut diagnostics = AnswerSheetPdfDiagnostics {
        rendered_size,
        template_size,
        scale_x: template_size.width as f32 / rendered_size.width as f32,
        scale_y: template_size.height as f32 / rendered_size.height as f32,
        warnings: Vec::new(),
    };
    if rendered_size != template_size {
        diagnostics.warnings.push(format!(
            "rendered PDF page {}x{} was normalized to template page {}x{}",
            rendered_size.width, rendered_size.height, template_size.width, template_size.height
        ));
    }

    let recognition = recognize_answer_sheet(RecognizeAnswerSheetRequest {
        template,
        normalized_image,
        source_image: Some(ImageArtifact {
            artifact_ref: format!(
                "{}#page={}&dpi={}",
                request.pdf_path.display(),
                request.page_number,
                request.dpi
            ),
            artifact_type: fusion_core::ImageArtifactType::Source,
        }),
        options: request.options,
    })?;

    Ok(AnswerSheetPdfRecognitionResult {
        recognition,
        render: rendered.metadata,
        diagnostics,
    })
}
```

- [ ] **Step 5: Run the focused runtime test**

Run:

```bash
rtk cargo test -p exam-runtime --features pdf recognize_answer_sheet_pdf_rejects_zero_page_number
```

Expected: PASS.

- [ ] **Step 6: Run runtime PDF feature tests**

Run:

```bash
rtk cargo test -p exam-runtime --features pdf
```

Expected: tests pass. If PDFium backend initialization is required only by tests that load real PDFs, this validation test should not initialize PDFium because it fails at request validation first.

- [ ] **Step 7: Commit**

Run:

```bash
git add crates/exam-runtime/src/answer_sheet.rs
git commit -m "feat: compose PDF answer sheet recognition"
```

---

### Task 5: PDF Example Binary

**Files:**
- Create: `crates/exam-runtime/examples/recognize_answer_sheet_pdf.rs`

- [ ] **Step 1: Add the example binary**

Create `crates/exam-runtime/examples/recognize_answer_sheet_pdf.rs`:

```rust
#![cfg(feature = "pdf")]

use exam_runtime::answer_sheet::{recognize_answer_sheet_pdf, RecognizeAnswerSheetPdfRequest};
use omr_engine::OmrOptions;
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    if let Err(error) = run() {
        eprintln!("recognize_answer_sheet_pdf failed: {}", error.message());
        process::exit(1);
    }
}

fn run() -> fusion_core::FusionResult<()> {
    let args = parse_args()?;
    let result = recognize_answer_sheet_pdf(RecognizeAnswerSheetPdfRequest {
        template_path: args.template_path,
        pdf_path: args.pdf_path,
        page_number: args.page_number,
        dpi: args.dpi,
        options: OmrOptions::default(),
    })?;
    let json = serde_json::to_string_pretty(&result).map_err(|error| {
        fusion_core::FusionError::recognition_failed(format!(
            "PDF recognition result could not be serialized: {error}"
        ))
    })?;
    println!("{json}");
    Ok(())
}

struct CliArgs {
    template_path: PathBuf,
    pdf_path: PathBuf,
    page_number: u16,
    dpi: u16,
}

fn parse_args() -> fusion_core::FusionResult<CliArgs> {
    let mut template_path = None;
    let mut pdf_path = None;
    let mut page_number = None;
    let mut dpi = Some(200);
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--template" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--template requires a path")
                })?;
                template_path = Some(PathBuf::from(value));
            }
            "--pdf" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--pdf requires a path")
                })?;
                pdf_path = Some(PathBuf::from(value));
            }
            "--page" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--page requires a 1-based page number")
                })?;
                let parsed = value.parse::<u16>().map_err(|error| {
                    fusion_core::FusionError::invalid_input(format!(
                        "--page must be a 1-based integer: {error}"
                    ))
                })?;
                page_number = Some(parsed);
            }
            "--dpi" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--dpi requires a positive integer")
                })?;
                let parsed = value.parse::<u16>().map_err(|error| {
                    fusion_core::FusionError::invalid_input(format!(
                        "--dpi must be a positive integer: {error}"
                    ))
                })?;
                dpi = Some(parsed);
            }
            "--help" | "-h" => {
                print_usage();
                process::exit(0);
            }
            other => {
                return Err(fusion_core::FusionError::invalid_input(format!(
                    "unknown argument: {other}"
                )));
            }
        }
    }

    Ok(CliArgs {
        template_path: template_path.ok_or_else(|| {
            fusion_core::FusionError::invalid_input("missing required --template TEMPLATE_JSON")
        })?,
        pdf_path: pdf_path.ok_or_else(|| {
            fusion_core::FusionError::invalid_input("missing required --pdf SHEET_PDF")
        })?,
        page_number: page_number.ok_or_else(|| {
            fusion_core::FusionError::invalid_input("missing required --page PAGE_NUMBER")
        })?,
        dpi: dpi.expect("default dpi is set"),
    })
}

fn print_usage() {
    eprintln!(
        "Usage: cargo run -p exam-runtime --features pdf --example recognize_answer_sheet_pdf -- --template TEMPLATE_JSON --pdf SHEET_PDF --page PAGE_NUMBER [--dpi DPI]"
    );
}
```

- [ ] **Step 2: Compile the example**

Run:

```bash
rtk cargo check -p exam-runtime --features pdf --example recognize_answer_sheet_pdf
```

Expected: PASS.

- [ ] **Step 3: Verify CLI validation without requiring a real PDF**

Run:

```bash
cargo run -p exam-runtime --features pdf --example recognize_answer_sheet_pdf -- --help
```

Expected: exits 0 and prints usage containing `--template TEMPLATE_JSON --pdf SHEET_PDF --page PAGE_NUMBER`.

- [ ] **Step 4: Commit**

Run:

```bash
git add crates/exam-runtime/examples/recognize_answer_sheet_pdf.rs
git commit -m "feat: add PDF answer sheet recognition example"
```

---

### Task 6: Real Sample Fixture Strategy and Documentation

**Files:**
- Create: `docs/30-phases/phase1-6-real-answer-sheet-adaptation/demo.md`
- Modify: `docs/README.md`
- Optional if generated and intentionally committed: `fixtures/answer-sheets/real-samples/rendered/*.png`
- Optional if authored and intentionally committed: `fixtures/answer-sheets/real-samples/templates/*.json`

- [ ] **Step 1: Create Phase 1.6 demo documentation**

Create `docs/30-phases/phase1-6-real-answer-sheet-adaptation/demo.md`:

````markdown
# Phase 1.6 Real Answer-Sheet Adaptation Demo

Phase 1.6 adds a feature-gated development path for real PDF answer-sheet samples:

```text
template.json + sheet.pdf + page + dpi -> rendered grayscale page -> normalized OMR -> recognition JSON + diagnostics
```

## Scope

This path is for development verification and fixture preparation. Normal business integration still provides application-owned template coordinates and page images. Phase 1.6 does not add scoring, answer keys, teacher review workflows, student/class/exam database models, CSV batch processing, directory recursion, file moving side effects, OCR, VLM, LLM, coordinate annotation UI, or a production PDF ingestion service.

## PDF feature command

From the repository root:

```bash
cargo run -p exam-runtime --features pdf --example recognize_answer_sheet_pdf -- \
  --template fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  --pdf docs/answersheet/答题答题卡1.pdf \
  --page 1 \
  --dpi 200
```

The command emits an `AnswerSheetPdfRecognitionResult` JSON object with:

- `recognition`: the existing answer-sheet recognition result
- `render`: source page number, page count, DPI, and rendered image size
- `diagnostics`: rendered size, template size, normalization scale, and warnings

## Fixture strategy

Stable default tests should use committed PNG/JPEG fixtures when possible. PDF rendering tests and demos run only with the `pdf` feature enabled because PDFium is a heavier development dependency.

Recommended real-sample fixture layout:

```text
fixtures/answer-sheets/real-samples/
  templates/real-answer-sheet-template.json
  rendered/answer-sheet-1-page1-200dpi.png
  expected/answer-sheet-1-page1.expected.json
```

The source PDFs in `docs/answersheet/` are sample assets for development. The example uses `答题答题卡1.pdf` because it is one supplied filled sample. Do not add batch import behavior or file-moving side effects around them.

## Verification

Default gate:

```bash
cargo fmt --check
cargo test --workspace
cargo metadata --no-deps
```

PDF gate:

```bash
cargo test -p omr-engine --features pdf
cargo test -p exam-runtime --features pdf
cargo check -p exam-runtime --features pdf --example recognize_answer_sheet_pdf
```
````

- [ ] **Step 2: Link the demo doc from `docs/README.md`**

Add this line under the current Phase 1.6 design link in `docs/README.md`:

```text
- Phase 1.6 Real Answer-Sheet Adaptation Demo -> 30-phases/phase1-6-real-answer-sheet-adaptation/demo.md
```

- [ ] **Step 3: Run markdown link check**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re, sys
errors=[]
for md in Path('docs').rglob('*.md'):
    text=md.read_text(encoding='utf-8')
    for m in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target=m.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path=target.split('#',1)[0]
        if not path:
            continue
        if path.startswith('<') or ' ' in path:
            continue
        if not (md.parent / path).resolve().exists():
            errors.append(f'{md}:{m.start()}: missing {target}')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 4: Commit**

Run:

```bash
git add docs/README.md docs/30-phases/phase1-6-real-answer-sheet-adaptation/demo.md
git commit -m "docs: document PDF answer sheet demo"
```

---

### Task 7: Final Verification and Review

**Files:**
- Review all files changed by Tasks 1-6.

- [ ] **Step 1: Run formatting**

Run:

```bash
rtk cargo fmt --check
```

Expected: PASS.

- [ ] **Step 2: Run default workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: all existing and new default tests pass without requiring PDF feature support.

- [ ] **Step 3: Run PDF feature tests**

Run:

```bash
rtk cargo test -p omr-engine --features pdf
rtk cargo test -p exam-runtime --features pdf
```

Expected: PASS. If the environment cannot initialize or download PDFium, record the backend error and either configure `PDFIUM_LIB_PATH`/cache or revise the implementation to produce a clear backend initialization error while keeping tests deterministic.

- [ ] **Step 4: Run metadata checks**

Run:

```bash
rtk cargo metadata --no-deps >/dev/null
rtk cargo metadata -p omr-engine --features pdf --no-deps >/dev/null
rtk cargo metadata -p exam-runtime --features pdf --no-deps >/dev/null
```

Expected: all commands exit 0.

- [ ] **Step 5: Run example compile check**

Run:

```bash
rtk cargo check -p exam-runtime --features pdf --example recognize_answer_sheet_pdf
```

Expected: PASS.

- [ ] **Step 6: Run markdown link check**

Run the same Python markdown link checker from Task 6 Step 3.

Expected: `markdown_links=ok`.

- [ ] **Step 7: Inspect git status**

Run:

```bash
rtk git status --short
```

Expected: only intentionally untracked sample PDFs under `docs/answersheet/` remain, unless a later task intentionally commits selected sample assets.

- [ ] **Step 8: Request code review**

Use `superpowers:requesting-code-review` or spawn a review agent. Ask the reviewer to check:

- default workspace tests do not require PDF support
- PDF dependency is feature-gated
- `template.json + png/jpeg` behavior is unchanged
- PDF example has no batch traversal or file-moving side effects
- errors are structured and user-readable

- [ ] **Step 9: Commit any review fixes**

If review finds issues, fix them with TDD and commit:

```bash
git add Cargo.toml Cargo.lock crates/omr-engine crates/exam-runtime docs
git commit -m "fix: address PDF recognition review feedback"
```

If no issues are found, do not create an empty commit.

---

## Success Criteria

Phase 1.6 implementation is complete when:

1. `omr-engine/pdf` can render a single PDF page into `GrayImageBuffer` with metadata.
2. `exam-runtime/pdf` can compose template loading, PDF rendering, normalization, and recognition.
3. The existing image-file recognition path remains unchanged and covered by tests.
4. The PDF example compiles and exposes `--template`, `--pdf`, `--page`, and `--dpi`.
5. Docs explain that PDF support is a development verification path, not a production PDF ingestion service.
6. Default and PDF-feature verification commands pass or PDF backend setup is documented with clear failure behavior.
7. No business workflow, OCR, coordinate annotation UI, directory recursion, batch processing, or file-moving side effects are introduced.
