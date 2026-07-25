# Phase 1.7 Real Answer-Sheet Fixture and OpenCV Validation Design

## 1. Purpose

Phase 1.7 creates a stable real-sample compatibility verification baseline for EduFusion answer-sheet OMR. It commits the supplied real PDF answer-sheet assets, derives rendered image fixtures, uses OpenCV only as a development-time coordinate extraction aid, and records complete template and expected recognition outputs for regression testing.

The goal is to verify that EduFusion can recognize a full real answer-sheet layout end to end while preserving the production integration boundary:

```text
production path:
application-owned template coordinates + PNG/JPEG image -> exam-runtime -> recognition JSON

development verification path:
sample PDF -> rendered PNG -> OpenCV candidate extraction -> template draft + debug overlay -> human-confirmed template -> recognition JSON baseline
```

OpenCV in this phase is a compatibility and fixture-preparation tool. It does not become the default OMR recognition path, does not replace application-owned coordinates, and does not create a production PDF ingestion or automatic template-management service.

## 2. Confirmed Decisions

1. The three PDFs under `docs/answersheet/` are public sample assets and should be committed to the repository.
2. Phase 1.7 should target a full real answer-sheet template, not only a minimal subset of bubbles.
3. OpenCV may be introduced for development-only coordinate candidate extraction because full manual coordinate authoring is too error-prone.
4. The generated template remains human-auditable and human-confirmed before becoming a stable fixture.
5. Existing Phase 1.5 and Phase 1.6 defaults must remain unchanged: normal OMR accepts application-provided coordinates and PNG/JPEG images.

## 3. Scope

### In scope

- Commit supplied real PDF samples as repository fixtures.
- Render selected PDF pages into deterministic PNG fixtures through the existing `pdf` feature path.
- Add a development-only OpenCV feature or tool for coordinate candidate extraction from rendered answer-sheet images.
- Generate a draft full-template JSON from detected regions and configured layout hints.
- Generate debug overlay images showing candidate boxes, confirmed bubbles, field labels, and rejected regions.
- Commit human-confirmed template JSON for the real sample answer sheet.
- Commit expected recognition JSON for at least one filled real answer sheet.
- Add deterministic fixture regression tests that run on committed PNG/JPEG fixtures without requiring PDF or OpenCV by default.
- Add optional developer verification commands for PDF rendering and OpenCV extraction.

### Out of scope

- Production PDF ingestion service.
- Automatic business template management.
- Coordinate annotation UI.
- Directory recursion, batch imports, or file-moving side effects.
- Scoring, answer keys, teacher review workflows, school/class/student/exam database models, or CSV workflows.
- OCR, VLM, LLM, or text recognition in the OMR main chain.
- Replacing application-provided coordinates in formal business integration.

## 4. Proposed Fixture Layout

```text
docs/answersheet/
  答题卡模版.pdf
  答题答题卡1.pdf
  答题答题卡2.pdf

fixtures/answer-sheets/real-samples/
  source/
    README.md
  rendered/
    answer-sheet-template-page1-200dpi.png
    answer-sheet-filled-1-page1-200dpi.png
    answer-sheet-filled-2-page1-200dpi.png
  templates/
    real-answer-sheet-template.draft.json
    real-answer-sheet-template.json
  overlays/
    real-answer-sheet-template-detected-overlay.png
    real-answer-sheet-template-confirmed-overlay.png
    answer-sheet-filled-1-recognition-overlay.png
  expected/
    answer-sheet-filled-1.expected.json
    answer-sheet-filled-2.expected.json
```

`docs/answersheet/` keeps the original PDFs because they are source assets. `fixtures/answer-sheets/real-samples/` keeps deterministic derived artifacts and regression baselines.

The default test suite should use `rendered/*.png`, `templates/real-answer-sheet-template.json`, and `expected/*.expected.json`. It should not require PDFium or OpenCV.

## 5. OpenCV Tool Boundary

The OpenCV tool should be feature-gated and development-oriented. Two acceptable implementation shapes are:

1. Add an `opencv` feature to `omr-engine` with a module such as `template_detect`.
2. Add a dedicated development example under `exam-runtime` or `omr-engine`, such as `detect_answer_sheet_template`, with `required-features = ["opencv"]`.

