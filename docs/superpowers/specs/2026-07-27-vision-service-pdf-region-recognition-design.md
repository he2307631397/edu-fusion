# Vision Service PDF Region Recognition Design

## Goal

Enable `vision-service` region recognition to accept original answer-sheet PDFs from COS and continue through region cropping, crop archival, OMR, and OCR. The current request file uses PDF `oss_key` values, so the service must treat PDF as a source container and render the target page into a gray image before applying existing region coordinates.

## Root cause

The HTTP request and COS credentials reach the service successfully. Region recognition downloads the object bytes, then calls `decode_source_image`, which only decodes image formats through `omr-engine::image_io::decode_gray_image_bytes`. PDF bytes fail with `image_decode_failed`. After that is fixed, production routing would still use disabled OCR/OMR recognizers, so region-level recognition would fail with recognizer-not-configured errors.

## Chosen approach

Render PDF pages to gray raster images, then reuse the existing image crop and recognition pipeline.

This is preferred over direct PDF recognition because OMR depends on pixel intensity inside bubble regions, and scanned answer-sheet PDFs usually contain page images rather than useful text objects. OCR also benefits from consistent cropped image input. The project already has `omr-engine::pdf_render`, which provides PDFium-backed rendering to `GrayImageBuffer`, so this approach keeps one image-based path for PDF, PNG, and JPEG.

## Alternatives considered

1. Directly parse PDF text and vector contents. This is not suitable for OMR and will not work for scanned PDFs.
2. Pre-convert PDFs outside `vision-service`. This avoids code changes but makes the API harder to use and duplicates storage artifacts.
3. In-service PDF rendering to raster image. This is the selected option because it matches OMR/OCR input needs and preserves the current request shape.

## Architecture

### Source decoding

Add a source-image decoding boundary in `vision-service/src/region_image.rs`:

- If bytes start with `%PDF-`, render a configured PDF page using `omr-engine::pdf_render::render_pdf_page_bytes`.
- Otherwise, keep the existing image decoder.
- Return a structure containing the gray image and optional source metadata, including source kind, PDF page number, DPI, page count, and rendered size.

### Configuration

Extend `RegionRecognitionConfig` with PDF rendering options:

- `pdf_page_number`, default `1`.
- `pdf_dpi`, default `200`.

These defaults match existing PDF utilities and support the current single-page answer-sheet request. Future multi-page support can add per-sheet or per-request source options without changing the image pipeline.

### Recognition implementations

Replace disabled production recognizers with configured adapters:

- OMR adapter: use existing `omr-engine` image/bubble primitives to evaluate bubbles inside the cropped region according to `OmrLayoutRule`.
- OCR adapter: bridge cropped `GrayImageBuffer` into `ocr-runtime` using the configured backend. If a real OCR model is unavailable, return an explicit configuration/runtime error. Do not silently return disabled-router errors.

If full real OCR model integration is unavailable in the current environment, the service should still expose a production-shaped adapter and tests should assert the explicit error. The formal COS request can then show whether OMR succeeds and whether OCR is blocked by model availability rather than PDF decoding.

### Data flow

1. HTTP receives `RegionBatchRequest`.
2. For each sheet, COS downloads `oss_key` bytes.
3. Source decoder converts PDF or image bytes into a `GrayImageBuffer`.
4. Each configured region is cropped from the gray source image.
5. Crop PNG is archived to COS using the existing archive key.
6. OMR/OCR adapter recognizes the crop.
7. Response reports sheet and region status with method-specific outputs or precise errors.

## Error handling

- Invalid PDF bytes: `image_decode_failed` with PDF-specific message.
- PDF page out of range: invalid input message including requested page and page count.
- PDFium unavailable: unsupported/configuration-style message surfaced in sheet error.
- Region outside rendered page bounds: existing `invalid_region_crop` path.
- OCR model unavailable: `ocr_failed` with explicit model/configuration detail.
- OMR layout invalid: existing `invalid_omr_rule` path.

## Testing

Add or update tests for:

1. PDF bytes are routed through PDF rendering rather than image decode.
2. Non-PDF images still decode as before.
3. Region recognition with PDF source reaches region-level processing with injected fake recognizers.
4. HTTP route returns region-level results for PDF input with injected services.
5. Config parsing covers PDF page and DPI defaults/overrides.
6. Formal manual verification reruns `examples/region-recognition-request.json` against COS-backed service and records status counts for OMR and OCR.

## Acceptance criteria

- The supplied request no longer fails at sheet-level `image_decode_failed` for PDF objects.
- Cropped region PNGs are produced and uploaded for reachable regions.
- OMR regions use a real pixel-based adapter, not the disabled recognizer.
- OCR regions use the configured OCR runtime path or return an explicit model availability error.
- Existing image input behavior remains compatible.
- Relevant Rust tests pass, and the formal HTTP request output is summarized with HTTP code, request status, per-sheet status, and OMR/OCR result counts.
