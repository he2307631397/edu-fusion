# OMRChecker Template Pt Region Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Align region recognition OMR layout with OMRChecker semantics, treat request regions as pt coordinates, default PDF DPI to 300, and update examples/tests.

**Architecture:** Keep the current `RegionBatchRequest` envelope and `method` dispatch. Extend `OmrLayoutRule` to a normalized OMRChecker-compatible model, convert pt rectangles to px at the region recognition boundary, and keep crop/recognizer internals pixel-based.

**Tech Stack:** Rust, serde, axum integration tests, `omr_engine::GrayImageBuffer`, Cargo tests.

---

## File Map

- Modify `services/vision-service/src/region_api.rs`: OMRChecker-compatible layout types and validation.
- Modify `services/vision-service/src/region_recognition.rs`: pt-to-px conversion before crop.
- Modify `services/vision-service/src/recognizers.rs`: Pixel OMR consumes new layout fields.
- Modify `services/vision-service/src/config.rs`: default `pdf_dpi = 300`.
- Modify `services/vision-service/config/vision-service.toml`: example config default DPI.
- Modify `services/vision-service/examples/region-recognition-request.json`: application-side pt and OMRChecker layout example.
- Modify tests in `services/vision-service/tests/region_http.rs` and unit tests in changed modules.

## Tasks

### Task 1: Default PDF DPI

- [ ] Add a failing test in `services/vision-service/src/config.rs` asserting `ServiceConfig::default().region_recognition.pdf_dpi == 300`.
- [ ] Run `rtk cargo test -p vision-service config::tests::default_region_recognition_pdf_dpi_is_300` and verify it fails with 200 vs 300.
- [ ] Change `RegionRecognitionConfig::default().pdf_dpi` from 200 to 300.
- [ ] Change `services/vision-service/config/vision-service.toml` `pdf_dpi = 300`.
- [ ] Re-run the test and commit.

### Task 2: Pt coordinate conversion

- [ ] Add a failing integration test in `services/vision-service/tests/region_http.rs` that sends `region: {x:0,y:0,width:0.48,height:0.24}` with `pdf_render.dpi = 300` against a 4x2 PNG and expects OCR text `ocr:answer-1:2x1`.
- [ ] Run that test and verify it fails because crop rounds/truncates pt values as pixels.
- [ ] Add helper `region_rect_pt_to_px(rect, dpi)` in `region_recognition.rs` converting each coordinate by `dpi / 72.0`, rounding x/y down and right/bottom up via the existing crop path-compatible rectangle.
- [ ] Use the converted rectangle in `recognize_region` before `crop_gray_region`.
- [ ] Re-run the test and commit.

### Task 3: OMRChecker layout model

- [ ] Add failing serde/validation tests in `region_api.rs` for a layout with `pageDimensions`, `bubbleDimensions`, `fieldBlocks`, `fieldType`, `fieldLabels`, `bubbleValues`, `origin`, `bubblesGap`, `labelsGap`, `direction`, and `outputColumns`.
- [ ] Run the tests and verify deserialization fails on unknown fields.
- [ ] Replace simplified `OmrLayoutRule` fields with OMRChecker-compatible fields plus serde aliases for legacy fields where cheap.
- [ ] Add types `PageDimensions`, `OmrFieldBlock`, `OmrFieldType`, `OmrPoint`, `OmrGap`, `OmrBubbleDimensions`, `OmrDirection`.
- [ ] Validate non-empty `fieldBlocks`, `fieldLabels`, and `bubbleValues`, and positive bubble dimensions.
- [ ] Re-run tests and commit.

### Task 4: Pixel OMR new layout consumption

- [ ] Add a failing unit test in `recognizers.rs` that builds an OMRChecker-style single-block layout and expects the darkest horizontal option to be selected.
- [ ] Run and verify failure due to old `options/orientation` use.
- [ ] Update `PixelOmrRecognizer` to read the first supported field block, use `bubbleValues` as answers, and `direction` for bands.
- [ ] Keep blank/contrast behavior unchanged.
- [ ] Re-run tests and commit.

### Task 5: Example request

- [ ] Replace `services/vision-service/examples/region-recognition-request.json` with an application-side example using pt coordinates and OMRChecker-style `layout`.
- [ ] Add a test that parses the example as `RegionBatchRequest` and validates it.
- [ ] Run the example parsing test and commit.

### Task 6: Full verification

- [ ] Run `rtk cargo fmt`.
- [ ] Run `rtk cargo test -p vision-service`.
- [ ] Run `rtk git status --short` and inspect diff.
- [ ] Commit final cleanup if needed.
