# Phase 1.5 Real-File OMR Demo Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a real-file OMR demo path where `template.json + sheet.png/jpeg` produces structured answer-sheet recognition JSON using the existing Phase 1 OMR runtime.

**Architecture:** Keep the existing layering intact. `answer-sheet-engine` owns JSON template loading and validation, `omr-engine` owns PNG/JPEG decoding plus deterministic grayscale resizing, and `exam-runtime` composes template loading, image loading, normalization, and existing recognition. The demo command is an example binary, not a production batch workflow or service process.

**Tech Stack:** Rust 2021 workspace, `serde`/`serde_json` for template/result JSON, `image` for PNG/JPEG decoding and resizing, existing `FusionResult`/`FusionError`, Cargo tests for unit and end-to-end fixture coverage.

---

## 1. Scope Decisions

### 1.1 Included

1. JSON template loading from string and file path.
2. Template validation by reusing `answer_sheet_engine::layout::expand_template_bubbles`.
3. PNG/JPEG decoding into `omr_engine::image_buffer::GrayImageBuffer`.
4. Deterministic grayscale resize to `fusion_core::ImageSize`.
5. Runtime helper that accepts template and image file paths.
6. Example command that writes recognition JSON to stdout.
7. A small fixture template and a small fixture PNG for regression tests and demos.
8. Documentation for the runnable demo command.

### 1.2 Excluded

1. No scoring or answer keys.
2. No teacher review UI or workflows.
3. No school, class, student, exam, or question database models.
4. No CSV append workflow.
5. No directory recursion or batch file movement.
6. No OCR model logic.
7. No VLM or LLM recognition path.
8. No required OpenCV dependency.

---

## 2. File Structure

### 2.1 Create

- `crates/answer-sheet-engine/src/template_io.rs`
  - Parse `AnswerSheetTemplate` from JSON string.
  - Load template JSON from file path.
  - Validate by expanding bubbles.

- `crates/omr-engine/src/image_io.rs`
  - Decode PNG/JPEG bytes and files through the `image` crate.
  - Convert decoded images to grayscale `GrayImageBuffer`.

- `crates/omr-engine/src/normalize.rs`
  - Resize `GrayImageBuffer` to a target `ImageSize` using deterministic nearest-neighbor sampling for tests and demos.

- `crates/exam-runtime/examples/recognize_answer_sheet.rs`
  - Parse `--template <path>` and `--image <path>`.
  - Call runtime file helper.
  - Emit pretty JSON result to stdout.

- `fixtures/answer-sheets/templates/simple-choice.json`
  - Minimal template with one single-choice field `q1` and bubbles A/B.

- `fixtures/answer-sheets/images/simple-choice.png`
  - Small grayscale PNG where bubble A is dark and bubble B is light.

- `docs/30-phases/phase1-5-real-file-omr-demo/demo.md`
  - Demo command, fixture paths, expected JSON fields, and scope note.

### 2.2 Modify

- `crates/answer-sheet-engine/src/lib.rs`
  - Export `template_io`.

- `crates/answer-sheet-engine/Cargo.toml`
  - Add `serde_json = { workspace = true }`.

- `crates/omr-engine/src/lib.rs`
  - Export `image_io` and `normalize`.

- `crates/exam-runtime/src/answer_sheet.rs`
  - Add file-oriented request struct and helper.

- `crates/exam-runtime/Cargo.toml`
  - Add `serde_json = { workspace = true }` for the example binary.

- `crates/omr-engine/src/image_buffer.rs`
  - Add a read-only `pixels()` accessor so image I/O tests and normalization can inspect the buffer without exposing mutation.

- `docs/README.md`
  - Link the Phase 1.5 demo document.

---

## 3. Task List

### Task 1: Template JSON loading and validation

**Files:**
- Create: `crates/answer-sheet-engine/src/template_io.rs`
- Modify: `crates/answer-sheet-engine/src/lib.rs`
- Modify: `crates/answer-sheet-engine/Cargo.toml`
- Test: `crates/answer-sheet-engine/src/template_io.rs`

