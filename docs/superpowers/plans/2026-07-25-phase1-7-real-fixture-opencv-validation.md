# Phase 1.7 Real Fixture OpenCV Validation Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a committed real answer-sheet fixture baseline with optional OpenCV-assisted coordinate extraction, while keeping the default production OMR path as `template coordinates + PNG/JPEG -> recognition JSON`.

**Architecture:** Keep committed source PDFs in `docs/answersheet/` and deterministic derived fixtures in `fixtures/answer-sheets/real-samples/`. Add small development examples to render PDFs to PNG, detect candidate template bubbles behind an `opencv` feature, and run baseline generation. Default tests assert committed PNG/template/expected JSON through `exam-runtime::recognize_answer_sheet_files()` without PDFium or OpenCV.

**Tech Stack:** Rust workspace, existing `image` crate, existing optional `pdfium-bundled` feature, optional `opencv` crate feature for development-only tooling, `serde`/`serde_json`, existing `FusionResult`/`FusionError`, existing `answer-sheet-engine` template schema and `exam-runtime` runtime API.

---

## Scope Rules

- Commit the three user-supplied PDFs under `docs/answersheet/` exactly as source sample assets.
- Do not add production PDF ingestion, service endpoints, database models, annotation UI, OCR, scoring, answer keys, CSV import/export, directory traversal, or file-moving side effects.
- OpenCV code is optional, feature-gated, and development-only. It prepares auditable draft templates and overlays. It is not a production recognition path.
- Default workspace tests must pass without PDFium and without OpenCV installed.
- Generated fixture file names must be ASCII outside the original PDFs.

## File Structure

Create:

- `docs/answersheet/README.md`  
  Declares the three PDFs as public sample source assets and explains that derived artifacts live under `fixtures/answer-sheets/real-samples/`.

- `fixtures/answer-sheets/real-samples/source/README.md`  
  Maps ASCII fixture names to original PDF source files and records render settings.

- `fixtures/answer-sheets/real-samples/rendered/*.png`  
  Deterministic grayscale PNGs rendered at 200 DPI from each PDF page 1.

- `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json`  
  Machine-generated draft from OpenCV detection.

- `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json`  
  Human-confirmed full template consumed by default tests.

- `fixtures/answer-sheets/real-samples/overlays/*.png`  
  Debug overlays for detection, confirmed template, and recognition review.

- `fixtures/answer-sheets/real-samples/expected/*.expected.json`  
  Stable recognition JSON baselines for at least one filled sheet, preferably both filled sheets.

- `fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json`  
  Explicit search regions, expected counts, label ranges, bubble values, and geometry tolerances used by the OpenCV tool.

- `crates/omr-engine/src/template_detect.rs`  
  Feature-gated OpenCV helper API. Owns hint structs, candidate contour structs, count validation, draft template construction, and overlay writing.

- `crates/omr-engine/examples/detect_answer_sheet_template.rs`  
  Development CLI for `rendered PNG + hints JSON -> draft template JSON + overlay PNG`.

- `crates/omr-engine/examples/render_pdf_page.rs`  
  Development CLI for `PDF + page + dpi -> grayscale PNG`. It is behind the existing `pdf` feature.

- `crates/exam-runtime/tests/real_answer_sheet_fixture.rs`  
  Default regression test for committed PNG/template/expected JSON.

- `crates/exam-runtime/examples/write_answer_sheet_expected.rs`  
  Development CLI for producing normalized expected JSON from committed image/template inputs.

- `docs/30-phases/phase1-7-real-fixture-opencv-validation/demo.md`  
  Documents fixture regeneration commands, optional OpenCV gate, default gate, and scope boundaries.

Modify:

- `Cargo.toml`  
  Add optional workspace dependency metadata for `opencv` only if the selected crate compiles locally.

- `crates/omr-engine/Cargo.toml`  
  Add `opencv = ["dep:opencv"]`, example metadata, and keep default features empty.

- `crates/omr-engine/src/lib.rs`  
  Export `template_detect` behind `#[cfg(feature = "opencv")]`.

- `crates/omr-engine/src/image_io.rs`  
  Add `encode_gray_png_file()` for deterministic PNG fixture writing.

- `crates/exam-runtime/Cargo.toml`  
  Add example metadata for `write_answer_sheet_expected`.

- `docs/README.md`  
  Link Phase 1.7 demo and source sample docs.

---
### Task 1: Commit Source Asset Documentation

**Files:**
- Create: `docs/answersheet/README.md`
- Create: `fixtures/answer-sheets/real-samples/source/README.md`
- Add: `docs/answersheet/答题卡模版.pdf`
- Add: `docs/answersheet/答题答题卡1.pdf`
- Add: `docs/answersheet/答题答题卡2.pdf`

- [ ] **Step 1: Write source asset README**

Create `docs/answersheet/README.md`:

```markdown
# Answer Sheet PDF Samples

This directory contains public sample answer-sheet PDF assets used for EduFusion development verification.

Files:

- `答题卡模版.pdf`: blank answer-sheet template source PDF.
- `答题答题卡1.pdf`: filled answer-sheet sample 1 source PDF.
- `答题答题卡2.pdf`: filled answer-sheet sample 2 source PDF.

These PDFs are source assets only. The production OMR path remains application-owned template coordinates plus PNG/JPEG image input. Derived deterministic fixtures live under `../../fixtures/answer-sheets/real-samples/`.
```

- [ ] **Step 2: Write real-sample source README**

Create `fixtures/answer-sheets/real-samples/source/README.md`:

```markdown
# Real Answer-Sheet Source Mapping

The original source PDFs are committed under `../../../../docs/answersheet/` with their supplied file names.

Derived fixture mapping:

| Derived file | Source PDF | Page | DPI |
| --- | --- | --- | --- |
| `rendered/answer-sheet-template-page1-200dpi.png` | `docs/answersheet/答题卡模版.pdf` | 1 | 200 |
| `rendered/answer-sheet-filled-1-page1-200dpi.png` | `docs/answersheet/答题答题卡1.pdf` | 1 | 200 |
| `rendered/answer-sheet-filled-2-page1-200dpi.png` | `docs/answersheet/答题答题卡2.pdf` | 1 | 200 |

OpenCV-derived templates are draft artifacts. Only `templates/real-answer-sheet-template.json` is the human-confirmed baseline consumed by default tests.
```

- [ ] **Step 3: Verify source PDFs exist**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
files = [
    Path('docs/answersheet/答题卡模版.pdf'),
    Path('docs/answersheet/答题答题卡1.pdf'),
    Path('docs/answersheet/答题答题卡2.pdf'),
]
for path in files:
    assert path.exists(), f'missing {path}'
    assert path.stat().st_size > 0, f'empty {path}'
print('answer_sheet_pdf_assets=ok')
PY
```

Expected: `answer_sheet_pdf_assets=ok`.

- [ ] **Step 4: Commit**

Run:

```bash
git add docs/answersheet fixtures/answer-sheets/real-samples/source/README.md
git commit -m "test: add real answer sheet pdf fixtures"
```

Expected: commit succeeds and includes the three PDFs plus two README files.

---

### Task 2: Add Deterministic Gray PNG Writer

**Files:**
- Modify: `crates/omr-engine/src/image_io.rs`

- [ ] **Step 1: Write failing PNG writer test**

Append this test inside `crates/omr-engine/src/image_io.rs` `#[cfg(test)] mod tests`:

```rust
    #[test]
    fn encodes_gray_image_buffer_to_png_file() {
        let image = GrayImageBuffer::new(
            ImageSize { width: 2, height: 2 },
            vec![10, 20, 30, 40],
        )
        .expect("image");
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-gray-png-{}-{}.png",
            std::process::id(),
            "phase17"
        ));

        encode_gray_png_file(&image, &path).expect("write png");
        let decoded = decode_gray_image_file(&path).expect("decode written png");
        std::fs::remove_file(&path).expect("remove png");

        assert_eq!(decoded.size(), ImageSize { width: 2, height: 2 });
        assert_eq!(decoded.pixels(), &[10, 20, 30, 40]);
    }
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p omr-engine image_io::tests::encodes_gray_image_buffer_to_png_file
```

Expected: FAIL with an unresolved function error for `encode_gray_png_file`.

- [ ] **Step 3: Implement `encode_gray_png_file`**

Edit `crates/omr-engine/src/image_io.rs` imports and add the function after `decode_gray_image_file()`:

```rust
use image::{ImageBuffer, ImageFormat, ImageReader, Luma};
```

```rust
pub fn encode_gray_png_file(image: &GrayImageBuffer, path: impl AsRef<Path>) -> FusionResult<()> {
    let path = path.as_ref();
    let size = image.size();
    let buffer = ImageBuffer::<Luma<u8>, Vec<u8>>::from_raw(
        size.width,
        size.height,
        image.pixels().to_vec(),
    )
    .ok_or_else(|| FusionError::image_decode("gray image buffer dimensions did not match pixels"))?;
    buffer.save_with_format(path, ImageFormat::Png).map_err(|error| {
        FusionError::invalid_input(format!(
            "PNG file {} could not be written: {error}",
            path.display()
        ))
    })
}
```

- [ ] **Step 4: Run test to verify it passes**

Run:

```bash
rtk cargo test -p omr-engine image_io::tests::encodes_gray_image_buffer_to_png_file
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
git add crates/omr-engine/src/image_io.rs
git commit -m "feat: write grayscale png fixtures"
```

Expected: commit succeeds.

---

### Task 3: Add PDF Page Render Fixture Example

**Files:**
- Modify: `crates/omr-engine/Cargo.toml`
- Create: `crates/omr-engine/examples/render_pdf_page.rs`

- [ ] **Step 1: Add example metadata**

Edit `crates/omr-engine/Cargo.toml` to include:

```toml
[[example]]
name = "render_pdf_page"
required-features = ["pdf"]
```

Keep `[features] default = []` unchanged.

- [ ] **Step 2: Write render example**

Create `crates/omr-engine/examples/render_pdf_page.rs`:

```rust
use fusion_core::{FusionError, FusionResult};
use omr_engine::image_io::encode_gray_png_file;
use omr_engine::pdf_render::{render_pdf_page_file, PdfRenderOptions};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> FusionResult<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 || args[1] == "--help" || args[1] == "-h" {
        print_help(&args[0]);
        if args.len() == 2 {
            return Ok(());
        }
        return Err(FusionError::invalid_input("expected exactly 4 arguments"));
    }

    let pdf_path = PathBuf::from(&args[1]);
    let page_number = parse_u16("page_number", &args[2])?;
    let dpi = parse_u16("dpi", &args[3])?;
    let output_png = PathBuf::from(&args[4]);

    let rendered = render_pdf_page_file(&pdf_path, PdfRenderOptions { page_number, dpi })?;
    encode_gray_png_file(&rendered.image, &output_png)?;
    eprintln!(
        "rendered page {} of {} at {} dpi to {} ({}x{})",
        rendered.metadata.page_number,
        rendered.metadata.page_count,
        rendered.metadata.dpi,
        output_png.display(),
        rendered.metadata.rendered_size.width,
        rendered.metadata.rendered_size.height
    );
    Ok(())
}

fn parse_u16(name: &str, value: &str) -> FusionResult<u16> {
    value
        .parse::<u16>()
        .map_err(|error| FusionError::invalid_input(format!("{name} must be a u16: {error}")))
}

fn print_help(program: &str) {
    eprintln!("Usage: {program} <input.pdf> <page_number> <dpi> <output.png>");
    eprintln!("Example: {program} docs/answersheet/答题卡模版.pdf 1 200 fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png");
}
```

- [ ] **Step 3: Check example with PDF feature**

Run:

```bash
rtk cargo check -p omr-engine --features pdf --example render_pdf_page
```

Expected: PASS.

- [ ] **Step 4: Verify default suite still excludes PDF example**

Run:

```bash
rtk cargo test -p omr-engine
```

Expected: PASS without compiling `render_pdf_page`.

- [ ] **Step 5: Commit**

Run:

```bash
git add crates/omr-engine/Cargo.toml crates/omr-engine/examples/render_pdf_page.rs
git commit -m "feat: add pdf page render fixture example"
```

Expected: commit succeeds.

---
### Task 4: Generate Rendered PNG Fixtures

**Files:**
- Create: `fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png`
- Create: `fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png`
- Create: `fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png`

- [ ] **Step 1: Create rendered fixture directory**

Run:

```bash
mkdir -p fixtures/answer-sheets/real-samples/rendered
```

Expected: command exits successfully.

- [ ] **Step 2: Render template PDF**

Run:

```bash
rtk cargo run -p omr-engine --features pdf --example render_pdf_page -- \
  docs/answersheet/答题卡模版.pdf \
  1 \
  200 \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png
```

Expected: command exits successfully and prints rendered dimensions.

- [ ] **Step 3: Render filled sample 1 PDF**

Run:

```bash
rtk cargo run -p omr-engine --features pdf --example render_pdf_page -- \
  docs/answersheet/答题答题卡1.pdf \
  1 \
  200 \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png
```

Expected: command exits successfully and prints rendered dimensions.

- [ ] **Step 4: Render filled sample 2 PDF**

Run:

```bash
rtk cargo run -p omr-engine --features pdf --example render_pdf_page -- \
  docs/answersheet/答题答题卡2.pdf \
  1 \
  200 \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png
```

Expected: command exits successfully and prints rendered dimensions.

- [ ] **Step 5: Verify rendered fixtures decode**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
from PIL import Image
paths = [
    Path('fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png'),
    Path('fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png'),
    Path('fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png'),
]
sizes = []
for path in paths:
    image = Image.open(path)
    sizes.append(image.size)
    assert image.mode in {'L', 'RGB', 'RGBA'}, f'unexpected mode {path}: {image.mode}'
    assert image.size[0] > 1000 and image.size[1] > 1000, f'unexpected small image {path}: {image.size}'
