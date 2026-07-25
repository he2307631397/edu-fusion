# Phase 1.5 Real-File OMR Demo Design

## Purpose

Phase 1 delivered the foundational answer-sheet OMR pipeline with synthetic normalized-image tests, template expansion, bubble sampling, thresholding, aggregation, runtime composition, API DTOs, SDK builder, and OCR boundary documentation.

Phase 1.5 should turn that foundation into a real-file demo loop:

```text
template.json + sheet.png/jpeg -> structured recognition JSON
```

The goal is not to build a production batch workflow. The goal is to make the existing OMR MVP usable against file inputs, easy to test, and ready for later marker alignment and OCR work.

## Recommended approach

Implement a small, testable real-file path before adding OpenCV or OCR:

1. `answer-sheet-engine` loads and validates `AnswerSheetTemplate` from JSON.
2. `omr-engine` decodes PNG/JPEG into `GrayImageBuffer`.
3. `omr-engine` provides deterministic normalization to the template page size.
4. A CLI or example binary accepts a template path and image path, then emits JSON recognition output.
5. Fixtures provide at least one stable template and one deterministic image for regression tests.

This approach produces an end-to-end user-visible loop while keeping algorithmic risk low.

## Explicit non-goals

Phase 1.5 must not implement:

- scoring or answer keys
- teacher review UI
- school/class/student database models
- CSV append workflow
- directory recursion batch mode
- file moving side effects
- OCR model logic
- VLM/LLM recognition chain
- mandatory OpenCV dependency

## Components

### Template file loading

Add a focused template loading module in `answer-sheet-engine`:

```text
answer-sheet-engine
  template.rs      existing serializable template model
  layout.rs        existing field block expansion
  template_io.rs   new JSON loading and validation helpers
```

Responsibilities:

- parse `AnswerSheetTemplate` from JSON string or file path
- reuse existing layout validation through `expand_template_bubbles`
- return `FusionError` on malformed JSON, invalid ranges, duplicate fields, and out-of-bounds ROIs
- include a small sample template fixture

YAML can be deferred unless there is a strong immediate need. JSON is enough for stable API and CLI fixtures.

### Image decoding and normalization

Extend `omr-engine` with file/image helpers:

```text
omr-engine
  image_buffer.rs  existing grayscale storage
  image_io.rs      new decode PNG/JPEG into GrayImageBuffer
  normalize.rs     new deterministic resize-to-template helper
```

Responsibilities:

- decode common image formats through the existing `image` crate dependency
- convert RGB/RGBA/Luma images to grayscale
- expose pure functions that are easy to unit test
- resize to `ImageSize` when input dimensions differ from the template

Initial normalization should be simple and deterministic. Marker alignment and perspective correction stay as later work because they need real scanned samples and stronger CV dependencies.

### Runtime file request composition

Keep `exam-runtime` as the orchestration boundary.

Add a file-oriented helper that composes existing pieces:

```text
RecognizeAnswerSheetFilesRequest {
  template_path,
  image_path,
  options,
}
```

Flow:

```text
load template JSON
  -> decode image
  -> normalize image to template page size
  -> recognize_answer_sheet(existing runtime function)
  -> serialize result JSON
```

This helper should be usable by CLI/examples but should not own CLI formatting details.

### CLI or example binary

Prefer an example binary first, unless the workspace already has a CLI crate.

Suggested path:

```text
crates/exam-runtime/examples/recognize_answer_sheet.rs
```

Invocation:

```bash
cargo run -p exam-runtime --example recognize_answer_sheet -- \
  --template fixtures/templates/simple-choice.json \
  --image fixtures/images/simple-choice.png
```

Output:

```json
{
  "status": "recognized",
  "template_id": "simple-choice-v1",
  "answers": [
    { "field_label": "q1", "selected": ["A"], "status": "recognized" }
  ]
}
```

A dedicated CLI crate can come later when API/service behavior is stable.

### Fixtures and tests

Add deterministic fixtures under a stable test-data directory:

```text
fixtures/
  answer-sheets/
    templates/simple-choice.json
    images/simple-choice.png
```

Tests should verify:

- valid template JSON loads and expands
- malformed template JSON returns `FusionError`
- image decoding creates expected dimensions and grayscale values
- normalization produces template-sized image
- runtime file helper recognizes the fixture image
- example command can be exercised by an integration test if practical

The image fixture can be generated during test setup if storing binary files is undesirable. A stored small PNG is acceptable if it improves demo usability.

## Data flow

```text
User/demo input
  template path
  image path
      |
      v
answer-sheet-engine::template_io
  AnswerSheetTemplate
      |
      v
omr-engine::image_io
  GrayImageBuffer(raw)
      |
      v
omr-engine::normalize
  GrayImageBuffer(template-sized)
      |
      v
exam-runtime::answer_sheet::recognize_answer_sheet
  AnswerSheetRecognitionResult
      |
      v
JSON output
```

## Error handling

Use existing `FusionResult` and `FusionError`.

Required error cases:

- template file cannot be read
- template JSON cannot be parsed
- template ROIs are invalid
- image file cannot be read
- image format cannot be decoded
- normalization target size is invalid
- recognition fails because ROI sampling is out of bounds

Errors should be structured enough for API/service layers to map later, but Phase 1.5 does not need HTTP error codes.

## Testing strategy

Follow TDD with small commits:

1. Template JSON loading tests first.
2. Image decoding tests second.
3. Normalization tests third.
4. Runtime file helper integration test fourth.
5. Example/CLI smoke test last.

Verification gate:

```bash
cargo fmt --check
cargo test --workspace
cargo metadata --no-deps
```

Also run markdown link checks if docs are updated.

## Success criteria

Phase 1.5 is complete when:

1. A JSON template file can be loaded into `AnswerSheetTemplate`.
2. A PNG/JPEG file can be decoded into `GrayImageBuffer`.
3. The image can be normalized to template page size.
4. A fixture template and fixture image produce a structured JSON recognition result.
5. The demo path is documented with a runnable command.
6. Workspace tests and formatting pass.
7. No excluded business workflow or OCR model logic is introduced.

## Later follow-ups

After Phase 1.5, the best next increments are:

1. Marker alignment and perspective correction behind an optional CV feature.
2. Template authoring utilities and visual debug overlays.
3. OCR Runtime adapter boundary implementation through `franken_ocr`.
4. HTTP/gRPC service process and SDK transport once file-demo behavior is stable.
