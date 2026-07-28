# ASTS Template-First Recognition API Design

## Context

`services/vision-service` currently recognizes answer-sheet regions from a `RegionBatchRequest`. That request carries simplified per-region crop rectangles and simplified `RegionRule` values. This was useful for early integration, but it discards important ASTS template information that can improve OMR and OCR accuracy.

Recent fixes added support for OMR `origin.coordinate = page|region`, normalized OMR geometry from pt to crop-local pixels, and marked all-blank OMR output as `needs_review`. These fixes show the core issue: recognition accuracy depends on explicit template semantics, especially coordinate systems, bubble geometry, row layout, question ranges, and constraints.

The newer Answer Sheet Template Specification (ASTS) includes document page size, scan DPI, region geometry, OCR/OMR recognition config, bubble size, row layout, question ranges, option values, thresholds, and multi-select constraints. The recognition API should use this information directly.

## Goal

Refactor `/v1/answer-sheet-regions:recognize` to be ASTS template-first. The endpoint should accept the latest template spec plus sheet input and derive all region crops and recognition rules from the template.

Accuracy is the primary goal. Existing simplified request compatibility is not a design constraint for the public API in this phase. The service should reject ambiguous or incomplete OMR templates instead of silently producing shifted crops or empty successful results.

## Non-goals

- Do not preserve the old simplified request shape as the primary `/recognize` contract.
- Do not silently infer missing OMR rows when the template lacks enough geometry to locate bubbles.
- Do not implement scanner calibration, perspective correction, or marker detection in this phase.
- Do not implement template editing or storage.
- Do not overwrite local developer/user edits to `services/vision-service/Cargo.toml` or `services/vision-service/config/vision-service.toml`.

## API contract

`/v1/answer-sheet-regions:recognize` should accept a template-driven request:

```json
{
  "request_id": "req-001",
  "template_id": "ASTS-A4-001",
  "template_spec": { "document": {}, "regions": [] },
  "sheets": [
    {
      "sheet_id": "sheet-001",
      "business_id": "biz-001",
      "oss_key": "sheets/sheet-001.png"
    }
  ]
}
```

The implementation should also accept the app envelope shape when convenient:

```json
{
  "request_id": "req-001",
  "template_id": "ASTS-A4-001",
  "template": {
    "code": 200,
    "msg": "操作成功",
    "data": { "spec": {} }
  },
  "sheets": []
}
```

Only sheet-specific data remains in the request. Region geometry, recognition method, OCR profile, OMR layout, questions, options, thresholds, and output columns come from ASTS.

The old `regions` and `recognition_rules` fields should be removed from the request contract and from route-level tests. Internal DTOs that exist only to support the old public shape should be deleted unless another non-public module still needs them.

## Architecture

### 1. Template request DTOs

Add or replace API DTOs for the public route, likely in `services/vision-service/src/region_api.rs` or a new `template_api.rs` module.

Core public request types:

- `TemplateRecognitionRequest`
  - `request_id`
  - `template_id`
  - `template_spec` or `template` envelope
  - `sheets`
- `TemplateRecognitionSheet`
  - `sheet_id`
  - `business_id`
  - `oss_key`
- `AstsTemplateEnvelope`
  - Supports `{ code, msg, data: { spec } }`.
- `AstsTemplateSpec`
  - `document`
  - `calibration`
  - `regions`
  - `output_schema`

ASTS DTOs:

- `DocumentSpec`
  - page count
  - page size
  - scan DPI/color
- `RegionSpec`
  - `region_id`
  - `type`
  - `page`
  - `geometry`
  - `question`
  - `recognition`
- `GeometrySpec`
  - `x`, `y`, `width`, `height`
  - `coordinate = page|image|region` where applicable
- `RecognitionSpec`
  - `engine = ocr|omr`
  - `profile`
  - `ocr`
  - `omr`
- `OmrConfig`
  - `bubble`
  - `layout`
  - `threshold`
  - `multiple_enabled`
