# ASTS OMR Accuracy Alignment Design

## Goal

Make `vision-service` accurately recognize OMR regions described by the updated Answer Sheet Template Specification (ASTS), while preserving the existing low-level region recognition execution model.

The implementation should allow the application side to store and send template annotations in ASTS form using PDF point (`pt`) units, then have `vision-service` convert them into pixel-space OMR sampling layouts at runtime.

## Current state

`vision-service` currently accepts `RegionBatchRequest`:

- top-level `recognition_rules`
- `sheets[].regions[]`
- region coordinates in PDF `pt`, converted to `px` before crop
- OMR recognition through `OmrLayoutRule.fieldBlocks`
- `OmrFieldBlock.origin`, `bubbleDimensions`, `bubblesGap`, and `labelsGap` are interpreted as crop-local pixels

This supports OMRChecker-style core recognition, but it does not directly consume ASTS `regions[].recognition.omr` or `layout.rows`.

## ASTS requirements from the updated template spec

The updated ASTS document defines:

- template and region geometry stored in `pt`
- `recognition.engine` as `OCR` or `OMR`
- OMR config under `recognition.omr`
- `bubble.width/height` in `pt`
- `layout.questionGap` and `layout.optionGap` in `pt`
- optional `layout.rows[]` for one large question block containing uneven rows
- `rows[].origin` with `coordinate` of `PAGE` or `REGION`
- runtime conversion formula: `px = pt * dpi / 72`

## Recommended architecture

Keep `RegionBatchRequest` as the internal execution model and add an ASTS adapter layer.

```text
ASTS template/spec request
  -> validate ASTS shape and enum values
  -> convert ASTS regions to RegionBatchRequest
  -> convert OMR pt geometry to crop-local px layout
  -> run existing region recognition pipeline
  -> return existing region recognition response
```

This avoids destabilizing the existing API and lets the application send either the current flattened request or the higher-level ASTS request during migration.

## Components

### 1. ASTS data model

Add serde structs for the recognition-relevant subset of ASTS:

- `AstsTemplateSpec`
- `AstsDocumentSpec`
- `AstsRegionSpec`
- `AstsGeometrySpec`
- `AstsRecognitionSpec`
- `AstsOcrConfig`
- `AstsOmrConfig`
- `AstsBubbleSpec`
- `AstsLayoutSpec`
- `AstsLayoutRowSpec`
- `AstsPointSpec`
- `AstsQuestionSpec`

Enums should tolerate current doc casing:

- `OMR`, `OCR`
- `SINGLE_CHOICE`, `MULTIPLE_CHOICE`
- `HORIZONTAL`, `VERTICAL`
- `PAGE`, `REGION`

The adapter may normalize these internally to the existing snake-case region API enums.

### 2. ASTS request adapter

Add a conversion function that takes:

- request id
- template id
- ASTS spec
- actual answer sheet file info: `sheet_id`, `business_id`, `oss_key`
- render DPI, defaulting to ASTS `document.scan.dpi` or service default `300`

It returns a `RegionBatchRequest`.

The adapter maps:

- `region.regionId` -> `region_id`
- `region.type` -> `region_type`
- `region.recognition.engine` -> `method`
- `region.geometry` -> `RegionRect`
- OCR profile -> `RegionRule.ocr_profile`
- OMR ASTS layout -> `OmrLayoutRule.fieldBlocks`

### 3. OMR layout conversion

For simple regions without `layout.rows`:

- build one `OmrFieldBlock`
- field labels are `q{start}` through `q{end}` for question blocks
- bubble values come from `question.options`
- field type is `single_choice` or `multiple_choice`
- origin defaults to `{x: 0, y: 0}` in region coordinates unless ASTS later adds top-level layout origin
- `bubblesGap` comes from `optionGap`
- `labelsGap` comes from `questionGap`

For regions with `layout.rows`:

- build one `OmrFieldBlock` per row
- `rows[].start/end` controls field labels for that row
- `rows[].origin` controls the first bubble origin
- `rows[].questionGap` controls labels gap for that row
- shared `optionGap` controls bubbles gap
- row origin with `PAGE` coordinate is converted by subtracting the region page-space origin
- row origin with `REGION` coordinate is used directly

All OMR geometry is then converted from pt to px:

- `bubbleDimensions`
- `origin`
- `bubblesGap`
- `labelsGap`

### 4. Coordinate and DPI handling

The external ASTS contract remains `pt` by default.

Conversion rules:

```text
scale = dpi / 72
region crop rect px = region rect pt * scale
omr crop-local px = omr crop-local pt * scale
page-origin row pt -> region-origin row pt = row_origin_page_pt - region_top_left_page_pt
```

Reject mixed or unsupported units in the first implementation unless they are explicitly `PAGE` or `REGION` point coordinates.

### 5. Accuracy and validation

The adapter should reject layouts that cannot be sampled accurately:

- missing OMR bubble width or height
- missing question options
- missing question start/end
- invalid row ranges
- row range outside question start/end
- negative crop-local origin after PAGE-to-REGION conversion
- non-positive gap where the configured direction requires spacing
- generated bubble ROI outside crop bounds during recognition

Existing low-contrast blank guarding remains in the recognizer.

### 6. Threshold fields

ASTS has `threshold.filled` and `threshold.empty`, but the current recognizer uses relative darkness and low-contrast blank guards.

Phase 1 should parse and preserve threshold config but not make it the primary decision source. This prevents a premature threshold model from reducing accuracy. A later phase can add calibrated fill-ratio thresholds after real scan validation data exists.

### 7. API exposure

Add one high-level ASTS endpoint or request mode only after the adapter is tested.

Preferred implementation order:

1. pure adapter unit tests
2. adapter conversion implementation
3. region recognizer tests using converted layouts
4. HTTP endpoint/request test

## Test plan

Add tests for:

1. simple single-choice block conversion
2. multiple-choice block conversion
3. student id digit vertical layout conversion
4. multi-row `layout.rows` conversion with uneven rows
5. `rows[].origin.coordinate = PAGE` conversion to region-local origin
6. `rows[].origin.coordinate = REGION` direct origin handling
7. pt-to-px conversion at 300 DPI
8. validation failures for missing options and invalid row ranges
9. pixel OMR recognition with converted ASTS layout
10. example JSON parses and validates

Run:

```bash
rtk cargo fmt --check
rtk cargo test -p vision-service asts
rtk cargo test -p vision-service omr
rtk cargo test -p vision-service
```

## Phased delivery

### Phase B1: Adapter and layout accuracy

Implement ASTS serde types, conversion, validation, unit conversion, and pure tests.

### Phase B2: Service endpoint integration

Expose the high-level request path so the app can send ASTS template annotations plus actual sheet file info directly.

### Phase B3: Real scan calibration

Use real answer sheet scans to tune threshold behavior and determine whether ASTS `threshold.filled/empty` should override or supplement the current relative threshold strategy.

## Non-goals

- Do not replace the existing `RegionBatchRequest` execution path.
- Do not make OCR model availability part of OMR accuracy work.
- Do not implement perspective or marker calibration in this phase.
- Do not require frontend to store per-bubble coordinates.

## Self-review

- No placeholders remain.
- The design keeps ASTS as the external template shape and `RegionBatchRequest` as the internal execution model.
- Coordinate conversion is explicit for region crop and OMR internals.
- `layout.rows` has a defined conversion path.
- Threshold behavior is scoped to parsing/preservation first, with calibration deferred until real scan data exists.
