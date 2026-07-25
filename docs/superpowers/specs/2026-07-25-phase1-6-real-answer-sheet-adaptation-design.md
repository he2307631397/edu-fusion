# Phase 1.6 Real Answer-Sheet Adaptation Design

## Purpose

Phase 1.5 proved the file-based OMR path:

```text
template.json + sheet.png/jpeg -> recognition JSON
```

Phase 1.6 should adapt that path to real answer-sheet samples while preserving the production boundary the application layer will use. In normal business integration, the application layer provides template coordinates and page images. During development, EduFusion should also provide a constrained built-in PDF rendering path so we can verify the complete sample flow directly from the supplied PDFs.

The phase goal is:

```text
application coordinates + real PDF/sample image -> rendered page image -> normalized OMR -> recognition JSON + diagnostics
```

This is not a production PDF batch service. It is a development and fixture-preparation capability that lets the project validate whether real answer-sheet recognition is feasible before later preprocessing, alignment, OCR, or service layers are added.

## Confirmed scope decisions

1. Template coordinates are supplied by the application layer or by fixture authors. EduFusion will not build a coordinate annotation tool in Phase 1.6.
2. The existing template coordinate model remains the default: coordinates are normalized to `template.page`, and runtime normalization resizes the input page image to that template page size before recognition.
3. PDF support is added for development verification and fixture generation. The main OMR runtime still recognizes images through the existing image path.
4. The provided real sample PDFs under `docs/answersheet/` are source assets, not a business import workflow.

## Explicit non-goals

Phase 1.6 must not implement:

- scoring or answer keys
- teacher review UI or review workflow
- school, class, student, or exam database models
- CSV batch workflows
- directory recursion
- file moving side effects
- OCR model logic
- VLM or LLM recognition chain
- coordinate annotation UI
- production PDF ingestion service
- perspective correction or marker alignment beyond simple rendering and deterministic image normalization

## Recommended architecture

Add a small PDF rendering capability below the runtime, then compose it from `exam-runtime` examples and tests.

```text
PDF page bytes/path
  -> omr-engine::pdf_render
  -> GrayImageBuffer or PNG fixture
  -> omr-engine::normalize::resize_nearest_gray
  -> exam-runtime::answer_sheet::recognize_answer_sheet
  -> AnswerSheetRecognitionResult JSON
```

The PDF renderer should be isolated so its dependency weight and platform behavior do not leak into the core OMR algorithm. The first implementation should be feature-gated if practical, for example behind a `pdf` feature on `omr-engine` and `exam-runtime`.

## Component design

### PDF rendering module

Suggested location:

```text
crates/omr-engine/src/pdf_render.rs
```

Responsibilities:

- render a single page from a PDF file path or bytes
- accept an explicit 1-based page number
- accept a target DPI or scale option for repeatable fixture generation
- return `GrayImageBuffer` plus source metadata such as page index, rendered width, rendered height, and DPI
- convert rendered RGB/RGBA data to grayscale through the same grayscale rules used by image decoding where possible
- return structured `FusionError` on unsupported PDF, invalid page number, missing renderer backend, or render failure

The initial renderer backend should prefer a Rust crate that embeds or wraps a real PDF engine. `pdfium-render` is a strong candidate because it uses PDFium, is maintained for Rust use, and should render real scanned/form PDFs more reliably than trying to parse PDF primitives manually. The implementation plan should spike the dependency before committing to it, because PDFium distribution details can vary across platforms.

### Runtime composition helper

Suggested location:

```text
crates/exam-runtime/src/answer_sheet.rs
```

Add a development-oriented request alongside the Phase 1.5 image-file request:

```text
RecognizeAnswerSheetPdfRequest {
  template_path,
  pdf_path,
  page_number,
  dpi,
  options,
}
```

Flow:

```text
load template JSON
  -> render requested PDF page to grayscale image
  -> normalize rendered image to template.page
  -> recognize_answer_sheet(existing runtime function)
  -> return structured result
```

This helper should not perform batch traversal, mutate files, or infer templates. It only composes one template, one PDF, and one page.

### Example command

Add an example binary rather than a full CLI crate:

```text
crates/exam-runtime/examples/recognize_answer_sheet_pdf.rs
```

Example usage:

```bash
cargo run -p exam-runtime --features pdf --example recognize_answer_sheet_pdf -- \
  --template fixtures/answer-sheets/templates/real-sample.json \
  --pdf docs/answersheet/sample-filled.pdf \
  --page 1 \
  --dpi 200
```

Expected output should be JSON with the same top-level recognition shape as Phase 1.5, plus page-render metadata and warnings if the page dimensions or sample confidence suggest template mismatch.

### Fixture preparation path

Phase 1.6 should support both direct PDF recognition and fixture generation for stable regression tests.

