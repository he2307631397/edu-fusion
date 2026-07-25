# Phase 1.7 Real Fixture and OpenCV Validation Demo

Phase 1.7 turns the supplied real answer-sheet PDFs into deterministic development fixtures while keeping the runtime OMR boundary unchanged:

```text
application-owned template coordinates + rendered PNG/JPEG page -> recognition JSON
```

OpenCV and PDF rendering are fixture-generation and validation aids only. They are not part of the default production recognition path.

## Fixture layout

Real-sample fixtures live under `fixtures/answer-sheets/real-samples/`:

```text
source/       source PDF mapping notes
rendered/     committed grayscale PNG pages rendered at 200 DPI
layout/       optional OpenCV candidate reports
reports/      optional candidate extraction summaries
templates/    app-owned region JSON and confirmed runtime template JSON
overlays/     deterministic visual overlays from confirmed coordinates
expected/     stable recognition JSON baselines for filled samples
```

The confirmed runtime template is `templates/real-answer-sheet-template.json`. It is derived from the Task 8 app-confirmed coordinates, not from unreliable full-grid OpenCV detection.

## Default real PNG regression gate

Run the default regression test without optional features:

```bash
cargo test -p exam-runtime --test real_answer_sheet_fixture
```

The test recognizes both committed filled PNG samples:

- `rendered/answer-sheet-filled-1-page1-200dpi.png`
- `rendered/answer-sheet-filled-2-page1-200dpi.png`

It compares the stable projection of the recognition result against:

- `expected/answer-sheet-filled-1.expected.json`
- `expected/answer-sheet-filled-2.expected.json`

The stable projection intentionally contains only `status`, `template_id`, `answers`, and `warnings`. Image artifact references are omitted so the fixture remains portable across checkout paths.

## Regenerating expected JSON

Use the writer example when the OMR algorithm or confirmed template coordinates intentionally change. The canonical regeneration commands live in the fixture README: [expected/README.md](../../../fixtures/answer-sheets/real-samples/expected/README.md).

After regeneration, review the JSON diff as a recognition behavior change. The current real samples are expected to require review because these fixtures preserve real scanning/printing artifacts and partial ambiguity.

## Optional development fixture gates

These commands exercise heavier fixture-generation tools and may require local system dependencies:

```bash
cargo test -p omr-engine --features pdf
cargo test -p exam-runtime --features pdf
cargo check -p exam-runtime --features pdf --example recognize_answer_sheet_pdf
cargo check -p omr-engine --features opencv --example detect_answer_sheet_template
cargo check -p answer-sheet-engine --example generate_real_sample_overlays
```

Use the overlay writer to refresh documentation overlays after app-owned coordinates change:

```bash
cargo run -p answer-sheet-engine --example generate_real_sample_overlays -- \
  fixtures/answer-sheets/real-samples
```

## Production boundary

Production OMR recognition continues to accept PNG/JPEG images and application-owned template coordinates. It does not ingest PDFs, run OpenCV to define templates, call OCR/VLM/LLM models, score exams, move files, perform batch imports, or add teacher/student business workflows.

The optional PDF and OpenCV paths exist to prepare and inspect fixtures. Confirmed template coordinates remain an application responsibility. Keep the dependency direction one-way: `answer-sheet-engine` may use `omr-engine`, but `omr-engine` must not depend on `answer-sheet-engine`.