The tool input should be explicit:

```text
rendered template PNG + layout hints JSON -> draft template JSON + debug overlay PNG
```

The layout hints JSON should describe stable human-known structure, such as field groups, row/column counts, expected bubble sizes, rough search regions, and label naming rules. This keeps OpenCV responsible for candidate geometry extraction, not business interpretation.

The tool output should be treated as a draft. A fixture author reviews the overlay and promotes a corrected JSON to `real-answer-sheet-template.json`.

## 6. Candidate Extraction Strategy

The initial extraction flow should be conservative and auditable:

1. Load a rendered grayscale template image.
2. Apply thresholding and morphology to isolate printed bubble contours.
3. Filter contours by size, aspect ratio, circularity or rectangular bounds, and region hints.
4. Cluster candidates into rows and columns.
5. Map clustered candidates to field labels and values using layout hints.
6. Emit `FieldBlock` structures compatible with `answer-sheet-engine` template JSON.
7. Draw overlays with color-coded boxes:
   - candidate bubble boxes
   - accepted bubble boxes
   - rejected contours
   - field block labels
8. Fail loudly when candidate counts do not match layout hints.

The implementation should prefer explainable geometry and count checks over clever auto-detection. If extraction is uncertain, the tool should produce diagnostics rather than silently generating a wrong template.

## 7. Runtime Recognition Baseline

After the human-confirmed template exists, recognition verification should use the existing runtime path:

```text
real-answer-sheet-template.json + answer-sheet-filled-1-page1-200dpi.png -> AnswerSheetRecognitionResult JSON
```

The expected JSON should focus on stable recognition fields:

- `status`
- `template_id`
- ordered `answers` with field labels, selected values, and answer status
- warnings that are deterministic enough to assert

The baseline should avoid comparing volatile artifact paths or debug-only metadata unless those fields are intentionally normalized by the test.

## 8. Error Handling and Diagnostics

The OpenCV tool should return structured, user-readable errors for:

- missing input image
- unsupported image dimensions
- invalid layout hints
- no candidate contours found
- candidate count mismatch
- ambiguous row/column clustering
- failure to write draft JSON or overlay PNG

Diagnostics should include counts and dimensions so fixture authors can adjust hints without reading internal code.

## 9. Testing Strategy

### Default gate

The default gate must not require PDFium or OpenCV:

```bash
cargo fmt --check
cargo test --workspace
cargo metadata --no-deps
```

Default tests should include:

- loading the committed real-sample PNG fixture
- loading `real-answer-sheet-template.json`
- running `recognize_answer_sheet_files()`
- comparing stable output against `expected/*.expected.json`

### PDF gate

The PDF gate verifies source PDFs can regenerate rendered PNG fixtures:

```bash
cargo test -p omr-engine --features pdf
cargo check -p exam-runtime --features pdf --example recognize_answer_sheet_pdf
```

### OpenCV gate

The OpenCV gate verifies coordinate extraction tooling:

```bash
cargo check -p omr-engine --features opencv
cargo run -p omr-engine --features opencv --example detect_answer_sheet_template -- --help
```

The exact package and example names may change during implementation, but the gate must remain feature-gated and separate from default tests.

## 10. Implementation Constraints

- Keep PDF and OpenCV dependencies optional.
- Do not add OpenCV to the default workspace dependency path.
- Do not introduce service endpoints in this phase.
- Do not add OCR or text extraction.
- Do not move, rename, or delete user-provided files as a side effect of tools.
- Prefer deterministic artifact generation and explicit overwrite flags if an example writes files.
- Keep committed fixture file names ASCII except for the original PDFs, which keep their supplied names.

## 11. Success Criteria

Phase 1.7 is complete when:

1. The three supplied PDFs are committed as public sample assets.
2. Rendered PNG fixtures exist for the template PDF and filled answer-sheet PDFs.
3. A full real answer-sheet template JSON is committed and can be reviewed against an overlay image.
4. At least one filled real answer-sheet fixture has expected recognition JSON.
5. Default tests verify the committed PNG/template/expected JSON baseline without PDFium or OpenCV.
6. Optional PDF and OpenCV verification commands are documented and feature-gated.
7. The production boundary remains unchanged: application-owned coordinates plus PNG/JPEG image produce recognition JSON.