- `LayoutSpec`
  - direction
  - option gap
  - question gap
  - rows
- `LayoutRowSpec`
  - start/end question numbers
  - row origin with coordinate
  - row-specific question gap
- `QuestionSpec`
  - type
  - start/end
  - options

String enums must accept the app's current uppercase values, for example `PAGE`, `OMR`, and `SINGLE_CHOICE`, and normalize internally to Rust enums.

### 2. Template compiler

Add a compiler module, likely `services/vision-service/src/template_compiler.rs`, with a public API similar to:

```rust
pub struct TemplateRecognitionCompiler;

impl TemplateRecognitionCompiler {
    pub fn compile(
        request: TemplateRecognitionRequest,
    ) -> Result<CompiledTemplateRecognitionRequest, TemplateCompileError>;
}
```

`CompiledTemplateRecognitionRequest` is an internal model used by `RegionRecognitionService`. It can reuse existing structs internally, but the public route should no longer require callers to provide `RegionBatchRegion` or `RegionRule`.

Compilation rules:

- Each ASTS `RegionSpec` becomes one internal recognition region for each sheet.
- `RegionSpec.geometry.coordinate = PAGE` becomes the outer crop in pt page coordinates.
- `recognition.engine` chooses OCR or OMR.
- OCR regions use `recognition.profile` and OCR config.
- OMR regions compile `question`, `bubble`, `layout`, `threshold`, and `multipleEnabled` into an internal `OmrLayoutRule` plus threshold/constraint metadata.

### 3. OMR row-to-field-block compilation

For OMR regions, compile one internal field block per layout row.

Rules:

- `question.start/end` define the allowed question range.
- Each `layout.rows[]` must have `start`, `end`, and `origin`.
- Row `start/end` must be inside the question range.
- Row labels expand to `q{start}..{end}`.
- `question.options` becomes `bubble_values`.
- `bubble.width/height` becomes `bubble_dimensions`.
- `layout.optionGap` becomes `bubbles_gap`.
- Row `questionGap` overrides layout `questionGap` and becomes `labels_gap`.
- `recognition.omr.multipleEnabled` and `question.type` choose single-choice or multiple-choice behavior.
- Row `origin.coordinate = PAGE` is preserved until recognition normalization converts it to crop-local pixels.
- Row `origin.coordinate = REGION` is interpreted as region-local pt coordinates.

This removes the previous ambiguous state where the app could pass PAGE template rows but the service consumed crop-local OMR origins.

### 4. Validation and error handling

Validation happens before recognition. Invalid templates fail the request or the affected sheet/region with stable error codes.

Hard error codes:

- `template_missing_regions`
- `region_missing_geometry`
- `region_unsupported_coordinate`
- `region_invalid_geometry`
- `recognition_missing_engine`
- `omr_missing_config`
- `omr_missing_bubble`
- `omr_invalid_bubble_dimensions`
- `omr_missing_question_options`
- `omr_missing_layout_rows`
- `omr_invalid_row_range`
- `omr_row_origin_missing_coordinate`
- `omr_page_origin_outside_page`
- `omr_region_origin_outside_region`

Warnings:

- `template_unsupported_calibration`
- `template_page_size_mismatch`
- `template_unsupported_image_coordinate`
- `ocr_unsupported_option`
- `omr_threshold_not_applied` if threshold fields are parsed but not yet used by the recognizer in the first implementation slice.

Accuracy-first behavior:

- OMR regions with empty `rows` fail validation unless a future rule explicitly defines how to infer rows.
- OMR regions with page origins outside declared page bounds fail.
- OMR regions whose row origins are outside their crop fail or produce `needs_review` before recognition.
- All-blank OMR recognizer output remains `needs_review`, never `succeeded`.

### 5. Recognition service flow

The route should follow this flow:

