# Phase 1.8 Template Schema and Tooling Design

## Purpose

Phase 1.8 turns EduFusion's answer-sheet template format into a stable external contract. Phase 1 through Phase 2 proved that the runtime can recognize application-owned answer-sheet coordinates and can compose OCR optionally, but external applications still need a formal way to generate, validate, and hand off templates safely.

The chosen scope is **template JSON Schema plus deterministic lint/check tooling**. The work must improve template correctness without changing the OMR runtime boundary, without adding UI annotation, and without adding OCR or business workflows.

## Current state

Existing foundation:

- `answer-sheet-engine::template::AnswerSheetTemplate` defines the Rust DTO for templates.
- `answer-sheet-engine::template_io` loads template JSON and performs basic validation through layout expansion.
- `answer-sheet-engine::layout::expand_template_bubbles` expands field blocks into bubble regions and rejects out-of-bounds bubbles.
- `omr-engine` remains independent and consumes expanded regions through runtime requests.
- Phase 2 added optional OCR runtime composition without forcing OCR into OMR.

Current gap:

- There is no formal JSON Schema file for external template generators.
- Template diagnostics are embedded in loader failures instead of reported as stable lint codes.
- There is no command-line tool for validating a template before runtime recognition.
- There is no canonical app-to-runtime handoff document for template authors.

## Scope

In scope:

1. Publish a versioned JSON Schema for the current `AnswerSheetTemplate` JSON format.
2. Add deterministic template lint diagnostics with stable machine-readable codes.
3. Add a minimal CLI command that validates one template JSON file and prints diagnostics.
4. Document the canonical external-app to runtime handoff contract.
5. Keep OCR-region compatibility in mind, but do not add OCR regions to the template schema in this phase.

Out of scope:

1. No visual template annotation UI.
2. No automatic coordinate detection workflow.
3. No production PDF ingestion.
4. No OCR backend or OCR region schema changes.
5. No scoring, answer key, grade, school, class, or student database model.
6. No HTTP API service work. That remains Phase 1.9.
7. No breaking changes to existing real answer-sheet fixture templates unless a failing lint rule proves a current bug.

## Recommended approach

Use the existing Rust DTO as the source of truth for runtime behavior, and publish a hand-written JSON Schema that mirrors the committed public JSON shape. The schema should validate structure and primitive constraints. The Rust linter should validate semantic constraints that are easier to express accurately in code.

This split avoids overfitting JSON Schema to layout math and keeps runtime validation deterministic. External applications can run schema validation early, then run `template check` for EduFusion-specific semantic diagnostics.

## Architecture

```text
answer-sheet-engine
  -> template.rs          owns template DTOs
  -> layout.rs            expands field blocks into runtime bubble specs
  -> template_lint.rs     owns stable diagnostics and semantic checks
  -> template_io.rs       may reuse lint results when loading templates

template-tools
  -> CLI wrapper around answer-sheet-engine lint/check APIs

docs/20-modules/answer-sheet-engine
  -> answer-sheet-template.schema.json
  -> template-handoff.md
```

`answer-sheet-engine` remains the correct home for linting because it owns the template model. The CLI should be thin and should not duplicate validation rules. `omr-engine` must not depend on the CLI, JSON Schema tooling, OCR runtime, or answer-sheet business concepts.

## Lint diagnostics

The lint API should return all diagnostics it can discover in one pass, rather than stopping at the first issue. A diagnostic should include:

- `code`: stable snake_case string such as `duplicate_field_label`.
- `severity`: `error` or `warning`.
- `path`: JSON-pointer-like path such as `/field_blocks/0/field_labels/1`.
- `message`: concise human-readable explanation.

Initial error codes:

- `empty_template_id`: template identifier is blank.
- `empty_version`: template version is blank.
- `invalid_page_size`: page width or height is zero or invalid.
- `invalid_default_bubble_size`: default bubble width or height is not positive.
- `empty_field_block_id`: a field block identifier is blank.
- `duplicate_field_block_id`: two field blocks use the same `block_id`.
- `empty_field_labels`: a field block contains no labels.
- `empty_field_label`: a field label is blank after trimming.
- `duplicate_field_label`: two expanded or explicit labels collide across the template.
- `empty_bubble_values`: a field block contains no bubble values.
- `empty_bubble_value`: a bubble value is blank after trimming.
- `duplicate_bubble_value`: one field block repeats a bubble value.
- `invalid_gap`: `bubble_gap` or `label_gap` contains a negative or non-finite value.
- `invalid_bubble_size`: block-specific bubble size is not positive when present.
- `invalid_bubble_region`: an expanded bubble has invalid dimensions.
- `bubble_region_out_of_bounds`: an expanded bubble falls outside the page.
- `invalid_range`: a field label range cannot be expanded deterministically.
- `inconsistent_choice_definition`: a choice-like field has values that make the field impossible or ambiguous.

Initial warning codes:

- `unused_output_column`: `output_columns` references a field label not produced by the template.
- `missing_output_column`: a field label is produced but absent from `output_columns`.
- `digit_field_non_digit_value`: `digit_bubbles` contains a value that is not a single digit.

Warnings should not fail runtime loading by default. The CLI should exit non-zero only for error diagnostics.

## JSON Schema boundary

The JSON Schema should cover the currently supported public shape:

- Root object fields: `template_id`, `version`, `page`, `defaults`, `field_blocks`, `output_columns`.
- `page` matches `ImageSize` with positive integer `width` and `height`.
- `defaults` contains positive numeric `bubble_width`, `bubble_height`, and string `empty_value`.
- `field_blocks` is a non-empty array of objects.
- Each field block contains `block_id`, `field_type`, `field_labels`, `bubble_values`, `origin`, `bubble_gap`, `label_gap`, `direction`, and optional `bubble_size`.
- `field_type` enum values use current snake_case variants: `single_choice`, `multiple_choice`, `digit_bubbles`, `custom_bubbles`.
- `direction` enum values use current snake_case variants: `horizontal`, `vertical`.
- Coordinates and dimensions use numeric values. Positive-only constraints apply to bubble sizes, while gaps may be zero but not negative.

The schema should reject unknown fields with `additionalProperties: false` for stable public DTOs. If future OCR text regions are added, they should be added through an explicit schema version change rather than permissive unknown fields.

## CLI behavior

Add a small workspace binary crate named `template-tools` unless an existing CLI crate is introduced before implementation. The first command is:

```bash
cargo run -p template-tools -- check templates/real-answer-sheet-template.json
```

Expected success output:

```text
template_check=ok path=templates/real-answer-sheet-template.json errors=0 warnings=0
```

Expected diagnostics output should be line-oriented and stable:

```text
error duplicate_field_label /field_blocks/1/field_labels/0 duplicate field label after expansion: q1
warning missing_output_column /output_columns field label q2 is not listed in output_columns
```

Exit codes:

- `0`: template parsed and has no error diagnostics.
- `1`: template parsed or loaded but has one or more error diagnostics.
- `2`: CLI usage error or input file could not be read.

The CLI should not render PDFs, move files, create overlays, or run OMR recognition.

## Runtime loading behavior

`load_template_json_str` and `load_template_json_file` should continue returning `FusionResult<AnswerSheetTemplate>`. Phase 1.8 may route semantic validation through the new linter, but it should keep the runtime API simple.

If lint errors exist, loading should fail with `FusionErrorKind::InvalidInput` and include the first or summarized error. Warnings should be available through the explicit lint API and CLI, but should not prevent loading.

## App-to-runtime handoff contract

External applications own:

- Selecting or generating a template.
- Supplying coordinates in normalized image pixel space.
- Keeping `template_id` and `version` stable for audit and regression.
- Running schema and lint checks before sending templates to recognition.

EduFusion runtime owns:

- Validating the template before recognition.
- Expanding field blocks deterministically.
- Rejecting invalid regions before OMR sampling.
- Returning structured recognition output without mutating the template.

The handoff remains `template.json + PNG/JPEG image` for production runtime. Development-only PDF rendering and overlays stay behind existing development workflows.

## Testing strategy

Use TDD and keep tests deterministic.

Minimum tests:

1. Schema file parses as JSON and contains the expected root properties and enum values.
2. A committed real fixture template passes lint with zero errors.
3. Duplicate field labels produce `duplicate_field_label` with a stable path.
4. Invalid ROI dimensions produce `invalid_bubble_size` or `invalid_bubble_region`.
5. Out-of-bounds expanded bubbles produce `bubble_region_out_of_bounds`.
6. Invalid range labels produce `invalid_range`.
7. Inconsistent choice definitions produce `inconsistent_choice_definition`.
8. Missing or unused output columns produce warnings without failing runtime loading.
9. CLI success exits `0` and prints `template_check=ok`.
10. CLI lint errors exit `1` and print stable diagnostic lines.
11. Workspace tests prove existing OMR, OCR, API, and SDK behavior remains unchanged.
12. Dependency checks prove `omr-engine` still does not depend on `answer-sheet-engine`, `ocr-runtime`, or CLI crates.

## Documentation outputs

Create or update:

- `docs/20-modules/answer-sheet-engine/README.md`
- `docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json`
- `docs/20-modules/answer-sheet-engine/template-handoff.md`
- `docs/30-phases/phase1-8-template-schema-tooling/design.md`
- `docs/README.md`

## Success criteria

Phase 1.8 is complete when:

1. The template JSON Schema is committed and documented.
2. `answer-sheet-engine` exposes a deterministic lint API with stable diagnostics.
3. Runtime template loading rejects lint errors and preserves warning-only templates.
4. The CLI validates templates and returns stable exit codes.
5. Real answer-sheet fixture templates pass the lint gate.
6. Existing OMR and OCR behavior remains unchanged.
7. Boundary checks prove `omr-engine` has no new dependency on answer-sheet tooling.
8. Docs explain the external app-to-runtime handoff contract.
