# OMRChecker Template Alignment and Pt Region Coordinates Design

## Goal

Align EduFusion answer-sheet region recognition with OMRChecker template semantics while preserving EduFusion extensions that are useful for the application API.

The implementation must:

1. Accept application-provided region coordinates in PDF points, with the PDF standard conversion `px = pt * dpi / 72`.
2. Change the default PDF render DPI to `300`.
3. Support OMRChecker-style template fields for OMR layout, especially `pageDimensions`, `bubbleDimensions`, `fieldBlocks`, `fieldType`, `fieldLabels`, `bubbleValues`, `origin`, `bubblesGap`, `labelsGap`, `direction`, and `outputColumns`.
4. Preserve explicit EduFusion method selection with `method: "omr" | "ocr"`.
5. Update the application-side `region-recognition-request.json` example to show the expected template JSON.
6. Add tests for JSON compatibility, coordinate conversion, default DPI, and OMR layout behavior.

## Confirmed Coordinate Contract

Application-side rectangles are in `pt`, not source-image pixels.

The coordinate system is:

- origin: top-left of the PDF page
- unit: PDF point
- conversion: `px = pt * pdf_dpi / 72`
- default `pdf_dpi`: `300`

This applies to `sheets[].regions[].region`. The API should treat this as the external request contract. Internally, decoded images and cropped regions remain pixel-based.

## Recommended Approach

Implement an OMRChecker-compatible layout model in `vision-service` while keeping current request shape and method dispatch.

### Request shape

At the top level, keep:

- `request_id`
- `template_id`
- `recognition_rules`
- `sheets`

For each region, keep:

- `region_id`
- `region_type`
- `method`
- `region`

For recognition rules:

- OCR rules keep `method: "ocr"` and optional `ocr_profile`.
- OMR rules keep `method: "omr"` and use `layout`.
- OMR `layout` supports OMRChecker-style fields.

### OMR layout model

`OmrLayoutRule` should support OMRChecker-style names and semantics:

- `pageDimensions`: source page size in pt. Optional for region rules because the region rectangle already localizes the crop.
- `bubbleDimensions`: default bubble size.
- `fieldBlocks`: list of OMR field blocks.
- `outputColumns`: optional output column ordering.

Each `fieldBlock` should support:

- `fieldType`
- `fieldLabels`
- `bubbleValues`
- `origin`
- `bubblesGap`
- `labelsGap`
- `direction`
- optional `method`, defaulting to parent rule method. This is an EduFusion extension and must be `omr` if present inside an OMR rule.

`fieldType` maps to the existing answer-sheet engine concepts:

- `single_choice`
- `multiple_choice`
- `digit_bubbles`
- `custom_bubbles`

`direction` maps to current OMR orientation:

- `horizontal`
- `vertical`

### Backwards compatibility

The old simplified fields should not be the preferred documented API. Tests and examples should use OMRChecker-style layout. If low-cost compatibility is practical, deserialization can still accept legacy fields such as `question_count`, `options`, and `orientation`, but the internal normalized representation should be OMRChecker-like.

## Data Flow

1. HTTP JSON request deserializes into `RegionBatchRequest`.
2. Validation checks request limits, non-empty identifiers, valid pt rectangles, and method/rule consistency.
3. Source image bytes are loaded.
4. PDF inputs are rendered using `pdf_dpi`, defaulting to `300`.
5. Before cropping, each `RegionRect` is converted from pt to px using the same DPI used for PDF rendering.
6. The existing gray crop path receives a pixel rectangle.
7. OCR dispatch remains unchanged.
8. OMR dispatch receives normalized OMRChecker-style layout.
9. Pixel OMR supports single-field/single-question blocks directly. Multi-question OMR blocks should either be expanded into per-field recognition internally or rejected with a precise validation/runtime error until fully supported. The user-facing example should use a supported layout.

## Error Handling

Validation errors should remain HTTP 400 through the existing validation path.

Add or preserve errors for:

- invalid finite/positive pt rectangle
- OMR rule missing layout
- OCR rule containing OMR layout
- OMR rule containing OCR profile
- OMR layout with no usable field blocks
- field block with empty labels or bubble values
- non-positive bubble dimensions or gaps where they must be positive
- method mismatch between region and resolved rule
- crop bounds after pt-to-px conversion

Runtime region failures should remain per-region failures where possible.

## Testing Plan

Use TDD for behavior changes.

Add tests that first fail, then implement minimal code:

1. `RegionRecognitionConfig::default()` uses `pdf_dpi = 300`.
2. Region recognition crops pt rectangles using `px = pt * dpi / 72`.
3. `OmrLayoutRule` deserializes an OMRChecker-style `layout` JSON with `fieldBlocks`.
4. OMR validation rejects empty `fieldBlocks` and empty `fieldLabels`/`bubbleValues`.
5. Pixel OMR recognizes a supported single-block OMRChecker-style layout.
6. `region-recognition-request.json` parses as a `RegionBatchRequest` and demonstrates pt coordinates and OMRChecker-compatible template semantics.

## Example Contract

The example request should use pt coordinates like:

```json
{
  "region": { "x": 34.01, "y": 327.21, "width": 527.25, "height": 98.21 }
}
```

An OMR rule should use:

```json
{
  "method": "omr",
  "layout": {
    "pageDimensions": { "width": 595.28, "height": 841.89 },
    "bubbleDimensions": { "width": 12, "height": 12 },
    "fieldBlocks": [
      {
        "fieldType": "single_choice",
        "fieldLabels": ["q1"],
        "bubbleValues": ["A", "B", "C", "D"],
        "origin": { "x": 24, "y": 18 },
        "bubblesGap": { "x": 36, "y": 0 },
        "labelsGap": { "x": 0, "y": 0 },
        "direction": "horizontal"
      }
    ],
    "outputColumns": ["q1"]
  }
}
```

## Out of Scope

- Full OMRChecker image-processing parity.
- Full multi-page PDF support beyond existing configured `pdf_page_number`.
- Removing all legacy OMR layout fields immediately.
- Production-grade multi-question Pixel OMR accuracy improvements beyond layout contract support.

## Self-review

- No TBD or TODO placeholders remain.
- Coordinate conversion is explicit and tied to PDF DPI.
- The OMRChecker-compatible fields are named explicitly.
- The method extension is preserved.
- Scope is limited to template/API alignment, DPI, pt conversion, examples, and tests.