- [ ] **Step 1: Add the dependency before writing tests**

Modify `crates/answer-sheet-engine/Cargo.toml` so `[dependencies]` is exactly:

```toml
[dependencies]
fusion-core = { path = "../fusion-core" }
omr-engine = { path = "../omr-engine" }
serde = { workspace = true }
serde_json = { workspace = true }
```

- [ ] **Step 2: Export the new module**

Modify `crates/answer-sheet-engine/src/lib.rs` so the module exports include `template_io`:

```rust
//! Answer-sheet template and aggregation boundary.

pub mod aggregate;
pub mod field_range;
pub mod layout;
pub mod template;
pub mod template_io;

pub use template::AnswerSheetTemplate;
```

Keep the existing `AnswerSheetStatus` enum and tests below those lines unchanged.

- [ ] **Step 3: Write failing tests and function signatures**

Create `crates/answer-sheet-engine/src/template_io.rs` with this full content:

```rust
use crate::layout::expand_template_bubbles;
use crate::template::AnswerSheetTemplate;
use fusion_core::{FusionError, FusionResult};
use std::fs;
use std::path::Path;

pub fn load_template_json_str(json: &str) -> FusionResult<AnswerSheetTemplate> {
    let template: AnswerSheetTemplate = serde_json::from_str(json).map_err(|error| {
        FusionError::template_invalid(format!("template JSON could not be parsed: {error}"))
    })?;
    validate_loaded_template(template)
}

pub fn load_template_json_file(path: impl AsRef<Path>) -> FusionResult<AnswerSheetTemplate> {
    let path = path.as_ref();
    let json = fs::read_to_string(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "template file {} could not be read: {error}",
            path.display()
        ))
    })?;
    load_template_json_str(&json)
}

fn validate_loaded_template(template: AnswerSheetTemplate) -> FusionResult<AnswerSheetTemplate> {
    expand_template_bubbles(&template)?;
    Ok(template)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn valid_template_json() -> &'static str {
        r#"{
          "template_id": "simple-choice-v1",
          "version": "1.0.0",
          "page": { "width": 40, "height": 20 },
          "defaults": {
            "bubble_width": 10.0,
            "bubble_height": 10.0,
            "empty_value": ""
          },
          "field_blocks": [{
            "block_id": "choice_block_1",
            "field_type": "single_choice",
            "field_labels": ["q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 15.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#
    }

    #[test]
    fn loads_valid_template_json_string() {
        let template = load_template_json_str(valid_template_json()).expect("template loads");
        assert_eq!(template.template_id, "simple-choice-v1");
        assert_eq!(template.field_blocks[0].bubble_values, vec!["A", "B"]);
    }

    #[test]
    fn rejects_malformed_template_json() {
        let error = load_template_json_str("{ not-json").expect_err("malformed JSON fails");
        assert!(error.message().contains("template JSON could not be parsed"));
    }

    #[test]
    fn rejects_template_with_out_of_bounds_roi() {
        let invalid = valid_template_json().replace(
            "\"origin\": { \"x\": 5.0, \"y\": 5.0 }",
            "\"origin\": { \"x\": 35.0, \"y\": 5.0 }",
        );
        let error = load_template_json_str(&invalid).expect_err("invalid ROI fails");
        assert!(error.message().contains("outside template page"));
    }

    #[test]
    fn loads_valid_template_json_file() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-template-{}-{}.json",
            std::process::id(),
            "simple-choice"
        ));
        fs::write(&path, valid_template_json()).expect("write template fixture");

        let template = load_template_json_file(&path).expect("template file loads");

        fs::remove_file(&path).expect("remove template fixture");
        assert_eq!(template.template_id, "simple-choice-v1");
    }
}
```

- [ ] **Step 4: Run tests to verify behavior**

Run:

```bash
rtk cargo test -p answer-sheet-engine template_io -- --nocapture
```

Expected: PASS with 4 `template_io` tests.

- [ ] **Step 5: Commit**

