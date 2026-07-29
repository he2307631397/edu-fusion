# ASTS 1.1 Rust Template Model Design

Date: 2026-07-29

## Goal

Update the Rust answer sheet template model and recognition-facing expansion logic to use ASTS 1.1 as the primary contract. Java has already been updated. Rust should consume the same specification fields that now carry the recognition geometry and business semantics.

Success means every changed ASTS 1.1 rule that affects Rust has an implementation location, test evidence, and a verification command.

## Scope

In scope:

- `crates/answer-sheet-engine` public template model becomes ASTS 1.1 oriented.
- Template geometry expansion reads `RegionSpec.field.grid` instead of old `question` and `recognition.omr` structures.
- `services/vision-service` examples, schema-facing tests, and region rule conversion are updated to match the new model where they consume template data.
- Tests cover student ID matrix grids, choice custom-row grids, subjective answer areas, and independent score regions.

Out of scope for this change:

- Java/RuoYi model changes, because they are already done.
- Full marker image detection and perspective correction. The ASTS 1.1 model must represent calibration markers, but detection can be implemented in a later recognition-accuracy phase.
- Removing every legacy registry path that is not currently tied to ASTS template JSON. Legacy compatibility may remain only as an isolated migration or registry path, not as the new template main path.

## Requirement trace

| Doc section | New behavior | Rust owner | Test evidence |
| --- | --- | --- | --- |
| `schemaVersion` default/value | Accept ASTS `1.1` root shape | `answer-sheet-engine::template` | Deserialize valid 1.1 template |
| `render` | Model PDF render DPI/format/grayscale for runtime input metadata | `answer-sheet-engine::template` and service examples | Deserialize and validate render config |
| `calibration.markers` | Replace single marker with marker list in Rust model | `answer-sheet-engine::template` | Deserialize empty and populated markers |
| `RegionSpec.field` | Region business semantics come from `field`, not `question` | `answer-sheet-engine::template` | Deserialize region field variants |
| `StudentIdField.grid` | MATRIX grid expands digits by columns and numeric choices by rows | `answer-sheet-engine::layout` | Positive student ID bubble expansion test |
| `QuestionField.grid` | CUSTOM_ROW grid expands choices from question rows and bubble layout | `answer-sheet-engine::layout` | Positive single/multiple choice expansion test |
| `SubjectiveField` | Subjective answer area is not modeled as question items with score area | `answer-sheet-engine::template` | Deserialize subjective region test |
| `ScoreField` | Score is an independent region linked by `questionNo` | `answer-sheet-engine::template` | Deserialize score region test |
| `threshold.filled/empty` | Store per-grid thresholds and expose to OMR sampling | `answer-sheet-engine::template/layout`, `vision-service` as needed | Threshold preservation test |
| `bubble.anchor = CENTER` | Interpret grid origin and gaps as bubble centers | `answer-sheet-engine::layout` | ROI x/y equals center minus half size |

## Architecture

`answer-sheet-engine` will define an ASTS 1.1 model close to the documented contract:

- `AnswerSheetTemplate`
  - `schema_version`
  - `template`
  - `document`
  - `render`
  - `calibration`
  - `regions`
  - `output_schema`
- `RegionSpec`
  - `region_id`
  - `page`
  - `region_type`
  - `geometry`
  - `recognition`
  - `field`
- `FieldSpec`
  - tagged by `fieldType`
  - variants for `STUDENT_ID`, `QUESTION`, `FILL_BLANK`, `SUBJECTIVE`, and `SCORE`

The Rust serde layer should preserve the Java JSON field names through `serde(rename = ...)` rather than forcing Java to emit Rust naming.

## Recognition data flow

1. Deserialize ASTS 1.1 JSON into `AnswerSheetTemplate`.
2. Validate root metadata, document page size, region geometry, recognition engine, and field/grid consistency.
3. Expand OMR-capable fields into internal bubble specs:
   - `STUDENT_ID` with `grid.layout.type = MATRIX` expands `columns.count * rows.count` bubbles.
   - `QUESTION` with `grid.layout.type = CUSTOM_ROW` expands question rows and per-question option bubbles.
4. Interpret `grid.origin` and all gaps as bubble center coordinates when `anchor = CENTER`.
5. Convert center-based bubble geometry into rectangular ROI by subtracting half width and half height.
6. Keep OCR-style fields as region-level OCR tasks. Subjective and score regions are separate and connected through `field.questionNo` only.

## Accuracy position

The ASTS 1.1 parameters are sufficient to improve geometric sampling accuracy for standard PDF output and stable scans:

- `origin` removes guessing from region top-left.
- `anchor = CENTER` removes half-bubble coordinate ambiguity.
- `MATRIX` describes student ID grids explicitly.
- `CUSTOM_ROW` handles multi-row choice layouts without overloaded gaps.
- `bubble.width/height` gives precise ROI size.
- `threshold.filled/empty` lets templates tune OMR decisions.
- `render.dpi/grayscale` stabilizes PDF rendering inputs.

They do not by themselves guarantee high scan accuracy under rotation, offset, perspective, uneven lighting, or weak markings. The model should store calibration markers now, but marker detection and perspective correction can land in a later phase. This implementation should still avoid blocking future calibration by keeping coordinate systems and render metadata explicit.

## Validation and errors

Validation should reject or report errors for:

- Missing or empty template identity fields.
- Unsupported `schemaVersion` for the main ASTS path.
- Invalid page size or region geometry.
- `OMR` fields without `grid`.
- `STUDENT_ID` fields that do not use `MATRIX` for OMR numbers.
- `QUESTION` fields that do not use `CUSTOM_ROW` for choices.
- `bubble` dimensions that are not finite and positive.
- `threshold.empty > threshold.filled`.
- Bubble ROIs outside the page bounds.
- `fieldType` and `recognition.engine` combinations that cannot be recognized.

Validation should be deterministic and return stable diagnostic codes where existing lint infrastructure supports it.

## Compatibility

The old simplified `template_id/version/page/defaults/field_blocks/output_columns` model is no longer the primary template contract. If existing tests or registry code still need it, keep that support isolated and clearly named as legacy. New service examples should use ASTS 1.1.

## Testing strategy

Add or update tests in layers:

1. Schema/model tests deserialize a complete ASTS 1.1 fixture.
2. Layout expansion tests cover:
   - student ID `MATRIX` grid,
   - choice `CUSTOM_ROW` with multiple rows,
   - center-anchor ROI conversion,
   - threshold preservation.
3. Lint tests cover missing grid, bad field/grid pairing, threshold ordering, and out-of-bounds bubbles.
4. Service example tests validate updated JSON examples.
5. Run targeted Rust tests for `answer-sheet-engine` and `vision-service` before claiming completion.

## Implementation notes

Prefer focused modules:

- `template.rs` for ASTS 1.1 serde model.
- `layout.rs` for OMR expansion from `FieldSpec` to recognition bubbles.
- `template_lint.rs` for diagnostics.
- `template_io.rs` for loading and validation.

Avoid mixing service request DTOs with the template DSL. The service may convert expanded template geometry into runtime recognition rules, but the template DSL should remain the source of truth.