```mermaid
flowchart LR
  Req[Template-first recognize request] --> Parse[Deserialize ASTS DTO]
  Parse --> Validate[Validate template geometry and recognition rules]
  Validate --> Compile[Compile template into internal regions/rules]
  Compile --> Service[RegionRecognitionService]
  Service --> Crop[Crop archive]
  Service --> OCR[OCR recognizer]
  Service --> OMR[OMR recognizer]
  OCR --> Response[Batch response]
  OMR --> Response
```

Internally, the existing crop, archive, OCR, and OMR recognizer components may be reused. The route-level request and contract should use the new ASTS template request only.

### 6. Accuracy improvements enabled by template-first recognition

Immediate accuracy improvements:

- The service no longer depends on callers manually duplicating template geometry into `recognition_rules`.
- Coordinate systems are explicit and validated before recognition.
- OMR field blocks come from the authoritative row definitions in ASTS.
- Question ranges and option values constrain the generated outputs.
- Multi-select behavior comes from ASTS instead of ad hoc field rules.

Follow-up accuracy improvements:

- Use `threshold.filled` and `threshold.empty` in `PixelOmrRecognizer`.
- Use `multipleEnabled` to reject impossible marks for single-choice fields.
- Use row/question constraints to flag missing or duplicate answers.
- Use document scan DPI and page size to detect unit mismatches.
- Use calibration metadata once marker detection exists.

Threshold fields should be parsed and carried in the internal model in the first implementation, even if full threshold-aware OMR scoring is implemented in a follow-up.

## Testing plan

Add tests before implementation changes where possible.

Focused tests:

1. `template_spec_deserializes_current_example`
   - Reads `services/vision-service/examples/template-spec.json`.
   - Deserializes envelope and spec.
   - Verifies document page size, regions, recognition engine, rows, and options.

2. `template_first_request_does_not_accept_manual_regions_or_rules`
   - Ensures the public route rejects requests that try to use old manual `regions` or `recognition_rules` instead of ASTS template input.

3. `template_compiler_emits_internal_regions_and_rules_for_omr_rows`
   - Compiles a minimal ASTS OMR region with two rows.
   - Asserts generated internal regions use template geometry.
   - Asserts generated OMR field blocks preserve PAGE row origins before recognition normalization.

4. `template_compiler_rejects_omr_without_rows`
   - Ensures rows missing or empty returns `omr_missing_layout_rows`.

5. `template_compiler_rejects_missing_bubble_dimensions`
   - Ensures invalid bubble size returns `omr_invalid_bubble_dimensions`.

6. `template_compiler_warns_or_fails_on_page_size_mismatch`
   - Uses the existing example pattern where region width can exceed declared page width.
   - Defines deterministic behavior instead of silent acceptance.

7. Existing focused suites remain green after adapting the API tests:
   - `cargo test --test region_http`
   - `cargo test --test region_rules`
   - `cargo test --test region_api_contract`

## Migration impact

The public `/v1/answer-sheet-regions:recognize` contract changes from manual region/rule input to template-first input. Callers must send the latest ASTS template spec and sheet OSS keys. This is intentional because recognition accuracy is the priority.

Old manual region/rule request support should be removed from the public route rather than retained as a compatibility adapter.

## Implementation phases

1. Add ASTS DTOs and deserialize `template-spec.json`.
2. Add template-first request DTOs and update API contract tests.
3. Add template validator and compiler.
4. Wire `/v1/answer-sheet-regions:recognize` to parse template-first requests.
5. Replace existing HTTP route tests that use manual regions/rules with template-first requests.
6. Add threshold/constraint metadata to the internal OMR path.
7. Add threshold-aware Pixel OMR scoring in a follow-up implementation slice.

## Spec self-review

- No placeholders or TODOs remain.
- The design now explicitly prioritizes recognition accuracy over old request compatibility.
- The public API change is intentional and documented.
- Validation rules distinguish hard failures from warnings.
- The scope is still implementable as one plan: DTOs, public request replacement, compiler, validation, tests, and internal service wiring.