```bash
git add crates/answer-sheet-engine/Cargo.toml crates/answer-sheet-engine/src/lib.rs crates/answer-sheet-engine/src/template_io.rs Cargo.lock
git commit -m "feat: load answer sheet templates from JSON"
```

---

### Task 2: Image decoding into `GrayImageBuffer`

**Files:**
- Create: `crates/omr-engine/src/image_io.rs`
- Modify: `crates/omr-engine/src/lib.rs`
- Modify: `crates/omr-engine/src/image_buffer.rs`
- Test: `crates/omr-engine/src/image_io.rs`

- [ ] **Step 1: Add a read-only pixel accessor**

Modify `crates/omr-engine/src/image_buffer.rs` by adding this method inside `impl GrayImageBuffer` after `size()`:

```rust
    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }
```

- [ ] **Step 2: Export the new image I/O module**

Modify `crates/omr-engine/src/lib.rs` so the module list at the top includes `image_io`:

```rust
pub mod classify;
pub mod config;
pub mod image_buffer;
pub mod image_io;
pub mod sampling;
pub mod threshold;
```

- [ ] **Step 3: Write image decode tests and implementation**

Create `crates/omr-engine/src/image_io.rs` with this full content:

```rust
use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, ImageSize};
use image::ImageReader;
use std::fs;
use std::io::Cursor;
use std::path::Path;

pub fn decode_gray_image_bytes(bytes: &[u8]) -> FusionResult<GrayImageBuffer> {
    let reader = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|error| FusionError::image_decode(format!("image format could not be guessed: {error}")))?;
    let image = reader
        .decode()
        .map_err(|error| FusionError::image_decode(format!("image bytes could not be decoded: {error}")))?;
    let gray = image.to_luma8();
    let size = ImageSize::new(gray.width(), gray.height())?;
    GrayImageBuffer::new(size, gray.into_raw())
}

pub fn decode_gray_image_file(path: impl AsRef<Path>) -> FusionResult<GrayImageBuffer> {
    let path = path.as_ref();
    let bytes = fs::read(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "image file {} could not be read: {error}",
            path.display()
        ))
    })?;
    decode_gray_image_bytes(&bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, ImageFormat, Luma, Rgb};

    #[test]
    fn decodes_png_bytes_to_gray_image_buffer() {
        let image = ImageBuffer::<Luma<u8>, Vec<u8>>::from_fn(2, 2, |x, y| {
            if x == y { Luma([32]) } else { Luma([220]) }
        });
        let mut bytes = Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, ImageFormat::Png)
            .expect("encode png");

        let decoded = decode_gray_image_bytes(bytes.get_ref()).expect("decode png");

        assert_eq!(decoded.size(), ImageSize { width: 2, height: 2 });
        assert_eq!(decoded.get(0, 0), Some(32));
        assert_eq!(decoded.get(1, 0), Some(220));
    }

    #[test]
    fn decodes_rgb_jpeg_bytes_to_gray_image_buffer() {
        let image = ImageBuffer::<Rgb<u8>, Vec<u8>>::from_fn(2, 1, |x, _| {
            if x == 0 { Rgb([0, 0, 0]) } else { Rgb([255, 255, 255]) }
        });
        let mut bytes = Cursor::new(Vec::new());
        image
            .write_to(&mut bytes, ImageFormat::Jpeg)
            .expect("encode jpeg");

        let decoded = decode_gray_image_bytes(bytes.get_ref()).expect("decode jpeg");

        assert_eq!(decoded.size(), ImageSize { width: 2, height: 1 });
        assert!(decoded.get(0, 0).expect("black pixel") < 20);
        assert!(decoded.get(1, 0).expect("white pixel") > 235);
    }

    #[test]
    fn rejects_non_image_bytes() {
        let error = decode_gray_image_bytes(b"not an image").expect_err("decode fails");
        assert!(error.message().contains("image"));
    }
}
```

- [ ] **Step 4: Run tests to verify behavior**

Run:

```bash
rtk cargo test -p omr-engine image_io -- --nocapture
```

Expected: PASS with 3 `image_io` tests.

- [ ] **Step 5: Commit**

```bash
git add crates/omr-engine/src/image_buffer.rs crates/omr-engine/src/lib.rs crates/omr-engine/src/image_io.rs
git commit -m "feat: decode OMR images to grayscale buffers"
```

---

### Task 3: Deterministic image normalization

**Files:**
- Create: `crates/omr-engine/src/normalize.rs`
- Modify: `crates/omr-engine/src/lib.rs`
- Test: `crates/omr-engine/src/normalize.rs`

- [ ] **Step 1: Export the normalize module**

Modify `crates/omr-engine/src/lib.rs` so the module list includes `normalize`:

```rust
pub mod classify;
pub mod config;
pub mod image_buffer;
pub mod image_io;
pub mod normalize;
pub mod sampling;
pub mod threshold;
```

- [ ] **Step 2: Write normalization tests and implementation**

Create `crates/omr-engine/src/normalize.rs` with this full content:

```rust
use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionResult, ImageSize};

pub fn resize_nearest_gray(
    image: &GrayImageBuffer,
    target_size: ImageSize,
) -> FusionResult<GrayImageBuffer> {
    ImageSize::new(target_size.width, target_size.height)?;

    if image.size() == target_size {
        return Ok(image.clone());
    }

    let source_size = image.size();
    let mut pixels = Vec::with_capacity(target_size.width as usize * target_size.height as usize);

    for target_y in 0..target_size.height {
        let source_y = (target_y as u64 * source_size.height as u64 / target_size.height as u64) as u32;
        for target_x in 0..target_size.width {
            let source_x = (target_x as u64 * source_size.width as u64 / target_size.width as u64) as u32;
            pixels.push(
                image
                    .get(source_x, source_y)
                    .expect("nearest-neighbor source coordinate is in bounds"),
            );
        }
    }

    GrayImageBuffer::new(target_size, pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn returns_clone_when_size_already_matches() {
        let image = GrayImageBuffer::new(
            ImageSize { width: 2, height: 2 },
            vec![1, 2, 3, 4],
        )
        .expect("image");

        let resized = resize_nearest_gray(&image, ImageSize { width: 2, height: 2 })
            .expect("same-size resize");

        assert_eq!(resized, image);
    }

    #[test]
    fn upsizes_with_nearest_neighbor_sampling() {
        let image = GrayImageBuffer::new(
            ImageSize { width: 2, height: 2 },
            vec![10, 20, 30, 40],
        )
        .expect("image");

        let resized = resize_nearest_gray(&image, ImageSize { width: 4, height: 4 })
            .expect("resize");

        assert_eq!(resized.size(), ImageSize { width: 4, height: 4 });
        assert_eq!(resized.pixels(), &[10, 10, 20, 20, 10, 10, 20, 20, 30, 30, 40, 40, 30, 30, 40, 40]);
    }

    #[test]
    fn downsizes_with_nearest_neighbor_sampling() {
        let image = GrayImageBuffer::new(
            ImageSize { width: 4, height: 4 },
            vec![
                1, 2, 3, 4,
                5, 6, 7, 8,
                9, 10, 11, 12,
                13, 14, 15, 16,
            ],
        )
        .expect("image");

        let resized = resize_nearest_gray(&image, ImageSize { width: 2, height: 2 })
            .expect("resize");

        assert_eq!(resized.pixels(), &[1, 3, 9, 11]);
    }
}
```

- [ ] **Step 3: Run tests to verify behavior**

Run:

```bash
rtk cargo test -p omr-engine normalize -- --nocapture
```

Expected: PASS with 3 `normalize` tests.

- [ ] **Step 4: Commit**

```bash
git add crates/omr-engine/src/lib.rs crates/omr-engine/src/normalize.rs
git commit -m "feat: normalize grayscale OMR image size"
```

---

### Task 4: Runtime real-file composition helper