assert len(set(sizes)) == 1, f'rendered sizes differ: {sizes}'
print('rendered_png_fixtures=ok', sizes[0])
PY
```

Expected: `rendered_png_fixtures=ok` with one shared size.

If Pillow is not installed, use this Rust-only fallback instead:

```bash
rtk cargo test -p omr-engine image_io::tests::decodes_png_bytes_to_gray_image_buffer
```

Then manually confirm the three rendered PNG files are non-empty with:

```bash
python3 - <<'PY'
from pathlib import Path
for path in Path('fixtures/answer-sheets/real-samples/rendered').glob('*.png'):
    assert path.stat().st_size > 0, path
print('rendered_png_files_nonempty=ok')
PY
```

- [ ] **Step 6: Commit**

Run:

```bash
git add fixtures/answer-sheets/real-samples/rendered
git commit -m "test: add rendered real answer sheet images"
```

Expected: commit succeeds.

---

### Task 5: Add Optional OpenCV Feature Boundary

**Files:**
- Modify: `Cargo.toml`
- Modify: `crates/omr-engine/Cargo.toml`
- Modify: `crates/omr-engine/src/lib.rs`
- Create: `crates/omr-engine/src/template_detect.rs`

- [ ] **Step 1: Add optional workspace dependency**

Edit root `Cargo.toml` `[workspace.dependencies]` to include:

```toml
opencv = { version = "0.92", default-features = false, features = ["imgcodecs", "imgproc"] }
```

Keep the existing `image`, `pdfium-bundled`, `serde`, and `serde_json` dependencies unchanged.

- [ ] **Step 2: Add `omr-engine` feature and dependency**

Edit `crates/omr-engine/Cargo.toml`:

```toml
[features]
default = []
pdf = ["dep:pdfium-bundled"]
opencv = ["dep:answer-sheet-engine", "dep:opencv", "dep:serde_json"]

[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine", optional = true }
fusion-core = { path = "../fusion-core" }
image = { workspace = true }
opencv = { workspace = true, optional = true }
pdfium-bundled = { workspace = true, optional = true }
serde = { workspace = true }
serde_json = { workspace = true, optional = true }
```

- [ ] **Step 3: Export feature-gated module**

Edit `crates/omr-engine/src/lib.rs` near module exports:

```rust
pub mod normalize;
#[cfg(feature = "pdf")]
pub mod pdf_render;
pub mod sampling;
#[cfg(feature = "opencv")]
pub mod template_detect;
pub mod threshold;
```

- [ ] **Step 4: Create compiling placeholder with real types**

Create `crates/omr-engine/src/template_detect.rs`:

```rust
use fusion_core::{FusionError, FusionResult, Region};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDetectionHints {
    pub template_id: String,
    pub version: String,
    pub page_width: u32,
    pub page_height: u32,
    pub groups: Vec<DetectionGroupHint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectionGroupHint {
    pub block_id: String,
    pub field_type: String,
    pub field_labels: Vec<String>,
    pub bubble_values: Vec<String>,
    pub search_region: Region,
    pub expected_rows: usize,
    pub expected_columns: usize,
    pub min_bubble_width: f32,
    pub max_bubble_width: f32,
    pub min_bubble_height: f32,
    pub max_bubble_height: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DetectedBubbleCandidate {
    pub region: Region,
    pub group_id: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TemplateDetectionReport {
    pub image_width: u32,
    pub image_height: u32,
    pub accepted_count: usize,
    pub rejected_count: usize,
    pub candidates: Vec<DetectedBubbleCandidate>,
}

pub fn load_detection_hints(path: impl AsRef<Path>) -> FusionResult<TemplateDetectionHints> {
    let path = path.as_ref();
    let json = std::fs::read_to_string(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "layout hints file {} could not be read: {error}",
            path.display()
        ))
    })?;
    let hints: TemplateDetectionHints = serde_json::from_str(&json).map_err(|error| {
        FusionError::template_invalid(format!("layout hints JSON could not be parsed: {error}"))
    })?;
    validate_detection_hints(hints)
}

pub fn validate_detection_hints(hints: TemplateDetectionHints) -> FusionResult<TemplateDetectionHints> {
    if hints.template_id.trim().is_empty() {
        return Err(FusionError::template_invalid("layout hints template_id must not be empty"));
    }
    if hints.version.trim().is_empty() {
        return Err(FusionError::template_invalid("layout hints version must not be empty"));
    }
    if hints.page_width == 0 || hints.page_height == 0 {
        return Err(FusionError::template_invalid("layout hints page dimensions must be greater than zero"));
    }
    if hints.groups.is_empty() {
        return Err(FusionError::template_invalid("layout hints must contain at least one group"));
    }
    for group in &hints.groups {
        if group.block_id.trim().is_empty() {
            return Err(FusionError::template_invalid("layout hint group block_id must not be empty"));
        }
        if group.field_labels.is_empty() || group.bubble_values.is_empty() {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} must define field labels and bubble values",
                group.block_id
            )));
        }
        if group.expected_rows == 0 || group.expected_columns == 0 {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} expected rows and columns must be greater than zero",
                group.block_id
            )));
        }
        let expected = group.expected_rows * group.expected_columns;
        let declared = group.field_labels.len() * group.bubble_values.len();
        if expected != declared {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} expected grid count {} does not match labels x values {}",
                group.block_id, expected, declared
            )));
        }
        if group.min_bubble_width <= 0.0
            || group.max_bubble_width < group.min_bubble_width
            || group.min_bubble_height <= 0.0
            || group.max_bubble_height < group.min_bubble_height
        {
            return Err(FusionError::template_invalid(format!(
                "layout hint group {} bubble size bounds are invalid",
                group.block_id
            )));
        }
    }
    Ok(hints)
}

