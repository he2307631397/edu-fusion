# Vision Service PDF Region Recognition Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Make `vision-service` accept PDF answer-sheet sources from COS, render them to gray images, crop regions, and run production-shaped OMR/OCR adapters.

**Architecture:** Reuse `omr-engine` PDF rendering to normalize all source inputs into `GrayImageBuffer` before cropping. Keep existing crop archival and response schema. Replace disabled production recognizers with adapters that execute OMR from pixels and OCR through `ocr-runtime` or return explicit model/runtime errors.

**Tech Stack:** Rust, Axum, Tokio, `omr-engine` with `pdf` feature, `ocr-runtime`, PDFium via `pdfium-bundled`, Cargo tests.

---

## File Structure

- Modify `services/vision-service/Cargo.toml`: enable `omr-engine/pdf` for the service.
- Modify `services/vision-service/src/config.rs`: add PDF page and DPI settings under `[region_recognition]`.
- Modify `services/vision-service/src/region_image.rs`: add `DecodedSourceImage` and PDF-aware decoding.
- Modify `services/vision-service/src/region_recognition.rs`: consume decoded source metadata and keep region processing unchanged after decoding.
- Create `services/vision-service/src/recognizers.rs`: production OMR and OCR adapter implementations.
- Modify `services/vision-service/src/server/mod.rs`: wire configured recognizers instead of disabled recognizers.
- Modify `services/vision-service/src/lib.rs`: export recognizers module.
- Update tests in `services/vision-service/tests/region_image.rs`, `region_recognition.rs`, `region_http.rs`, `config_file.rs`.

## Task 1: Add PDF decoding configuration and dependency

**Files:**
- Modify: `services/vision-service/Cargo.toml`
- Modify: `services/vision-service/src/config.rs`
- Test: `services/vision-service/tests/config_file.rs`

- [ ] **Step 1: Write config test for PDF defaults and overrides**

Add tests to `services/vision-service/tests/config_file.rs`:

```rust
#[test]
fn region_recognition_pdf_defaults_are_set() {
    let config = vision_service::config::ServiceConfig::from_args_and_env(
        ["vision-service"],
        |_| None,
    )
    .expect("default config");

    assert_eq!(config.region_recognition.pdf_page_number, 1);
    assert_eq!(config.region_recognition.pdf_dpi, 200);
}

#[test]
fn config_file_overrides_region_recognition_pdf_render_options() {
    let file = tempfile::NamedTempFile::new().expect("temp config");
    std::fs::write(
        file.path(),
        r#"
[region_recognition]
enabled = false
pdf_page_number = 2
pdf_dpi = 300
"#,
    )
    .expect("write config");

    let config = vision_service::config::ServiceConfig::from_args_and_env(
        [
            "vision-service".to_string(),
            "--config".to_string(),
            file.path().display().to_string(),
        ],
        |_| None,
    )
    .expect("config parses");

    assert_eq!(config.region_recognition.pdf_page_number, 2);
    assert_eq!(config.region_recognition.pdf_dpi, 300);
}
```

- [ ] **Step 2: Run config tests and verify failure**

Run: `rtk cargo test -p vision-service --test config_file pdf`

Expected: FAIL because `pdf_page_number` and `pdf_dpi` fields do not exist.

- [ ] **Step 3: Enable PDF feature and add config fields**

In `services/vision-service/Cargo.toml`, change the `omr-engine` dependency to:

```toml
omr-engine = { path = "../../crates/omr-engine", features = ["pdf"] }
```

In `services/vision-service/src/config.rs`, add fields to `RegionRecognitionConfig`:

```rust
pub pdf_page_number: u16,
pub pdf_dpi: u16,
```

Set defaults in `impl Default for RegionRecognitionConfig`:

```rust
pdf_page_number: 1,
pdf_dpi: 200,
```

Add validation inside `if self.region_recognition.enabled { ... }` and also validate regardless of enabled state if preferred for config consistency:

```rust
if self.region_recognition.pdf_page_number == 0 {
    return Err(ConfigError::Validation(
        "region_recognition.pdf_page_number must be greater than zero".to_string(),
    ));
}
if self.region_recognition.pdf_dpi == 0 {
    return Err(ConfigError::Validation(
        "region_recognition.pdf_dpi must be greater than zero".to_string(),
    ));
}
```

Extend `FileRegionRecognitionConfig`:

```rust
pdf_page_number: Option<u16>,
pdf_dpi: Option<u16>,
```

Apply overrides in `FileRegionRecognitionConfig::apply_to`:

```rust
if let Some(value) = self.pdf_page_number {
    config.pdf_page_number = value;
}
if let Some(value) = self.pdf_dpi {
    config.pdf_dpi = value;
}
```

- [ ] **Step 4: Run config tests and verify pass**

Run: `rtk cargo test -p vision-service --test config_file pdf`

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
rtk git add services/vision-service/Cargo.toml services/vision-service/src/config.rs services/vision-service/tests/config_file.rs
rtk git commit -m "feat: configure pdf rendering for region recognition"
```

## Task 2: Add PDF-aware source decoding

**Files:**
- Modify: `services/vision-service/src/region_image.rs`
- Test: `services/vision-service/tests/region_image.rs`

- [ ] **Step 1: Write source kind and invalid PDF tests**

Add tests to `services/vision-service/tests/region_image.rs`:

```rust
use omr_engine::pdf_render::PdfRenderOptions;
use vision_service::region_image::{decode_source_image, SourceImageKind};

#[test]
fn decode_source_image_reports_pdf_error_for_invalid_pdf_header_bytes() {
    let error = decode_source_image(b"%PDF-1.7\nnot a valid pdf", PdfRenderOptions::default())
        .expect_err("invalid pdf should fail through pdf renderer");

    assert_eq!(error.kind(), &fusion_core::FusionErrorKind::ImageDecode);
    assert!(error.message().contains("PDF bytes could not be loaded"));
}