**Files:**
- Modify: `crates/exam-runtime/src/answer_sheet.rs`
- Test: `crates/exam-runtime/src/answer_sheet.rs`

- [ ] **Step 1: Add imports**

Modify the imports at the top of `crates/exam-runtime/src/answer_sheet.rs` to include template I/O, image I/O, normalization, and paths:

```rust
use answer_sheet_engine::aggregate::{aggregate_answers, AggregationBubble, FieldAnswer};
use answer_sheet_engine::layout::expand_template_bubbles;
use answer_sheet_engine::template::AnswerSheetTemplate;
use answer_sheet_engine::template_io::load_template_json_file;
use fusion_core::{FusionResult, ImageArtifact};
use omr_engine::answer_sheet_engine_types;
use omr_engine::image_buffer::GrayImageBuffer;
use omr_engine::image_io::decode_gray_image_file;
use omr_engine::normalize::resize_nearest_gray;
use omr_engine::{OmrEngine, OmrInput, OmrOptions, OmrStatus};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
```

- [ ] **Step 2: Add the file request struct**

Add this struct immediately after `RecognizeAnswerSheetRequest`:

```rust
#[derive(Debug, Clone)]
pub struct RecognizeAnswerSheetFilesRequest {
    pub template_path: PathBuf,
    pub image_path: PathBuf,
    pub options: OmrOptions,
}
```

- [ ] **Step 3: Add the file helper implementation**

Add this function immediately before `recognize_answer_sheet`:

```rust
pub fn recognize_answer_sheet_files(
    request: RecognizeAnswerSheetFilesRequest,
) -> FusionResult<AnswerSheetRecognitionResult> {
    let template = load_template_json_file(&request.template_path)?;
    let raw_image = decode_gray_image_file(&request.image_path)?;
    let normalized_image = resize_nearest_gray(&raw_image, template.page)?;

    recognize_answer_sheet(RecognizeAnswerSheetRequest {
        template,
        normalized_image,
        source_image: Some(ImageArtifact {
            artifact_ref: request.image_path.display().to_string(),
            artifact_type: fusion_core::ImageArtifactType::Source,
        }),
        options: request.options,
    })
}
```

- [ ] **Step 4: Add runtime file helper tests**

Inside the existing `#[cfg(test)] mod tests` in `crates/exam-runtime/src/answer_sheet.rs`, add this helper and test after `sample_template()`:

```rust
    fn write_temp_template_file() -> std::path::PathBuf {
        let template_json = r#"{
          "template_id": "simple-choice-v1",
          "version": "1.0.0",
          "page": { "width": 40, "height": 20 },
          "defaults": {
            "bubble_width": 10.0,
            "bubble_height": 10.0,
            "empty_value": ""
          },
          "field_blocks": [{
            "block_id": "choice_block_1",
            "field_type": "single_choice",
            "field_labels": ["q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 15.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#;
        let mut path = std::env::temp_dir();
        path.push(format!("edufusion-runtime-template-{}.json", std::process::id()));
        std::fs::write(&path, template_json).expect("write template file");
        path
    }

    fn write_temp_png_file() -> std::path::PathBuf {
        let image = image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_fn(40, 20, |x, y| {
            if (5..15).contains(&x) && (5..15).contains(&y) {
                image::Luma([60])
            } else {
                image::Luma([220])
            }
        });
        let mut path = std::env::temp_dir();
        path.push(format!("edufusion-runtime-sheet-{}.png", std::process::id()));
        image.save(&path).expect("write png file");
        path
    }

    #[test]
    fn recognizes_answer_sheet_from_template_and_image_files() {
        let template_path = write_temp_template_file();
        let image_path = write_temp_png_file();

        let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
            template_path: template_path.clone(),
            image_path: image_path.clone(),
            options: OmrOptions {
                review_confidence_threshold: 0.5,
                ..Default::default()
            },
        })
        .expect("recognize files");

        std::fs::remove_file(template_path).expect("remove template file");
        std::fs::remove_file(image_path).expect("remove image file");

        assert_eq!(result.status, AnswerSheetRecognitionStatus::Recognized);
        assert_eq!(result.template_id, "simple-choice-v1");
        assert_eq!(result.answers[0].field_label, "q1");
        assert_eq!(result.answers[0].selected, vec!["A"]);
        assert!(result.source_image.is_some());
    }
```

