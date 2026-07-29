# ASTS 1.1 Rust Template Model Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade Rust answer sheet template parsing, linting, and OMR geometry expansion to use ASTS 1.1 as the primary contract.

**Architecture:** Replace the old simplified `field_blocks` template model in `answer-sheet-engine` with ASTS 1.1 structs matching the Java JSON contract. Keep recognition expansion focused in `layout.rs`: OMR `STUDENT_ID` MATRIX and `QUESTION` CUSTOM_ROW fields expand into bubble ROI specs with center-anchor geometry. Update schema/tests/examples to verify the documented ASTS 1.1 shape.

**Tech Stack:** Rust, Serde, serde_json, existing `fusion-core::Region`, existing cargo test suites for `answer-sheet-engine` and `vision-service`.

---

## File structure

Modify:

- `crates/answer-sheet-engine/src/template.rs`: ASTS 1.1 serde model and enums.
- `crates/answer-sheet-engine/src/layout.rs`: expand ASTS 1.1 `RegionSpec.field.grid` to `BubbleSpec`.
- `crates/answer-sheet-engine/src/template_lint.rs`: lint ASTS 1.1 identity, geometry, field/grid consistency, thresholds, bounds.
- `crates/answer-sheet-engine/src/template_io.rs`: load and validate ASTS 1.1 JSON.
- `crates/answer-sheet-engine/src/lib.rs`: update smoke test.
- `crates/answer-sheet-engine/tests/template_lint.rs`: replace old field block tests with ASTS 1.1 tests.
- `crates/answer-sheet-engine/tests/template_schema.rs`: assert ASTS 1.1 schema root and enums.
- `docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json`: replace old simplified schema with ASTS 1.1 schema.
- `services/vision-service/examples/template-spec.json`: update embedded spec/envelope to ASTS 1.1 where needed.

Do not modify or commit user-local edits unless required:

- `services/vision-service/Cargo.toml`
- `services/vision-service/config/vision-service.toml`

---

## Task 1: Replace template model with ASTS 1.1 DTOs

**Files:**
- Modify: `crates/answer-sheet-engine/src/template.rs`
- Modify: `crates/answer-sheet-engine/src/lib.rs`

- [ ] **Step 1: Write the ASTS 1.1 model**

Replace `crates/answer-sheet-engine/src/template.rs` with structs using Java JSON names through serde renames. Required public types include:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AnswerSheetTemplate {
    #[serde(rename = "schemaVersion")]
    pub schema_version: String,
    pub template: TemplateMetadata,
    pub document: DocumentSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub render: Option<RenderSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration: Option<CalibrationSpec>,
    pub regions: Vec<RegionSpec>,
    #[serde(rename = "outputSchema", default, skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<OutputSchema>,
}
```

Add enum variants with uppercase serde names: `RegionType::{StudentId, Name, QuestionBlock, FillBlank, Subjective, Score}`, `RecognitionEngine::{Ocr, Omr, Mixed}`, `FieldSpec` tagged by `fieldType`, `GridLayoutSpec` tagged by `type`, `CoordinateType::{Page, Region, Image}`, `BubbleAnchor::Center`, `QuestionType::Choice`, `SelectionMode::{Single, Multiple}`.

- [ ] **Step 2: Update smoke test**

In `crates/answer-sheet-engine/src/lib.rs`, replace the old `template_keeps_identifier` body with construction of a minimal ASTS 1.1 template and assert `template.template.template_id == "standard-answer-sheet-v1"`.

- [ ] **Step 3: Run compile check and expect downstream failures**

Run:

```bash
rtk cargo test -p answer-sheet-engine template_keeps_identifier
```

Expected before later tasks: compile may fail in `layout.rs` and `template_lint.rs` because they still reference old `field_blocks`.

---

## Task 2: Implement ASTS 1.1 bubble expansion

**Files:**
- Modify: `crates/answer-sheet-engine/src/layout.rs`

- [ ] **Step 1: Add expansion tests in module tests**

Add tests for:

```rust
#[test]
fn expands_student_id_matrix_center_anchored_bubbles() {
    let template = sample_asts_template_with_student_id_matrix();
    let bubbles = expand_template_bubbles(&template).unwrap();
    assert_eq!(bubbles.len(), 20);
    assert_eq!(bubbles[0].field_label, "studentId[0]");
    assert_eq!(bubbles[0].value, "0");
    assert_eq!(bubbles[0].region.x, 51.0);
    assert_eq!(bubbles[0].region.y, 67.0);
}

#[test]
fn expands_choice_custom_rows() {
    let template = sample_asts_template_with_choice_custom_rows();
    let bubbles = expand_template_bubbles(&template).unwrap();
    assert_eq!(bubbles.len(), 12);
    assert_eq!(bubbles[0].field_label, "q1");
    assert_eq!(bubbles[3].value, "D");
    assert_eq!(bubbles[4].field_label, "q2");
}
```

- [ ] **Step 2: Implement expansion**

`expand_template_bubbles(template)` should:

1. Validate identity and page size enough to avoid panics.
2. Iterate `template.regions`.
3. For `FieldSpec::StudentId` with `StudentIdType::OmrNumber`, require `grid.layout` is `Matrix`.
4. For each column index and row index, create field label `studentId[{column}]`, value `row.to_string()`, center = origin + column gap + row gap.
5. For `FieldSpec::Question` with `question_type = Choice`, require `grid.layout` is `CustomRow`.
6. For each row and question offset, compute question number starting at `startNo`; for each option, compute bubble center by bubble layout direction/gap.
7. Convert center to ROI: `x = center.x - bubble.width / 2.0`, `y = center.y - bubble.height / 2.0`.
8. Reject ROI outside `document.pageSize`.

- [ ] **Step 3: Run layout tests**

Run:

```bash
rtk cargo test -p answer-sheet-engine layout::tests::expands_student_id_matrix_center_anchored_bubbles layout::tests::expands_choice_custom_rows
```

Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add crates/answer-sheet-engine/src/template.rs crates/answer-sheet-engine/src/layout.rs crates/answer-sheet-engine/src/lib.rs
git commit -m "feat: add ASTS 1.1 template model and layout expansion"
```

