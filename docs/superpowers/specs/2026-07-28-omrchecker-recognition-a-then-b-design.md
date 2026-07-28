# OMRChecker Recognition Alignment A then B Design

## Goal

Upgrade `vision-service` OMR recognition from API-template compatibility to OMRChecker-style recognition behavior in two phases:

1. Phase A: implement the OMRChecker core recognition model inside existing region crops.
2. Phase B: add OMRChecker-style image processing, page normalization, alignment, and diagnostic artifacts.

The existing EduFusion API extensions remain required:

- `method: "omr" | "ocr"` stays explicit on regions and rules.
- Application-side `sheets[].regions[].region` coordinates stay PDF points (`pt`).
- Server-side conversion stays `px = pt * dpi / 72`.
- Default PDF DPI stays `300`.
- Sheets only carry region coordinates and metadata. Reusable OMR/OCR behavior stays in `recognition_rules` or registry rules.

## Current State

The previous template work completed structural OMRChecker alignment:

- `OmrLayoutRule` accepts `pageDimensions`, `bubbleDimensions`, `fieldBlocks`, and `outputColumns`.
- `OmrFieldBlock` accepts `fieldType`, `fieldLabels`, `bubbleValues`, `origin`, `bubblesGap`, `labelsGap`, `direction`, and optional nested `method`.
- Request examples use region coordinates in `pt`.
- Default PDF DPI is `300`.
- Region rectangles are converted from `pt` to pixels before cropping.

The current `PixelOmrRecognizer` remains deliberately simplified:

- It supports only one `fieldBlock` with one `fieldLabel`.
- It ignores `origin`, `bubbleDimensions`, `bubblesGap`, and `labelsGap` for actual ROI generation.
- It divides the entire crop into equal option bands and selects the darkest band.
- It returns `OmrRecognitionOutput { answers: Vec<String>, confidence }`, which cannot represent field-keyed responses such as `{ "q1": "A", "q2": "BD" }`.
- It does not implement OMRChecker global threshold, local threshold, multiple marked bubbles, empty values, page normalization, marker alignment, or diagnostic detection overlays.

## Phase A Scope: Standard OMR Core Inside Existing Crops

Phase A implements the OMRChecker core recognition logic while preserving the existing region pipeline.

### A1. Bubble Grid Expansion

The recognizer must expand every field block into deterministic bubble ROIs.

Inputs:

- parent `layout.bubbleDimensions`
- block `fieldLabels`
- block `bubbleValues`
- block `origin`
- block `bubblesGap`
- block `labelsGap`
- block `direction`

Rules:

- Expand OMRChecker-style label ranges such as `q1..20` into `q1`, `q2`, ..., `q20`.
- For `direction: "horizontal"`:
  - each field label is a row or row-like strip
  - options advance by `bubblesGap`
  - labels advance by `labelsGap`
  - bubble origin for label index `li` and value index `vi` is:
    - `x = block.origin.x + li * labelsGap.x + vi * bubblesGap.x`
    - `y = block.origin.y + li * labelsGap.y + vi * bubblesGap.y`
- For `direction: "vertical"`:
  - the same vector formula is used, because OMRChecker templates express layout with explicit gap vectors
  - validation should not infer hidden axes beyond the configured vectors
- Each ROI rectangle is `{ x, y, width: bubbleDimensions.width, height: bubbleDimensions.height }` relative to the crop passed to `recognize_omr`.
- Any ROI outside the crop should fail the region with a precise runtime error.

This vector model is intentionally simple and compatible with both horizontal MCQ rows and vertical digit columns, because template authors can set gap vectors explicitly.

### A2. Gray Sampling

For each bubble ROI:

- Calculate mean grayscale across all pixels in the ROI.
- Lower mean means darker fill.
- Keep values grouped by field label.
- Keep all values in one page-level list for global thresholding.

### A3. Thresholding

Implement OMRChecker-inspired thresholding without introducing OpenCV in Phase A.

Default threshold constants:

- `MIN_GAP = 30.0`
- `MIN_JUMP = 25.0`
- white-page fallback global threshold `200.0`
- confidence surplus scale `255.0`

Global threshold algorithm:

1. Sort all bubble means ascending.
2. Find the largest adjacent jump.
3. If the largest jump is at least `MIN_JUMP`, threshold is the midpoint of that jump.
4. Otherwise use fallback `200.0`.

Local threshold algorithm for one field:

1. If the field has fewer than two values, use global threshold.
2. Sort field values ascending.
3. Find the largest adjacent jump.
4. If the largest local jump is at least `MIN_GAP`, threshold is the midpoint of that jump.
5. Otherwise use global threshold.

A bubble is marked when `mean < local_threshold`.

### A4. Field Type Semantics

Implement field behavior from the current `OmrFieldType` enum:

- `single_choice`: at most one selected value should be emitted.
  - If zero marked, emit empty string for the field.
  - If one marked, emit that value.
  - If multiple marked, choose the darkest value for backward compatibility and report the field as multi-marked in diagnostics.
- `multiple_choice`: concatenate all marked values in configured `bubbleValues` order.
- `digit_bubbles`: same as single choice for each digit field.
- `custom_bubbles`: concatenate all marked values in configured `bubbleValues` order.

Phase A should not score answers. It only recognizes marks.

### A5. Output Shape

Add field-keyed output while keeping backward compatibility.

Target struct:

```rust
pub struct OmrRecognitionOutput {
    pub answers: Vec<String>,
    pub fields: BTreeMap<String, String>,
    pub confidence: f32,
}
```

Compatibility rules:

- `fields` is the canonical OMRChecker-style result.
- `answers` remains for old clients.
- `answers` should follow `layout.outputColumns` when present.
- If `outputColumns` is absent, use field traversal order.
- Empty field values should be included in `fields` as `""`, so clients can distinguish blank from missing field.

### A6. Confidence

For Phase A, confidence should be deterministic and simple:

- For each field, compute the local contrast as `lightest_mean - darkest_mean`.
- Field confidence is `contrast / 255.0`, clamped to `0.0..=1.0`.
- Overall confidence is the average field confidence.
- Blank crops with no meaningful contrast should return fields with empty strings and low confidence rather than crashing.

### A7. Region/API Error Behavior

Validation should remain request-level only for invalid template shape.

Runtime OMR recognition should fail the individual region when:

- bubble ROI is outside the crop
- bubble dimensions round to zero pixels
- field block expansion produces no fields or no bubbles
- unsupported combinations are introduced in future

## Phase B Scope: OMRChecker Image Processing and Diagnostics

Phase B starts only after Phase A tests pass and output is stable.

### B1. Page Normalization

When `layout.pageDimensions` is present and recognition is running on a whole-page or page-derived crop, support resizing the decoded page or crop to template dimensions before ROI sampling.

For region crops, page normalization must be opt-in because region coordinates already localize the crop.

### B2. Preprocessor Chain

Introduce a small internal preprocessing abstraction inspired by OMRChecker:

- normalize grayscale range to `0..255`
- optional blur or despeckle
- optional threshold or contrast enhancement
- future hooks for CropPage and CropOnMarkers

The default Phase B path must preserve current behavior unless explicitly enabled by config/rule.

### B3. Marker/Page Alignment

Implement separately from Phase A:

- page-border contour crop for scanner or photo input
- marker-based crop using four corner markers
- perspective transform to template page dimensions
- optional field-block micro alignment

This likely needs an image-processing crate selection decision. Phase A must not block on this.

### B4. Diagnostic Artifacts

Add detection overlays as a new archive artifact type:

- draw bubble rectangles
- mark selected bubbles
- annotate field values
- archive alongside existing crop PNG

This should aid manual review and threshold tuning.

## Non-goals

- No answer scoring in `vision-service` during Phase A or B.
- No removal of `method` from EduFusion API.
- No change to external region units from `pt`.
- No requirement that application-side sheets embed recognition rules.
- No OpenCV dependency in Phase A.

## Acceptance Criteria

Phase A is complete when:

1. A multi-question horizontal layout recognizes at least `q1`, `q2`, and `q3` from one crop.
2. A vertical digit bubble layout recognizes one digit per label.
3. A multiple-choice/custom bubble field can emit concatenated marked values such as `BD`.
4. `outputColumns` controls `answers` order.
5. Legacy `answers` remains populated for existing clients.
6. Full `rtk cargo fmt --check && rtk cargo test -p vision-service` passes.

Phase B is complete when:

1. Preprocessing can be enabled without changing the default Phase A result path.
2. At least one page normalization path is tested.
3. At least one diagnostic overlay artifact is archived and exposed in response/archive metadata.
4. Alignment implementation has isolated tests and does not regress Phase A fixtures.

## Implementation Order

1. Phase A design and implementation plan.
2. Phase A TDD implementation.
3. Phase A full test and commit.
4. Phase B design refresh based on real Phase A output.
5. Phase B implementation plan.
6. Phase B TDD implementation.