- [ ] **Step 5: Add the `image` dev dependency required by the test**

Modify `crates/exam-runtime/Cargo.toml` so dependencies are:

```toml
[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine" }
fusion-core = { path = "../fusion-core" }
omr-engine = { path = "../omr-engine" }
serde = { workspace = true }
serde_json = { workspace = true }

[dev-dependencies]
image = { workspace = true }
```

- [ ] **Step 6: Run tests to verify behavior**

Run:

```bash
rtk cargo test -p exam-runtime recognizes_answer_sheet_from_template_and_image_files -- --nocapture
```

Expected: PASS with the new runtime real-file helper test.

- [ ] **Step 7: Commit**

```bash
git add crates/exam-runtime/Cargo.toml crates/exam-runtime/src/answer_sheet.rs Cargo.lock
git commit -m "feat: compose file-based answer sheet recognition"
```

---

### Task 5: Demo fixtures and example command

**Files:**
- Create: `fixtures/answer-sheets/templates/simple-choice.json`
- Create: `fixtures/answer-sheets/images/simple-choice.png`
- Create: `crates/exam-runtime/examples/recognize_answer_sheet.rs`
- Modify: `crates/exam-runtime/Cargo.toml`
- Test: example command through Cargo

- [ ] **Step 1: Create the fixture directories**

Run:

```bash
mkdir -p fixtures/answer-sheets/templates fixtures/answer-sheets/images crates/exam-runtime/examples
```

Expected: command exits 0.

- [ ] **Step 2: Write the template fixture**

Create `fixtures/answer-sheets/templates/simple-choice.json` with this exact content:

```json
{
  "template_id": "simple-choice-v1",
  "version": "1.0.0",
  "page": { "width": 40, "height": 20 },
  "defaults": {
    "bubble_width": 10.0,
    "bubble_height": 10.0,
    "empty_value": ""
  },
  "field_blocks": [
    {
      "block_id": "choice_block_1",
      "field_type": "single_choice",
      "field_labels": ["q1"],
      "bubble_values": ["A", "B"],
      "origin": { "x": 5.0, "y": 5.0 },
      "bubble_gap": { "x": 15.0, "y": 0.0 },
      "label_gap": { "x": 0.0, "y": 20.0 },
      "direction": "horizontal",
      "bubble_size": null
    }
  ],
  "output_columns": ["q1"]
}
```

- [ ] **Step 3: Write the PNG fixture**

Run this command to create `fixtures/answer-sheets/images/simple-choice.png` from a deterministic base64 payload:

```bash
python3 - <<'PY'
from pathlib import Path
import base64
png_base64 = "iVBORw0KGgoAAAANSUhEUgAAACgAAAAUCAAAAADaLSBnAAAAGklEQVR42mO4QyRgGDIKbeBgVOHgUjhMkhkAxq5xH7kLSQMAAAAASUVORK5CYII="
path = Path("fixtures/answer-sheets/images/simple-choice.png")
path.write_bytes(base64.b64decode(png_base64))
print(path)
PY
```

Expected output:

```text
fixtures/answer-sheets/images/simple-choice.png
```

- [ ] **Step 4: Write the example binary**

Create `crates/exam-runtime/examples/recognize_answer_sheet.rs` with this full content:

```rust
use exam_runtime::answer_sheet::{
    recognize_answer_sheet_files, RecognizeAnswerSheetFilesRequest,
};
use omr_engine::OmrOptions;
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    if let Err(error) = run() {
        eprintln!("recognize_answer_sheet failed: {}", error.message());
        process::exit(1);
    }
}

fn run() -> fusion_core::FusionResult<()> {
    let args = parse_args()?;
    let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
        template_path: args.template_path,
        image_path: args.image_path,
        options: OmrOptions::default(),
    })?;
    let json = serde_json::to_string_pretty(&result).map_err(|error| {
        fusion_core::FusionError::recognition_failed(format!(
            "recognition result could not be serialized: {error}"
        ))
    })?;
    println!("{json}");
    Ok(())
}

struct CliArgs {
    template_path: PathBuf,
    image_path: PathBuf,
}

fn parse_args() -> fusion_core::FusionResult<CliArgs> {
    let mut template_path = None;
    let mut image_path = None;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--template" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--template requires a path")
                })?;
                template_path = Some(PathBuf::from(value));
            }
            "--image" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--image requires a path")
                })?;
                image_path = Some(PathBuf::from(value));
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

    let template_path = template_path.ok_or_else(|| {
        fusion_core::FusionError::invalid_input("missing required --template <path>")
    })?;
    let image_path = image_path.ok_or_else(|| {
        fusion_core::FusionError::invalid_input("missing required --image <path>")
    })?;

    Ok(CliArgs {
        template_path,
        image_path,
    })
}

fn print_usage() {
    eprintln!(
        "Usage: cargo run -p exam-runtime --example recognize_answer_sheet -- --template <template.json> --image <sheet.png>"
    );
}
```

- [ ] **Step 5: Run the example against fixtures**

Run:

```bash
rtk cargo run -p exam-runtime --example recognize_answer_sheet -- \
  --template fixtures/answer-sheets/templates/simple-choice.json \
  --image fixtures/answer-sheets/images/simple-choice.png
```

Expected stdout contains all of these JSON fragments:

```text
"status": "recognized"
"template_id": "simple-choice-v1"
"field_label": "q1"
"selected": [
  "A"
]
```

- [ ] **Step 6: Commit**

```bash
git add crates/exam-runtime/Cargo.toml crates/exam-runtime/examples/recognize_answer_sheet.rs fixtures/answer-sheets/templates/simple-choice.json fixtures/answer-sheets/images/simple-choice.png Cargo.lock
git commit -m "feat: add real-file OMR demo example"
```

---

### Task 6: Documentation and final verification

**Files:**
- Create: `docs/30-phases/phase1-5-real-file-omr-demo/demo.md`
- Modify: `docs/README.md`

- [ ] **Step 1: Write the demo document**

Create `docs/30-phases/phase1-5-real-file-omr-demo/demo.md` with this full content:

```markdown
# Phase 1.5 Real-File OMR Demo

Phase 1.5 adds a real-file loop on top of the Phase 1 OMR foundation:

```text
template.json + sheet.png/jpeg -> recognition JSON
```

## Runnable command

From the repository root:

```bash
cargo run -p exam-runtime --example recognize_answer_sheet -- \
  --template fixtures/answer-sheets/templates/simple-choice.json \
  --image fixtures/answer-sheets/images/simple-choice.png
```

Expected output includes:

```json
{
  "status": "recognized",
  "template_id": "simple-choice-v1",
  "answers": [
    {
      "field_label": "q1",
      "selected": ["A"],
      "status": "recognized"
    }
  ]
}
```

The real output also includes confidence, evidence, image artifact references, and warning fields.

## Scope

This demo validates file-based OMR recognition only. It does not implement scoring, answer keys, teacher review workflows, student/class/exam database models, CSV batch processing, directory recursion, file moving side effects, OCR, VLM, LLM, or an HTTP/gRPC service process.

## Pipeline

```text
answer_sheet_engine::template_io::load_template_json_file
  -> omr_engine::image_io::decode_gray_image_file
  -> omr_engine::normalize::resize_nearest_gray
  -> exam_runtime::answer_sheet::recognize_answer_sheet
  -> JSON result
```

## Fixtures

- Template: `fixtures/answer-sheets/templates/simple-choice.json`
- Image: `fixtures/answer-sheets/images/simple-choice.png`

The template has one single-choice field `q1` with values `A` and `B`. The image marks bubble `A` with a dark square and leaves bubble `B` light.
```