pub fn detect_template_candidates(
    _image_path: impl AsRef<Path>,
    _hints: &TemplateDetectionHints,
) -> FusionResult<TemplateDetectionReport> {
    Err(FusionError::unsupported(
        "OpenCV candidate extraction is not implemented until Task 7",
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_hints() -> TemplateDetectionHints {
        TemplateDetectionHints {
            template_id: "real-answer-sheet-v1".to_string(),
            version: "1.0.0".to_string(),
            page_width: 1654,
            page_height: 2339,
            groups: vec![DetectionGroupHint {
                block_id: "choice_block_1".to_string(),
                field_type: "single_choice".to_string(),
                field_labels: vec!["q1".to_string(), "q2".to_string()],
                bubble_values: vec!["A".to_string(), "B".to_string()],
                search_region: Region { x: 100.0, y: 100.0, width: 400.0, height: 200.0 },
                expected_rows: 2,
                expected_columns: 2,
                min_bubble_width: 8.0,
                max_bubble_width: 40.0,
                min_bubble_height: 8.0,
                max_bubble_height: 40.0,
            }],
        }
    }

    #[test]
    fn validates_layout_hints() {
        let hints = validate_detection_hints(valid_hints()).expect("valid hints");
        assert_eq!(hints.groups[0].block_id, "choice_block_1");
    }

    #[test]
    fn rejects_mismatched_expected_grid_count() {
        let mut hints = valid_hints();
        hints.groups[0].expected_columns = 3;
        let error = validate_detection_hints(hints).expect_err("grid mismatch");
        assert!(error.message().contains("expected grid count"));
    }
}
```

- [ ] **Step 5: Check default build still excludes OpenCV**

Run:

```bash
rtk cargo test -p omr-engine
```

Expected: PASS without building the `opencv` crate.

- [ ] **Step 6: Check OpenCV feature compile**

Run:

```bash
rtk cargo test -p omr-engine --features opencv template_detect::tests
```

Expected: PASS if OpenCV system libraries are available. If this fails because local OpenCV development libraries are missing, keep the feature code but record the missing system package in the final implementation notes, and ensure default tests still pass.

- [ ] **Step 7: Commit**

Run:

```bash
git add Cargo.toml crates/omr-engine/Cargo.toml crates/omr-engine/src/lib.rs crates/omr-engine/src/template_detect.rs
git commit -m "feat: gate opencv template detection tooling"
```

Expected: commit succeeds.

---

### Task 6: Add Layout Hints Fixture

**Files:**
- Create: `fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json`

- [ ] **Step 1: Create hints directory and initial hints JSON**

Create `fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json` using measured regions from the rendered blank template. Start with this shape, then replace the numeric regions and counts with measured values from the actual sheet before committing:

```json
{
  "template_id": "real-answer-sheet-v1",
  "version": "1.0.0",
  "page_width": 1654,
  "page_height": 2339,
  "groups": [
    {
      "block_id": "choice_questions_1_100",
      "field_type": "single_choice",
      "field_labels": ["q1..100"],
      "bubble_values": ["A", "B", "C", "D"],
      "search_region": { "x": 120.0, "y": 500.0, "width": 1420.0, "height": 1450.0 },
      "expected_rows": 100,
      "expected_columns": 4,
      "min_bubble_width": 8.0,
      "max_bubble_width": 40.0,
      "min_bubble_height": 8.0,
      "max_bubble_height": 40.0
    }
  ]
}
```

The exact `page_width`, `page_height`, `search_region`, rows, columns, labels, and values must match the rendered blank sheet and visible answer areas. If the real sheet has multiple sections, split them into multiple `groups` with separate `block_id` and region values.

- [ ] **Step 2: Add a temporary validation test for the committed hints**

Add this test inside `crates/omr-engine/src/template_detect.rs` tests:

```rust
    #[test]
    fn committed_real_sample_hints_are_valid() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json");
        let hints = load_detection_hints(path).expect("real sample hints load");
        assert_eq!(hints.template_id, "real-answer-sheet-v1");
        assert!(!hints.groups.is_empty());
    }
```

- [ ] **Step 3: Run OpenCV feature test**

Run:

```bash
rtk cargo test -p omr-engine --features opencv committed_real_sample_hints_are_valid
```

Expected: PASS. If OpenCV system libraries are unavailable, use `rtk cargo test -p omr-engine --features opencv --no-run committed_real_sample_hints_are_valid` only if it can compile. Do not add the test to default, non-feature code.

- [ ] **Step 4: Commit**

Run:

```bash
git add fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json crates/omr-engine/src/template_detect.rs
git commit -m "test: add real answer sheet layout hints"
```

Expected: commit succeeds.

---
### Task 7: Implement OpenCV Candidate Extraction and Draft Template Output

**Files:**
- Modify: `crates/omr-engine/src/template_detect.rs`
- Create: `crates/omr-engine/examples/detect_answer_sheet_template.rs`
- Modify: `crates/omr-engine/Cargo.toml`

- [ ] **Step 1: Add example metadata**

Edit `crates/omr-engine/Cargo.toml` to include:

```toml
[[example]]
name = "detect_answer_sheet_template"
required-features = ["opencv"]
```

- [ ] **Step 2: Add field type and template conversion helpers**

Extend `crates/omr-engine/src/template_detect.rs` imports:

```rust
use answer_sheet_engine::template::{
    AnswerSheetTemplate, BubbleDirection, BubbleSize, FieldBlock, FieldType, Gap, TemplateDefaults,
};
use fusion_core::{FusionError, FusionResult, ImageSize, Point, Region};
```

Task 5 already added `answer-sheet-engine` as an optional dependency enabled only by `opencv`. Do not make it a default dependency.

Add these helpers to `template_detect.rs`:

```rust
fn parse_field_type(value: &str) -> FusionResult<FieldType> {
    match value {
        "single_choice" => Ok(FieldType::SingleChoice),
        "multiple_choice" => Ok(FieldType::MultipleChoice),
        "digit_bubbles" => Ok(FieldType::DigitBubbles),
        "custom_bubbles" => Ok(FieldType::CustomBubbles),
        other => Err(FusionError::template_invalid(format!(
            "unsupported layout hint field_type: {other}"
        ))),
    }
}

fn sorted_regions_to_block(group: &DetectionGroupHint, mut regions: Vec<Region>) -> FusionResult<FieldBlock> {
    if regions.len() != group.expected_rows * group.expected_columns {
        return Err(FusionError::template_invalid(format!(
            "group {} detected {} candidates but expected {}",
            group.block_id,
            regions.len(),
            group.expected_rows * group.expected_columns
        )));
    }
    regions.sort_by(|a, b| {
        a.y.partial_cmp(&b.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });
    let first = regions[0];
    let bubble_width = average(&regions.iter().map(|region| region.width).collect::<Vec<_>>());
    let bubble_height = average(&regions.iter().map(|region| region.height).collect::<Vec<_>>());
    let bubble_gap_x = if group.expected_columns > 1 {
        regions[1].x - regions[0].x
    } else {
        0.0
    };
    let label_gap_y = if group.expected_rows > 1 {
        regions[group.expected_columns].y - regions[0].y
    } else {
        0.0
    };

    Ok(FieldBlock {
        block_id: group.block_id.clone(),
        field_type: parse_field_type(&group.field_type)?,
        field_labels: group.field_labels.clone(),
        bubble_values: group.bubble_values.clone(),
        origin: Point { x: first.x, y: first.y },
        bubble_gap: Gap { x: bubble_gap_x, y: 0.0 },
        label_gap: Gap { x: 0.0, y: label_gap_y },
        direction: BubbleDirection::Horizontal,
        bubble_size: Some(BubbleSize { width: bubble_width, height: bubble_height }),
    })
}

fn average(values: &[f32]) -> f32 {
    values.iter().copied().sum::<f32>() / values.len() as f32
}

pub fn build_draft_template(
    hints: &TemplateDetectionHints,
    candidates: &[DetectedBubbleCandidate],
) -> FusionResult<AnswerSheetTemplate> {
    let mut blocks = Vec::new();
    for group in &hints.groups {
        let group_regions = candidates
            .iter()
            .filter(|candidate| candidate.group_id == group.block_id)
            .map(|candidate| candidate.region)
            .collect::<Vec<_>>();
        blocks.push(sorted_regions_to_block(group, group_regions)?);
    }
    Ok(AnswerSheetTemplate {
        template_id: hints.template_id.clone(),
        version: hints.version.clone(),
        page: ImageSize { width: hints.page_width, height: hints.page_height },
        defaults: TemplateDefaults {
            bubble_width: 20.0,
            bubble_height: 20.0,
            empty_value: "".to_string(),
        },
        field_blocks: blocks,
        output_columns: hints.groups.iter().flat_map(|group| group.field_labels.clone()).collect(),
    })
}
```

- [ ] **Step 3: Add focused unit tests for template conversion**

Add tests inside `template_detect.rs` tests:

```rust
    #[test]
    fn builds_draft_template_from_sorted_candidates() {
        let hints = valid_hints();
        let candidates = vec![
            DetectedBubbleCandidate { group_id: "choice_block_1".to_string(), region: Region { x: 20.0, y: 30.0, width: 10.0, height: 11.0 } },
            DetectedBubbleCandidate { group_id: "choice_block_1".to_string(), region: Region { x: 35.0, y: 30.0, width: 10.0, height: 11.0 } },
            DetectedBubbleCandidate { group_id: "choice_block_1".to_string(), region: Region { x: 20.0, y: 50.0, width: 10.0, height: 11.0 } },
            DetectedBubbleCandidate { group_id: "choice_block_1".to_string(), region: Region { x: 35.0, y: 50.0, width: 10.0, height: 11.0 } },
        ];

        let template = build_draft_template(&hints, &candidates).expect("draft template");

        assert_eq!(template.template_id, "real-answer-sheet-v1");
        assert_eq!(template.field_blocks[0].origin, Point { x: 20.0, y: 30.0 });
        assert_eq!(template.field_blocks[0].bubble_gap.x, 15.0);
        assert_eq!(template.field_blocks[0].label_gap.y, 20.0);
    }

    #[test]
    fn rejects_candidate_count_mismatch_when_building_template() {
        let hints = valid_hints();
        let candidates = vec![DetectedBubbleCandidate {
            group_id: "choice_block_1".to_string(),
            region: Region { x: 20.0, y: 30.0, width: 10.0, height: 11.0 },
        }];

        let error = build_draft_template(&hints, &candidates).expect_err("count mismatch");
        assert!(error.message().contains("detected 1 candidates"));
    }
```

- [ ] **Step 4: Implement OpenCV contour extraction**

Replace `detect_template_candidates()` with this implementation and add the listed imports:

```rust
use opencv::core::{Mat, Point as CvPoint, Rect, Scalar, Size, Vector};
use opencv::imgcodecs;
use opencv::imgproc;
use opencv::prelude::*;
```

```rust
pub fn detect_template_candidates(
    image_path: impl AsRef<Path>,
    hints: &TemplateDetectionHints,
) -> FusionResult<TemplateDetectionReport> {
    let image_path = image_path.as_ref();
    let image = imgcodecs::imread(
        image_path
            .to_str()
            .ok_or_else(|| FusionError::invalid_input("image path must be valid UTF-8"))?,
        imgcodecs::IMREAD_GRAYSCALE,
    )
    .map_err(|error| FusionError::image_decode(format!("image could not be loaded by OpenCV: {error}")))?;
    if image.empty() {
        return Err(FusionError::image_decode(format!(
            "image {} could not be loaded by OpenCV",
            image_path.display()
        )));
    }
    let image_width = image.cols() as u32;
    let image_height = image.rows() as u32;
    if image_width != hints.page_width || image_height != hints.page_height {
        return Err(FusionError::template_mismatch(format!(
            "image dimensions {}x{} do not match hints {}x{}",
            image_width, image_height, hints.page_width, hints.page_height
        )));
    }

    let mut thresholded = Mat::default();
    imgproc::threshold(
        &image,
        &mut thresholded,
        0.0,
        255.0,
        imgproc::THRESH_BINARY_INV | imgproc::THRESH_OTSU,
    )
    .map_err(|error| FusionError::image_decode(format!("threshold failed: {error}")))?;

    let kernel = imgproc::get_structuring_element(
        imgproc::MORPH_ELLIPSE,
        Size::new(3, 3),
        CvPoint::new(-1, -1),
    )
    .map_err(|error| FusionError::image_decode(format!("morphology kernel failed: {error}")))?;
    let mut cleaned = Mat::default();
    imgproc::morphology_ex(
        &thresholded,
        &mut cleaned,
        imgproc::MORPH_OPEN,
        &kernel,
        CvPoint::new(-1, -1),
        1,
        opencv::core::BORDER_CONSTANT,
        Scalar::all(0.0),
    )
    .map_err(|error| FusionError::image_decode(format!("morphology failed: {error}")))?;

    let mut contours: Vector<Vector<CvPoint>> = Vector::new();
    imgproc::find_contours(
        &cleaned,
        &mut contours,
        imgproc::RETR_EXTERNAL,
        imgproc::CHAIN_APPROX_SIMPLE,
        CvPoint::new(0, 0),
    )
    .map_err(|error| FusionError::image_decode(format!("find contours failed: {error}")))?;

    let mut accepted = Vec::new();
    let mut rejected_count = 0usize;
    for index in 0..contours.len() {
        let contour = contours.get(index).map_err(|error| FusionError::image_decode(format!("contour read failed: {error}")))?;
        let rect = imgproc::bounding_rect(&contour)
            .map_err(|error| FusionError::image_decode(format!("bounding rect failed: {error}")))?;
        let region = rect_to_region(rect)?;
        let mut matched = false;
        for group in &hints.groups {
            if region_is_candidate_for_group(region, group) {
                accepted.push(DetectedBubbleCandidate {
                    region,
                    group_id: group.block_id.clone(),
                });
                matched = true;
                break;
            }
        }
        if !matched {
            rejected_count += 1;
        }
    }

    for group in &hints.groups {
        let group_count = accepted.iter().filter(|candidate| candidate.group_id == group.block_id).count();
        let expected = group.expected_rows * group.expected_columns;
        if group_count != expected {
            return Err(FusionError::template_invalid(format!(
                "group {} accepted candidate count {} did not match expected {}",
                group.block_id, group_count, expected
            )));
        }
    }

    Ok(TemplateDetectionReport {
        image_width,
        image_height,
        accepted_count: accepted.len(),
        rejected_count,
        candidates: accepted,
    })
}

fn rect_to_region(rect: Rect) -> FusionResult<Region> {
    Region::new(rect.x as f32, rect.y as f32, rect.width as f32, rect.height as f32)
}

fn region_is_candidate_for_group(region: Region, group: &DetectionGroupHint) -> bool {
    region.width >= group.min_bubble_width
        && region.width <= group.max_bubble_width
        && region.height >= group.min_bubble_height
        && region.height <= group.max_bubble_height
        && group.search_region.x <= region.x
        && group.search_region.y <= region.y
        && group.search_region.right() >= region.right()
        && group.search_region.bottom() >= region.bottom()
}
```

- [ ] **Step 5: Write detection CLI**

Create `crates/omr-engine/examples/detect_answer_sheet_template.rs`:

```rust
use fusion_core::{FusionError, FusionResult};
use omr_engine::template_detect::{
    build_draft_template, detect_template_candidates, load_detection_hints,
};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> FusionResult<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 || args[1] == "--help" || args[1] == "-h" {
        print_help(&args[0]);
        if args.len() == 2 {
            return Ok(());
        }
        return Err(FusionError::invalid_input("expected exactly 3 arguments"));
    }

    let image_path = PathBuf::from(&args[1]);
    let hints_path = PathBuf::from(&args[2]);
    let draft_template_path = PathBuf::from(&args[3]);

    let hints = load_detection_hints(&hints_path)?;
    let report = detect_template_candidates(&image_path, &hints)?;
    let template = build_draft_template(&hints, &report.candidates)?;
    let json = serde_json::to_string_pretty(&template).map_err(|error| {
        FusionError::template_invalid(format!("draft template JSON could not be written: {error}"))
    })?;
    std::fs::write(&draft_template_path, format!("{json}\n")).map_err(|error| {
        FusionError::invalid_input(format!(
            "draft template file {} could not be written: {error}",
            draft_template_path.display()
        ))
    })?;
    eprintln!(
        "detected {} accepted candidates and {} rejected contours; wrote {}",
        report.accepted_count,
        report.rejected_count,
        draft_template_path.display()
    );
    Ok(())
}

fn print_help(program: &str) {
    eprintln!("Usage: {program} <rendered-template.png> <layout-hints.json> <draft-template.json>");
}
```

- [ ] **Step 6: Run OpenCV checks**

Run:

```bash
rtk cargo test -p omr-engine --features opencv template_detect::tests
rtk cargo check -p omr-engine --features opencv --example detect_answer_sheet_template
rtk cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- --help
```

Expected: tests and checks pass, help command exits successfully.

- [ ] **Step 7: Commit**

Run:

```bash
git add crates/omr-engine/Cargo.toml crates/omr-engine/src/template_detect.rs crates/omr-engine/examples/detect_answer_sheet_template.rs
git commit -m "feat: detect answer sheet template candidates"
```

Expected: commit succeeds.

---

### Task 8: Generate Draft Template and Confirmed Template Fixture

**Files:**
- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json`
- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json`

- [ ] **Step 1: Generate draft template**

Run:

```bash
mkdir -p fixtures/answer-sheets/real-samples/templates
rtk cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json
```

Expected: command succeeds and prints the accepted candidate count.

- [ ] **Step 2: Promote human-confirmed template**

Copy the draft to confirmed template after inspecting the generated coordinates against the rendered blank answer sheet:

```bash
cp fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json
```

Then edit `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json` only if inspection shows a systematic offset, wrong row grouping, wrong question range, or wrong bubble size. Keep `template_id` as `real-answer-sheet-v1` and `version` as `1.0.0`.

- [ ] **Step 3: Validate confirmed template with existing loader**

Run:

```bash
python3 - <<'PY'
import json
from pathlib import Path
path = Path('fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json')
data = json.loads(path.read_text())
assert data['template_id'] == 'real-answer-sheet-v1'
assert data['version'] == '1.0.0'
assert data['field_blocks'], 'field_blocks must not be empty'
assert data['output_columns'], 'output_columns must not be empty'
print('confirmed_template_json_shape=ok')
PY
rtk cargo test -p answer-sheet-engine template_io::tests::loads_valid_template_json_string
```

Expected: JSON shape check passes and answer-sheet-engine test passes. The committed real template will be loaded by the default regression test in Task 11.

- [ ] **Step 4: Commit**

Run:

```bash
git add fixtures/answer-sheets/real-samples/templates
git commit -m "test: add confirmed real answer sheet template"
```

Expected: commit succeeds.

---
### Task 9: Add Development Overlay Output

**Files:**
- Modify: `crates/omr-engine/src/template_detect.rs`
- Modify: `crates/omr-engine/examples/detect_answer_sheet_template.rs`
- Create: `fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-detected-overlay.png`
- Create: `fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-confirmed-overlay.png`

- [ ] **Step 1: Add overlay writer function**

Add this function to `crates/omr-engine/src/template_detect.rs`:

```rust
pub fn write_detection_overlay(
    image_path: impl AsRef<Path>,
    candidates: &[DetectedBubbleCandidate],
    overlay_path: impl AsRef<Path>,
) -> FusionResult<()> {
    let image_path = image_path.as_ref();
    let overlay_path = overlay_path.as_ref();
    let mut image = imgcodecs::imread(
        image_path
            .to_str()
            .ok_or_else(|| FusionError::invalid_input("image path must be valid UTF-8"))?,
        imgcodecs::IMREAD_COLOR,
    )
    .map_err(|error| FusionError::image_decode(format!("image could not be loaded by OpenCV: {error}")))?;
    if image.empty() {
        return Err(FusionError::image_decode(format!(
            "image {} could not be loaded by OpenCV",
            image_path.display()
        )));
    }

    for candidate in candidates {
        let rect = Rect::new(
            candidate.region.x.round() as i32,
            candidate.region.y.round() as i32,
            candidate.region.width.round() as i32,
            candidate.region.height.round() as i32,
        );
        imgproc::rectangle(
            &mut image,
            rect,
            Scalar::new(0.0, 255.0, 0.0, 0.0),
            2,
            imgproc::LINE_8,
            0,
        )
        .map_err(|error| FusionError::image_decode(format!("overlay rectangle failed: {error}")))?;
    }

    imgcodecs::imwrite(
        overlay_path
            .to_str()
            .ok_or_else(|| FusionError::invalid_input("overlay path must be valid UTF-8"))?,
        &image,
        &Vector::new(),
    )
    .map_err(|error| FusionError::invalid_input(format!("overlay PNG could not be written: {error}")))?;
    Ok(())
}
```

- [ ] **Step 2: Update detection CLI to accept overlay path**

Change `crates/omr-engine/examples/detect_answer_sheet_template.rs` argument handling to require 4 user arguments:

```rust
if args.len() != 5 || args[1] == "--help" || args[1] == "-h" {
    print_help(&args[0]);
    if args.len() == 2 {
        return Ok(());
    }
    return Err(FusionError::invalid_input("expected exactly 4 arguments"));
}

let image_path = PathBuf::from(&args[1]);
let hints_path = PathBuf::from(&args[2]);
let draft_template_path = PathBuf::from(&args[3]);
let overlay_path = PathBuf::from(&args[4]);
```

Import and call `write_detection_overlay`:

```rust
use omr_engine::template_detect::{
    build_draft_template, detect_template_candidates, load_detection_hints, write_detection_overlay,
};
```

```rust
write_detection_overlay(&image_path, &report.candidates, &overlay_path)?;
eprintln!(
    "detected {} accepted candidates and {} rejected contours; wrote {} and {}",
    report.accepted_count,
    report.rejected_count,
    draft_template_path.display(),
    overlay_path.display()
);
```

Update help text:

```rust
fn print_help(program: &str) {
    eprintln!("Usage: {program} <rendered-template.png> <layout-hints.json> <draft-template.json> <overlay.png>");
}
```

- [ ] **Step 3: Generate detected overlay**

Run:

```bash
mkdir -p fixtures/answer-sheets/real-samples/overlays
rtk cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json \
  fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-detected-overlay.png
```

Expected: command succeeds and overlay PNG exists.

- [ ] **Step 4: Create confirmed overlay copy**

If the confirmed template equals the draft, copy the detected overlay:

```bash
cp fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-detected-overlay.png \
  fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-confirmed-overlay.png
```

If the confirmed template differs from the draft, add a small follow-up helper or temporary script to draw confirmed template regions from `real-answer-sheet-template.json`; commit that helper only if it remains generally useful.

- [ ] **Step 5: Verify overlays are non-empty**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
for path in [
    Path('fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-detected-overlay.png'),
    Path('fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-confirmed-overlay.png'),
]:
    assert path.exists(), path
    assert path.stat().st_size > 0, path
print('template_overlays=ok')
PY
```

Expected: `template_overlays=ok`.

- [ ] **Step 6: Commit**

Run:

```bash
git add crates/omr-engine/src/template_detect.rs crates/omr-engine/examples/detect_answer_sheet_template.rs fixtures/answer-sheets/real-samples/overlays
git commit -m "feat: write answer sheet detection overlays"
```

Expected: commit succeeds.

---

### Task 10: Add Expected Recognition JSON Writer

**Files:**
- Modify: `crates/exam-runtime/Cargo.toml`
- Create: `crates/exam-runtime/examples/write_answer_sheet_expected.rs`
- Create: `fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-1.expected.json`
- Create: `fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-2.expected.json`

- [ ] **Step 1: Add example metadata**

Edit `crates/exam-runtime/Cargo.toml`:

```toml
[[example]]
name = "write_answer_sheet_expected"
```

- [ ] **Step 2: Write expected JSON example**

Create `crates/exam-runtime/examples/write_answer_sheet_expected.rs`:

```rust
use exam_runtime::answer_sheet::{recognize_answer_sheet_files, RecognizeAnswerSheetFilesRequest};
use fusion_core::{FusionError, FusionResult};
use omr_engine::OmrOptions;
use serde_json::{json, Value};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> FusionResult<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 4 || args[1] == "--help" || args[1] == "-h" {
        print_help(&args[0]);
        if args.len() == 2 {
            return Ok(());
        }
        return Err(FusionError::invalid_input("expected exactly 3 arguments"));
    }

    let template_path = PathBuf::from(&args[1]);
    let image_path = PathBuf::from(&args[2]);
    let output_path = PathBuf::from(&args[3]);
    let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
        template_path,
        image_path,
        options: OmrOptions::default(),
    })?;
    let stable = json!({
        "status": result.status,
        "template_id": result.template_id,
        "answers": result.answers,
        "warnings": result.warnings,
    });
    let normalized = sort_json(stable);
    let json = serde_json::to_string_pretty(&normalized).map_err(|error| {
        FusionError::recognition_failed(format!("expected JSON could not be serialized: {error}"))
    })?;
    std::fs::write(&output_path, format!("{json}\n")).map_err(|error| {
        FusionError::invalid_input(format!(
            "expected JSON file {} could not be written: {error}",
            output_path.display()
        ))
    })?;
    eprintln!("wrote {}", output_path.display());
    Ok(())
}

fn sort_json(value: Value) -> Value {
    match value {
        Value::Array(values) => Value::Array(values.into_iter().map(sort_json).collect()),
        Value::Object(map) => {
            let sorted = map.into_iter().map(|(key, value)| (key, sort_json(value))).collect();
            Value::Object(sorted)
        }
        other => other,
    }
}

fn print_help(program: &str) {
    eprintln!("Usage: {program} <template.json> <sheet.png> <expected.json>");
}
```

- [ ] **Step 3: Check example**

Run:

```bash
rtk cargo check -p exam-runtime --example write_answer_sheet_expected
```

Expected: PASS.

- [ ] **Step 4: Generate expected JSON for filled sample 1**

Run:

```bash
mkdir -p fixtures/answer-sheets/real-samples/expected
rtk cargo run -p exam-runtime --example write_answer_sheet_expected -- \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-1.expected.json
```

Expected: command succeeds and writes expected JSON.

- [ ] **Step 5: Generate expected JSON for filled sample 2**

Run:

```bash
rtk cargo run -p exam-runtime --example write_answer_sheet_expected -- \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-2.expected.json
```

Expected: command succeeds and writes expected JSON.

- [ ] **Step 6: Review expected JSON stability**

Run:

```bash
python3 - <<'PY'
import json
from pathlib import Path
for path in Path('fixtures/answer-sheets/real-samples/expected').glob('*.expected.json'):
    data = json.loads(path.read_text())
    assert set(data) == {'status', 'template_id', 'answers', 'warnings'}, path
    assert data['template_id'] == 'real-answer-sheet-v1', path
    assert isinstance(data['answers'], list) and data['answers'], path
print('expected_recognition_json=ok')
PY
```

Expected: `expected_recognition_json=ok`.

- [ ] **Step 7: Commit**

Run:

```bash
git add crates/exam-runtime/Cargo.toml crates/exam-runtime/examples/write_answer_sheet_expected.rs fixtures/answer-sheets/real-samples/expected
git commit -m "test: add real answer sheet expected recognition"
```

Expected: commit succeeds.

---

### Task 11: Add Default Real Fixture Regression Test

**Files:**
- Create: `crates/exam-runtime/tests/real_answer_sheet_fixture.rs`

- [ ] **Step 1: Write failing regression test**

Create `crates/exam-runtime/tests/real_answer_sheet_fixture.rs`:

```rust
use exam_runtime::answer_sheet::{recognize_answer_sheet_files, RecognizeAnswerSheetFilesRequest};
use omr_engine::OmrOptions;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

#[test]
fn recognizes_real_answer_sheet_filled_sample_1_against_expected_json() {
    assert_real_fixture_matches(
        "answer-sheet-filled-1-page1-200dpi.png",
        "answer-sheet-filled-1.expected.json",
    );
}

#[test]
fn recognizes_real_answer_sheet_filled_sample_2_against_expected_json() {
    assert_real_fixture_matches(
        "answer-sheet-filled-2-page1-200dpi.png",
        "answer-sheet-filled-2.expected.json",
    );
}

fn assert_real_fixture_matches(image_name: &str, expected_name: &str) {
    let root = fixture_root();
    let template_path = root.join("templates/real-answer-sheet-template.json");
    let image_path = root.join("rendered").join(image_name);
    let expected_path = root.join("expected").join(expected_name);

    let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
        template_path,
        image_path,
        options: OmrOptions::default(),
    })
    .expect("real answer sheet recognizes");
    let actual = stable_result_json(result);
    let expected: Value = serde_json::from_str(
        &std::fs::read_to_string(&expected_path).expect("expected JSON is readable"),
    )
    .expect("expected JSON parses");

    assert_eq!(actual, expected);
}

fn stable_result_json(result: exam_runtime::answer_sheet::AnswerSheetRecognitionResult) -> Value {
    json!({
        "status": result.status,
        "template_id": result.template_id,
        "answers": result.answers,
        "warnings": result.warnings,
    })
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/answer-sheets/real-samples")
}
```

- [ ] **Step 2: Run test to verify it fails if expected artifacts are missing or mismatched**

Run:

```bash
rtk cargo test -p exam-runtime --test real_answer_sheet_fixture
```

Expected: PASS if Tasks 8 and 10 produced consistent files. If it fails, inspect the diff. Fix the human-confirmed template when coordinates are wrong, then regenerate expected JSON with Task 10 commands. Do not weaken the assertions.

- [ ] **Step 3: Verify default workspace includes the test without OpenCV/PDF features**

Run:

```bash
rtk cargo test --workspace
```

Expected: PASS without requiring PDFium or OpenCV features.

- [ ] **Step 4: Commit**

Run:

```bash
git add crates/exam-runtime/tests/real_answer_sheet_fixture.rs fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json fixtures/answer-sheets/real-samples/expected
git commit -m "test: recognize real answer sheet fixtures"
```

Expected: commit succeeds.

---

### Task 12: Document Phase 1.7 Demo and Gates

**Files:**
- Create: `docs/30-phases/phase1-7-real-fixture-opencv-validation/demo.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Write Phase 1.7 demo documentation**

Create `docs/30-phases/phase1-7-real-fixture-opencv-validation/demo.md`:

````markdown
# Phase 1.7 Real Fixture OpenCV Validation Demo

Phase 1.7 adds a real answer-sheet fixture baseline for development and regression testing.

## Production boundary

The production OMR path remains unchanged:

```text
application-owned template coordinates + PNG/JPEG image -> exam-runtime -> recognition JSON
```

OpenCV and PDF rendering are development verification tools only. They are not production ingestion paths and they do not replace application-owned template coordinates.

## Source PDFs

The public sample PDFs are committed under `docs/answersheet/`:

- `答题卡模版.pdf`
- `答题答题卡1.pdf`
- `答题答题卡2.pdf`

## Default regression gate

Default tests consume only committed PNG/template/expected JSON fixtures:

```bash
cargo fmt --check
cargo test --workspace
cargo metadata --no-deps
```

The default gate does not require PDFium or OpenCV.

## Regenerate rendered PNG fixtures

```bash
cargo run -p omr-engine --features pdf --example render_pdf_page -- \
  docs/answersheet/答题卡模版.pdf \
  1 \
  200 \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png

cargo run -p omr-engine --features pdf --example render_pdf_page -- \
  docs/answersheet/答题答题卡1.pdf \
  1 \
  200 \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png

cargo run -p omr-engine --features pdf --example render_pdf_page -- \
  docs/answersheet/答题答题卡2.pdf \
  1 \
  200 \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png
```

## Regenerate draft template with OpenCV

```bash
cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/hints/real-answer-sheet-layout-hints.json \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json \
  fixtures/answer-sheets/real-samples/overlays/real-answer-sheet-template-detected-overlay.png
```

Review the overlay before promoting a draft to `templates/real-answer-sheet-template.json`.

## Regenerate expected recognition JSON

```bash
cargo run -p exam-runtime --example write_answer_sheet_expected -- \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-1.expected.json

cargo run -p exam-runtime --example write_answer_sheet_expected -- \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-2-page1-200dpi.png \
  fixtures/answer-sheets/real-samples/expected/answer-sheet-filled-2.expected.json
```

## Optional gates

```bash
cargo test -p omr-engine --features pdf
cargo check -p omr-engine --features pdf --example render_pdf_page
cargo test -p omr-engine --features opencv template_detect::tests
cargo check -p omr-engine --features opencv --example detect_answer_sheet_template
```
````

- [ ] **Step 2: Link docs from docs index**

Add these bullets to `docs/README.md` in the phase or specs section that already lists recent Phase docs:

```text
Add one bullet each for these docs/README.md-relative paths:

superpowers/specs/2026-07-25-phase1-7-real-fixture-opencv-validation-design.md
30-phases/phase1-7-real-fixture-opencv-validation/demo.md
answersheet/README.md
```

If the design link already exists, keep one copy and add only the new demo/source links.

- [ ] **Step 3: Verify docs links**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re
bad=[]
for md in Path('docs').rglob('*.md'):
    text=md.read_text(encoding='utf-8')
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target=match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path=(md.parent / target.split('#')[0]).resolve()
        if target.split('#')[0] and not path.exists():
            bad.append((str(md), target))
if bad:
    for item in bad:
        print(item)
    raise SystemExit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 4: Commit**

Run:

```bash
git add docs/30-phases/phase1-7-real-fixture-opencv-validation/demo.md docs/README.md
git commit -m "docs: document real answer sheet fixture validation"
```

Expected: commit succeeds.

---

### Task 13: Final Verification and Metadata Checks

**Files:**
- No source edits expected unless verification exposes a defect.

- [ ] **Step 1: Format check**

Run:

```bash
rtk cargo fmt --check
```

Expected: PASS.

- [ ] **Step 2: Default workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: PASS. This must not require PDFium or OpenCV.

- [ ] **Step 3: Metadata check**

Run:

```bash
rtk cargo metadata --no-deps
```

Expected: PASS.

- [ ] **Step 4: PDF gate**

Run:

```bash
rtk cargo test -p omr-engine --features pdf
rtk cargo test -p exam-runtime --features pdf
rtk cargo check -p omr-engine --features pdf --example render_pdf_page
rtk cargo check -p exam-runtime --features pdf --example recognize_answer_sheet_pdf
```

Expected: PASS.

- [ ] **Step 5: OpenCV gate**

Run:

```bash
rtk cargo test -p omr-engine --features opencv template_detect::tests
rtk cargo check -p omr-engine --features opencv --example detect_answer_sheet_template
rtk cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- --help
```

Expected: PASS when local OpenCV development libraries are available. If unavailable, final notes must say OpenCV gate was blocked by local system dependency, and must include the exact compiler or linker message. Default and PDF gates must still pass.

- [ ] **Step 6: Docs link check**

Run the same markdown link checker from Task 12 Step 3.

Expected: `markdown_links=ok`.

- [ ] **Step 7: Final status**

Run:

```bash
rtk git status --short
rtk git log --oneline -n 12
```

Expected: only intentional uncommitted changes remain. Prefer no uncommitted changes at completion.

---

## Self-Review Checklist for Implementer

Before reporting Phase 1.7 complete, verify these outcomes directly:

1. `docs/answersheet/` contains and commits all three source PDFs.
2. `fixtures/answer-sheets/real-samples/rendered/` contains all three 200 DPI PNGs.
3. `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json` loads through `answer-sheet-engine` validation and is human-confirmed against an overlay.
4. `fixtures/answer-sheets/real-samples/expected/` contains stable JSON for at least filled sample 1, preferably both filled samples.
5. `crates/exam-runtime/tests/real_answer_sheet_fixture.rs` passes under default `cargo test --workspace` without feature flags.
6. `opencv` and `pdf` features remain optional and are absent from default feature lists.
7. No production service endpoint, OCR, annotation UI, scoring, DB model, batch import, CSV workflow, or file-moving side effect was added.
8. Documentation explains regeneration commands and the production boundary.