---

## Task 3: Update template lint and IO validation

**Files:**
- Modify: `crates/answer-sheet-engine/src/template_lint.rs`
- Modify: `crates/answer-sheet-engine/src/template_io.rs`
- Modify: `crates/answer-sheet-engine/tests/template_lint.rs`

- [ ] **Step 1: Replace lint tests**

Add tests for:

```rust
#[test]
fn valid_asts_1_1_template_has_no_lint_diagnostics() { ... }
#[test]
fn omr_question_without_grid_is_reported() { ... }
#[test]
fn threshold_empty_above_filled_is_reported() { ... }
#[test]
fn bubble_region_out_of_bounds_is_reported() { ... }
```

Expected diagnostic codes: `UnsupportedSchemaVersion`, `EmptyTemplateId`, `InvalidPageSize`, `InvalidRegionGeometry`, `MissingOmrGrid`, `InvalidGridLayout`, `InvalidBubbleSize`, `InvalidThreshold`, `BubbleRegionOutOfBounds`.

- [ ] **Step 2: Implement lint diagnostics**

Update `TemplateLintCode` to ASTS 1.1 codes and implement deterministic paths such as `/regions/0/field/grid`, `/regions/0/field/grid/threshold`, and `/regions/0/field/grid/bubble`.

- [ ] **Step 3: Update template_io tests**

Change `valid_template_json()` in `template_io.rs` tests to a minimal ASTS 1.1 JSON with one OCR name region and one OMR question region.

- [ ] **Step 4: Run tests**

```bash
rtk cargo test -p answer-sheet-engine template_lint template_io
```

Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add crates/answer-sheet-engine/src/template_lint.rs crates/answer-sheet-engine/src/template_io.rs crates/answer-sheet-engine/tests/template_lint.rs
git commit -m "feat: lint ASTS 1.1 answer sheet templates"
```

---

## Task 4: Update JSON Schema and schema tests

**Files:**
- Modify: `docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json`
- Modify: `crates/answer-sheet-engine/tests/template_schema.rs`

- [ ] **Step 1: Update schema tests**

Assert root required keys are `schemaVersion`, `template`, `document`, `regions`. Assert defs include `fieldSpec`, `omrGridSpec`, `gridLayoutSpec`, and enums contain `STUDENT_ID`, `QUESTION`, `SCORE`, `MATRIX`, `CUSTOM_ROW`.

- [ ] **Step 2: Replace JSON Schema**

Write a draft 2020-12 schema for ASTS 1.1 with `additionalProperties: false` on key objects and required OMR grid fields.

- [ ] **Step 3: Run schema tests**

```bash
rtk cargo test -p answer-sheet-engine --test template_schema
```

Expected: PASS.

- [ ] **Step 4: Commit**

```bash
git add docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json crates/answer-sheet-engine/tests/template_schema.rs
git commit -m "docs: update answer sheet template schema to ASTS 1.1"
```

---

## Task 5: Update service example and verify workspace

**Files:**
- Modify: `services/vision-service/examples/template-spec.json`
- Modify service tests only if they explicitly assert old ASTS 1.0 `question` or `recognition.omr` shape.

- [ ] **Step 1: Update `template-spec.json` spec payload**

Ensure embedded `data.spec` uses `schemaVersion: "1.1"`, `render`, `calibration.markers`, and region `field` objects. Do not edit `services/vision-service/Cargo.toml` or `services/vision-service/config/vision-service.toml`.

- [ ] **Step 2: Run targeted tests**

```bash
rtk cargo test -p answer-sheet-engine
rtk cargo test -p vision-service region_recognition_example_json_is_valid_omrchecker_style_pt_template
```

Expected: answer-sheet-engine PASS. Vision-service may require existing template-first API tests to be updated if they consume the example directly.

- [ ] **Step 3: Run formatting**

```bash
rtk cargo fmt --all
```

Expected: no errors.

- [ ] **Step 4: Final status and commit**

```bash
rtk git status --short
rtk git diff --stat
git add services/vision-service/examples/template-spec.json
git commit -m "test: update vision template example to ASTS 1.1"
```

Only include files changed by this task. Leave pre-existing user edits untouched.

---

## Self-review

Spec coverage:

- ASTS 1.1 root model: Task 1.
- Render and calibration marker fields: Task 1 and Task 4.
- FieldSpec variants: Task 1 and Task 3.
- MATRIX and CUSTOM_ROW expansion: Task 2.
- Lint and validation: Task 3.
- JSON Schema: Task 4.
- Service example verification: Task 5.

No placeholders remain. Type names used by later tasks are introduced in Task 1. The plan intentionally keeps marker detection out of scope while retaining marker metadata in the model.