- [ ] **Step 2: Link the demo doc from the docs index**

Modify `docs/README.md` under `### 阶段设计` so it includes the Phase 1.5 demo link:

```markdown
- [Phase 1 答题卡识别开发设计方案](30-phases/phase1-answer-sheet-recognition/design.md)
- [Phase 1.5 Real-File OMR Demo](30-phases/phase1-5-real-file-omr-demo/demo.md)
- [Phase 1 Rust Workspace Scaffold Plan](superpowers/plans/2026-07-25-phase1-answer-sheet-scaffold.md)
```

- [ ] **Step 3: Run formatting**

Run:

```bash
rtk cargo fmt --check
```

Expected: PASS.

- [ ] **Step 4: Run workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: PASS. The previous baseline was 33 tests. The new baseline should include the added tests from this plan.

- [ ] **Step 5: Run Cargo metadata validation**

Run:

```bash
rtk cargo metadata --no-deps
```

Expected: PASS and JSON metadata printed.

- [ ] **Step 6: Run the demo command one final time**

Run:

```bash
rtk cargo run -p exam-runtime --example recognize_answer_sheet -- \
  --template fixtures/answer-sheets/templates/simple-choice.json \
  --image fixtures/answer-sheets/images/simple-choice.png
```

Expected stdout contains:

```text
"status": "recognized"
"template_id": "simple-choice-v1"
"field_label": "q1"
"A"
```

- [ ] **Step 7: Run a markdown relative-link check**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re
root = Path('docs')
errors = []
for path in root.rglob('*.md'):
    text = path.read_text(encoding='utf-8')
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        target_path = (path.parent / target.split('#', 1)[0]).resolve()
        if target.split('#', 1)[0] and not target_path.exists():
            errors.append(f'{path}:{match.start()}: missing {target}')
if errors:
    print('\n'.join(errors))
    raise SystemExit(1)
print('markdown_links=ok')
PY
```

Expected output:

```text
markdown_links=ok
```

- [ ] **Step 8: Commit docs and final verification state**

```bash
git add docs/README.md docs/30-phases/phase1-5-real-file-omr-demo/demo.md
git commit -m "docs: document real-file OMR demo"
```

- [ ] **Step 9: Confirm repository state**

Run:

```bash
rtk git status
```

Expected: clean working tree.

---

## 4. Acceptance Criteria

Phase 1.5 is accepted when all of these are true:

1. `load_template_json_str` loads a valid JSON template and rejects malformed JSON.
2. `load_template_json_file` loads a template from disk and validates bubble ROIs through `expand_template_bubbles`.
3. `decode_gray_image_bytes` decodes PNG and JPEG into `GrayImageBuffer`.
4. `decode_gray_image_file` reads image bytes from disk and returns structured errors on failure.
5. `resize_nearest_gray` returns a `GrayImageBuffer` matching the template page size.
6. `recognize_answer_sheet_files` composes file loading, decoding, normalization, and existing runtime recognition.
7. The example command recognizes `fixtures/answer-sheets/images/simple-choice.png` as `q1 = A`.
8. The demo document includes the runnable command and scope exclusions.
9. `cargo fmt --check`, `cargo test --workspace`, `cargo metadata --no-deps`, the example command, and markdown link check all pass.
10. `git status` is clean after coherent commits.

---

## 5. Implementation Notes

1. Keep file helpers pure and small. The example command should be the only new CLI-style code.
2. Do not add a CLI parsing crate. Manual parsing of `--template` and `--image` is enough for this demo.
3. Do not add an HTTP service crate or endpoint in this phase.
4. Do not add OCR-related code to the OMR path.
5. Do not add OpenCV or marker alignment in this phase.
6. If `image::ImageReader` emits a deprecation warning on the local Rust toolchain, use the current path recommended by `image 0.25`; the function body and tests must keep the same public signatures.
7. If JPEG grayscale values vary slightly by encoder, keep the test assertions threshold-based as written instead of checking exact JPEG pixels.