Recommended fixture layout:

```text
fixtures/answer-sheets/
  real-samples/
    templates/<sample-template>.json
    rendered/<sample-name>-page1-200dpi.png
    expected/<sample-name>-page1.expected.json
```

The rendered PNG can be generated by the PDF renderer and committed only if it is small enough and improves test determinism. Tests should prefer the committed PNG for default workspace runs, because PDF rendering dependencies may be heavier and slower. A PDF-enabled test or example can validate the full PDF flow when the `pdf` feature is enabled.

### Diagnostics

Real sample adaptation needs diagnostic information to tell whether failures come from bad coordinates, rendering resolution, thresholding, or real-sheet variation.

Phase 1.6 should add minimal structured diagnostics, not visual annotation tooling:

- rendered page width and height
- render DPI
- template page width and height
- normalization scale factors
- per-bubble sampled dark ratio or threshold evidence if already available in existing evidence
- warnings for very low confidence, ambiguous selections, or ROI coordinates near/outside image bounds

If visual debug overlays are needed, defer them to a later phase after the real PDF path proves useful.

## Dependency strategy

Use feature-gating to protect default builds:

```text
omr-engine = default OMR + image helpers
omr-engine/pdf = PDF rendering backend
exam-runtime/pdf = enables omr-engine/pdf and PDF runtime helper/example
```

Default verification should continue to pass without the PDF feature. PDF-specific verification should run separately:

```bash
cargo test --workspace
cargo test -p omr-engine --features pdf
cargo test -p exam-runtime --features pdf
```

If the chosen Rust PDF backend requires a native dynamic library that is unavailable in CI or local development, the implementation should fail clearly with installation guidance. It should not silently skip direct PDF rendering in examples. Unit tests that need the backend can be marked feature-gated and use small embedded or fixture PDFs.

## Data flow

```text
Developer/test input
  template path
  PDF path
  page number
  DPI
      |
      v
answer_sheet_engine::template_io
  AnswerSheetTemplate
      |
      v
omr_engine::pdf_render
  GrayImageBuffer(rendered)
  PdfRenderMetadata
      |
      v
omr_engine::normalize
  GrayImageBuffer(template-sized)
  NormalizationMetadata
      |
      v
exam_runtime::answer_sheet::recognize_answer_sheet
  AnswerSheetRecognitionResult
      |
      v
JSON output with recognition + diagnostics
```

## Error handling

Use existing `FusionResult` and `FusionError`.

Required error cases:

- template file cannot be read
- template JSON cannot be parsed
- template coordinates are invalid
- PDF file cannot be read
- PDF renderer backend cannot initialize
- PDF page number is zero or out of range
- PDF page cannot be rendered
- rendered image dimensions are invalid
- normalization target size is invalid
- recognition fails because ROI sampling is out of bounds

Errors should include enough context for examples and future service layers to explain the failing input without dumping binary data or moving files.

## Testing strategy

Follow TDD with small commits:

1. Add PDF renderer API tests around invalid page numbers and missing/unreadable files.
2. Add a tiny PDF fixture render test under the `pdf` feature.
3. Add grayscale conversion or metadata tests for rendered output.
4. Add runtime PDF request composition tests that use a tiny deterministic fixture.
5. Add real-sample fixture tests once the provided answer-sheet PDF page is rendered and a coordinate template is available.
6. Add an example smoke test or documented command for the real PDF flow.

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
cargo run -p exam-runtime --features pdf --example recognize_answer_sheet_pdf -- \
  --template <real-template.json> \
  --pdf <real-filled-sample.pdf> \
  --page 1 \
  --dpi 200
```

Run markdown link checks when docs are updated.

## Success criteria

Phase 1.6 is complete when:

1. A PDF page can be rendered to a deterministic grayscale image through Rust code under a PDF feature.
2. A single PDF page can be recognized through `template.json + pdf + page` without manual external conversion.
3. The normal `template.json + png/jpeg` Phase 1.5 flow still works unchanged.
4. The real sample flow is documented with a runnable command.
5. Tests cover PDF renderer errors, PDF rendering success, and runtime composition.
6. Default workspace tests pass without requiring PDF support.
7. PDF-feature tests pass in an environment with the selected backend available.
8. No excluded business, OCR, annotation, or batch workflow is introduced.

## Later follow-ups

After Phase 1.6, the best next increments are:

1. Phase 1.7 preprocessing for threshold robustness, noise cleanup, and optional alignment primitives.
2. Phase 1.8 template schema/tooling for application-provided coordinates and schema validation ergonomics.
3. Visual ROI debug overlays if diagnostics show coordinate mismatch is common.
4. OCR adapter implementation through the existing `franken_ocr` boundary, outside the OMR main chain.
