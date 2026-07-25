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