#[test]
fn decode_source_image_keeps_png_as_image_source() {
    let bytes = tiny_png_bytes();
    let decoded = decode_source_image(&bytes, PdfRenderOptions::default()).expect("png decodes");

    assert_eq!(decoded.kind, SourceImageKind::Image);
    assert_eq!(decoded.image.size().width, 2);
    assert_eq!(decoded.image.size().height, 2);
}
```

If `tiny_png_bytes` does not exist in the test file, add a helper that encodes a 2x2 gray image using `image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_raw(...).write_to(...)`.

- [ ] **Step 2: Run region image tests and verify failure**

Run: `rtk cargo test -p vision-service --test region_image decode_source_image`

Expected: FAIL because `decode_source_image` does not accept `PdfRenderOptions` and does not return source metadata.

- [ ] **Step 3: Implement PDF-aware decoding**

In `services/vision-service/src/region_image.rs`, replace the existing `decode_source_image` with:

```rust
use omr_engine::pdf_render::{render_pdf_page_bytes, PdfRenderMetadata, PdfRenderOptions};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceImageKind {
    Image,
    Pdf,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DecodedSourceImage {
    pub image: GrayImageBuffer,
    pub kind: SourceImageKind,
    pub pdf_metadata: Option<PdfRenderMetadata>,
}

pub fn decode_source_image(
    bytes: &[u8],
    pdf_options: PdfRenderOptions,
) -> FusionResult<DecodedSourceImage> {
    if bytes.starts_with(b"%PDF-") {
        let rendered = render_pdf_page_bytes(bytes, pdf_options)?;
        return Ok(DecodedSourceImage {
            image: rendered.image,
            kind: SourceImageKind::Pdf,
            pdf_metadata: Some(rendered.metadata),
        });
    }

    Ok(DecodedSourceImage {
        image: decode_gray_image_bytes(bytes)?,
        kind: SourceImageKind::Image,
        pdf_metadata: None,
    })
}
```

Keep `crop_gray_region` and `encode_gray_png_bytes` unchanged.

- [ ] **Step 4: Run region image tests and verify pass**

Run: `rtk cargo test -p vision-service --test region_image decode_source_image`

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
rtk git add services/vision-service/src/region_image.rs services/vision-service/tests/region_image.rs
rtk git commit -m "feat: decode pdf sources for region recognition"
```

## Task 3: Thread PDF render options through region recognition

**Files:**
- Modify: `services/vision-service/src/region_recognition.rs`
- Modify: `services/vision-service/src/server/mod.rs`
- Test: `services/vision-service/tests/region_recognition.rs`

- [ ] **Step 1: Write test proving PDF decode option is used**

Add a test in `services/vision-service/tests/region_recognition.rs` that constructs `RegionRecognitionOptions { pdf_render: PdfRenderOptions { page_number: 0, dpi: 200 }, .. }` and a store returning PDF-header bytes. The service should fail validation with a PDF page number error at sheet level. Use existing fake store and fake recognizers in that file.

Expected assertion shape:

```rust
assert_eq!(response.sheets[0].status, SheetStatus::Failed);
let error = response.sheets[0].error.as_ref().expect("sheet error");
assert_eq!(error.code, "image_decode_failed");
assert!(error.message.contains("page_number"));
```

- [ ] **Step 2: Run region recognition test and verify failure**

Run: `rtk cargo test -p vision-service --test region_recognition pdf`

Expected: FAIL because options do not contain PDF render settings and source decoding call signature changed.

- [ ] **Step 3: Add PDF options to recognition options**

In `services/vision-service/src/region_recognition.rs`, import `PdfRenderOptions` and add to `RegionRecognitionOptions`:

```rust
pub pdf_render: PdfRenderOptions,
```

Default:

```rust
pdf_render: PdfRenderOptions::default(),
```

Update decode call:

```rust
let decoded = match decode_source_image(&bytes, self.options.pdf_render) { ... };
let image = decoded.image;
```

Preserve existing error code `image_decode_failed`.

In `services/vision-service/src/server/mod.rs`, set this in `region_recognition_options_from_config`:

```rust
pdf_render: omr_engine::pdf_render::PdfRenderOptions {
    page_number: config.pdf_page_number,
    dpi: config.pdf_dpi,
},
```

- [ ] **Step 4: Run region recognition tests and verify pass**

Run: `rtk cargo test -p vision-service --test region_recognition pdf`

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
rtk git add services/vision-service/src/region_recognition.rs services/vision-service/src/server/mod.rs services/vision-service/tests/region_recognition.rs
rtk git commit -m "feat: render pdf sources in region recognition"
```

## Task 4: Implement production-shaped OMR/OCR recognizers

**Files:**
- Create: `services/vision-service/src/recognizers.rs`
- Modify: `services/vision-service/src/lib.rs`
- Modify: `services/vision-service/src/server/mod.rs`
- Test: add unit tests in `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Write recognizer tests**

Create `services/vision-service/src/recognizers.rs` with tests first under `#[cfg(test)]` if the file does not exist. Test OMR with a simple 40x10 crop with four option cells where the first cell is dark and the rest are light. Assert selected option `A`. Test OCR adapter with `NoopOcrBackend` or explicit unavailable backend, asserting the error mentions OCR backend/model unavailability.

- [ ] **Step 2: Run recognizer tests and verify failure**

Run: `rtk cargo test -p vision-service recognizers`

Expected: FAIL because recognizer types are not implemented or not exported.

- [ ] **Step 3: Implement recognizers**

Implement these public structs in `services/vision-service/src/recognizers.rs`:

```rust
#[derive(Clone, Default)]
pub struct PixelOmrRecognizer;

#[derive(Clone, Default)]
pub struct RuntimeOcrRecognizer;
```

For `PixelOmrRecognizer`, implement `RegionOmrRecognizer` by dividing the crop into option bands from `OmrLayoutRule.options`, measuring mean gray for each band, selecting the darkest band when below an auto threshold, and returning `OmrRecognitionOutput` with selected values and confidence. Use existing response structs from `region_recognition.rs`.

For `RuntimeOcrRecognizer`, implement `RegionOcrRecognizer` by constructing an `ocr_runtime::OcrRequest` for the crop. If no real backend is configured in this codebase path, return:

```rust
Err("OCR runtime backend is not configured; provide Franken OCR model configuration or enable a production OCR backend".to_string())
```

This is still an improvement over disabled-router errors and leaves a clear runtime integration point.

Export module in `services/vision-service/src/lib.rs`:

```rust
pub mod recognizers;
```

- [ ] **Step 4: Wire server to recognizers**

In `services/vision-service/src/server/mod.rs`, replace `DisabledRegionOcrRecognizer` and `DisabledRegionOmrRecognizer` in configured service return types and construction with `RuntimeOcrRecognizer` and `PixelOmrRecognizer`. Keep disabled recognizers only for the default no-config router if tests rely on them, or remove them if unused.

- [ ] **Step 5: Run recognizer tests and verify pass**

Run: `rtk cargo test -p vision-service recognizers`

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```bash
rtk git add services/vision-service/src/recognizers.rs services/vision-service/src/lib.rs services/vision-service/src/server/mod.rs
rtk git commit -m "feat: add region omr and ocr recognizer adapters"
```

## Task 5: HTTP integration tests and formal verification

**Files:**
- Modify: `services/vision-service/tests/region_http.rs`
- Possibly modify: `services/vision-service/examples/region-recognition-request.json` only if adding non-breaking optional fields is required.

- [ ] **Step 1: Add HTTP integration test for PDF source reaching regions**

In `services/vision-service/tests/region_http.rs`, add a test using injected service with fake store returning valid image bytes for existing path and PDF-header invalid bytes for error path. If creating a valid PDF fixture is feasible, use `omr-engine` PDF rendering test fixture. Assert the route returns region-level entries when decoding succeeds and sheet-level PDF-specific decode error when invalid PDF bytes are supplied.

- [ ] **Step 2: Run HTTP test and verify failure or pass depending on prior wiring**

Run: `rtk cargo test -p vision-service --test region_http pdf`

Expected before final wiring: FAIL if route does not pass PDF options correctly. Expected after final wiring: PASS.

- [ ] **Step 3: Run focused service tests**

Run:

```bash
rtk cargo test -p vision-service --test config_file
rtk cargo test -p vision-service --test region_image
rtk cargo test -p vision-service --test region_recognition
rtk cargo test -p vision-service --test region_http
```

Expected: all PASS.

- [ ] **Step 4: Run full vision-service test suite**

Run: `rtk cargo test -p vision-service`

Expected: all PASS.

- [ ] **Step 5: Formal COS-backed HTTP verification**

Run service with `.env` sourced and config using `region_recognition.enabled = true`, `cos.enabled = true`, no malformed `domain`, `pdf_page_number = 1`, `pdf_dpi = 200`. POST `services/vision-service/examples/region-recognition-request.json` to `/v1/answer-sheet-regions:recognize`.

Record:

- HTTP code.
- Request status.
- Per-sheet status.
- Count of OCR and OMR regions.
- Count of succeeded and failed regions.
- First OCR and OMR error or output.

- [ ] **Step 6: Commit final test changes**

Run:

```bash
rtk git add services/vision-service/tests/region_http.rs
rtk git commit -m "test: cover pdf region recognition route"
```

## Self-review

- Spec coverage: PDF decode, configuration, OMR/OCR adapters, error handling, and formal verification are covered.
- Placeholder scan: no TBD/TODO placeholders remain.
- Type consistency: plan consistently uses `PdfRenderOptions`, `RegionRecognitionOptions::pdf_render`, and existing `RegionOcrRecognizer`/`RegionOmrRecognizer` traits.
