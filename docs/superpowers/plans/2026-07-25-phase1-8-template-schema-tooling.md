# Phase 1.8 Template Schema and Tooling Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a stable answer-sheet template contract with JSON Schema, deterministic lint diagnostics, and a minimal template-check CLI.

**Architecture:** Keep `answer-sheet-engine` as the source of truth for template DTOs and semantic validation. Add a thin `template-tools` binary crate that delegates to `answer-sheet-engine` and emits stable line-oriented diagnostics. Keep `omr-engine` independent from schema tooling, CLI crates, OCR, and answer-sheet business concepts.

**Tech Stack:** Rust 2021 workspace, `serde`, `serde_json`, existing `fusion-core` error model, hand-written JSON Schema, standard-library CLI parsing.

---

## Scope Rules

- Keep production runtime input as `template.json + PNG/JPEG image`.
- Do not add OCR regions, teacher UI, database models, scoring, PDF ingestion, HTTP API work, or automatic coordinate annotation.
- Do not add `answer-sheet-engine`, `ocr-runtime`, or `template-tools` as dependencies of `omr-engine`.
- Prefer stable machine-readable lint codes over free-form runtime errors.
- Commit after each coherent task.

## File Structure

- Create `docs/20-modules/answer-sheet-engine/README.md`: module overview and links to schema and handoff docs.
- Create `docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json`: public JSON Schema for current `AnswerSheetTemplate` shape.
- Create `docs/20-modules/answer-sheet-engine/template-handoff.md`: external app to runtime contract.
- Create `docs/30-phases/phase1-8-template-schema-tooling/design.md`: phase-local link to the approved design spec.
- Modify `docs/README.md`: link Phase 1.8 plan and module docs.
- Create `crates/answer-sheet-engine/src/template_lint.rs`: lint diagnostics, severity, stable codes, and semantic checks.
- Modify `crates/answer-sheet-engine/src/lib.rs`: export `template_lint`.
- Modify `crates/answer-sheet-engine/src/template_io.rs`: reject lint errors during loading while preserving warning-only templates.
- Create `crates/answer-sheet-engine/tests/template_schema.rs`: schema JSON smoke tests.
- Create `crates/answer-sheet-engine/tests/template_lint.rs`: public lint API integration tests.
- Create `crates/template-tools/Cargo.toml`: binary crate manifest.
- Create `crates/template-tools/src/main.rs`: `check <template.json>` CLI.
- Create `crates/template-tools/tests/check_cli.rs`: CLI exit-code and output tests.
- Modify root `Cargo.toml`: add `crates/template-tools` as workspace member.

## Task 1: Publish module docs and JSON Schema

**Files:**
- Create: `docs/20-modules/answer-sheet-engine/README.md`
- Create: `docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json`
- Create: `docs/20-modules/answer-sheet-engine/template-handoff.md`
- Create: `docs/30-phases/phase1-8-template-schema-tooling/design.md`
- Modify: `docs/README.md`
- Test: `crates/answer-sheet-engine/tests/template_schema.rs`

- [ ] **Step 1: Write failing schema smoke tests**

Create `crates/answer-sheet-engine/tests/template_schema.rs`:

```rust
use serde_json::Value;

fn schema() -> Value {
    let text = include_str!("../../../docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json");
    serde_json::from_str(text).expect("schema is valid JSON")
}

#[test]
fn answer_sheet_template_schema_declares_root_contract() {
    let schema = schema();
    assert_eq!(schema["$schema"], "https://json-schema.org/draft/2020-12/schema");
    assert_eq!(schema["title"], "EduFusion AnswerSheetTemplate");

    let required = schema["required"].as_array().expect("required array");
    for key in [
        "template_id",
        "version",
        "page",
        "defaults",
        "field_blocks",
        "output_columns",
    ] {
        assert!(required.iter().any(|value| value == key), "missing required key {key}");
    }
}

#[test]
fn answer_sheet_template_schema_keeps_public_enums_stable() {
    let schema = schema();
    let field_type_enum = schema["$defs"]["fieldBlock"]["properties"]["field_type"]["enum"]
        .as_array()
        .expect("field_type enum");
    for variant in ["single_choice", "multiple_choice", "digit_bubbles", "custom_bubbles"] {
        assert!(
            field_type_enum.iter().any(|value| value == variant),
            "missing field_type variant {variant}"
        );
    }

    let direction_enum = schema["$defs"]["fieldBlock"]["properties"]["direction"]["enum"]
        .as_array()
        .expect("direction enum");
    for variant in ["horizontal", "vertical"] {
        assert!(
            direction_enum.iter().any(|value| value == variant),
            "missing direction variant {variant}"
        );
    }
}
```

- [ ] **Step 2: Run schema smoke tests and confirm RED**

Run:

```bash
rtk cargo test -p answer-sheet-engine --test template_schema
```

Expected: FAIL because `answer-sheet-template.schema.json` does not exist.

- [ ] **Step 3: Create JSON Schema**

Create `docs/20-modules/answer-sheet-engine/answer-sheet-template.schema.json`:

```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "$id": "https://github.com/1jehuang/edu-fusion/schemas/answer-sheet-template.schema.json",
  "title": "EduFusion AnswerSheetTemplate",
  "type": "object",
  "additionalProperties": false,
  "required": ["template_id", "version", "page", "defaults", "field_blocks", "output_columns"],
  "properties": {
    "template_id": { "type": "string", "minLength": 1 },
    "version": { "type": "string", "minLength": 1 },
    "page": { "$ref": "#/$defs/imageSize" },
    "defaults": { "$ref": "#/$defs/templateDefaults" },
    "field_blocks": {
      "type": "array",
      "minItems": 1,
      "items": { "$ref": "#/$defs/fieldBlock" }
    },
    "output_columns": {
      "type": "array",
      "items": { "type": "string" }
    }
  },
  "$defs": {
    "imageSize": {
      "type": "object",
      "additionalProperties": false,
      "required": ["width", "height"],
      "properties": {
        "width": { "type": "integer", "minimum": 1 },
        "height": { "type": "integer", "minimum": 1 }
      }
    },
    "point": {
      "type": "object",
      "additionalProperties": false,
      "required": ["x", "y"],
      "properties": {
        "x": { "type": "number" },
        "y": { "type": "number" }
      }
    },
    "gap": {
      "type": "object",
      "additionalProperties": false,
      "required": ["x", "y"],
      "properties": {
        "x": { "type": "number", "minimum": 0 },
        "y": { "type": "number", "minimum": 0 }
      }
    },
    "bubbleSize": {
      "type": "object",
      "additionalProperties": false,
      "required": ["width", "height"],
      "properties": {
        "width": { "type": "number", "exclusiveMinimum": 0 },
        "height": { "type": "number", "exclusiveMinimum": 0 }
      }
    },
    "templateDefaults": {
      "type": "object",
      "additionalProperties": false,
      "required": ["bubble_width", "bubble_height", "empty_value"],
      "properties": {
        "bubble_width": { "type": "number", "exclusiveMinimum": 0 },
        "bubble_height": { "type": "number", "exclusiveMinimum": 0 },
        "empty_value": { "type": "string" }
      }
    },
    "fieldBlock": {
      "type": "object",
      "additionalProperties": false,
      "required": [
        "block_id",
        "field_type",
        "field_labels",
        "bubble_values",
        "origin",
        "bubble_gap",
        "label_gap",
        "direction",
        "bubble_size"
      ],
      "properties": {
        "block_id": { "type": "string", "minLength": 1 },
        "field_type": {
          "type": "string",
          "enum": ["single_choice", "multiple_choice", "digit_bubbles", "custom_bubbles"]
        },
        "field_labels": {
          "type": "array",
          "minItems": 1,
          "items": { "type": "string", "minLength": 1 }
        },
        "bubble_values": {
          "type": "array",
          "minItems": 1,
          "items": { "type": "string", "minLength": 1 }
        },
        "origin": { "$ref": "#/$defs/point" },
        "bubble_gap": { "$ref": "#/$defs/gap" },
        "label_gap": { "$ref": "#/$defs/gap" },
        "direction": {
          "type": "string",
          "enum": ["horizontal", "vertical"]
        },
        "bubble_size": {
          "anyOf": [
            { "$ref": "#/$defs/bubbleSize" },
            { "type": "null" }
          ]
        }
      }
    }
  }
}
```

- [ ] **Step 4: Create module documentation**

Create `docs/20-modules/answer-sheet-engine/README.md`:

```markdown
# Answer Sheet Engine

`answer-sheet-engine` owns answer-sheet template DTOs, field-block expansion, answer aggregation, template JSON loading, and Phase 1.8 template linting.

## Public template contract

- AnswerSheetTemplate JSON Schema: `answer-sheet-template.schema.json`
- Template handoff contract: `template-handoff.md`

The production runtime handoff remains `template.json + PNG/JPEG image`. Template coordinates are owned by the caller and expressed in normalized image pixel space.
```

Create `docs/20-modules/answer-sheet-engine/template-handoff.md`:

```markdown
# Answer Sheet Template Handoff Contract

External applications own template authoring and coordinate generation. EduFusion owns deterministic validation, expansion, and recognition.

## Caller responsibilities

1. Generate an `AnswerSheetTemplate` JSON file that matches `answer-sheet-template.schema.json`.
2. Provide coordinates in normalized image pixel space.
3. Keep `template_id` and `version` stable for audit and regression.
4. Run schema validation and `template-tools check` before recognition.
5. Send production recognition as `template.json + PNG/JPEG image`.

## Runtime responsibilities

1. Parse and validate template JSON.
2. Expand field blocks into bubble regions deterministically.
3. Reject invalid geometry before OMR sampling.
4. Return structured recognition output without mutating the template.

Development-only PDF rendering and overlay tooling are not part of the production handoff.
```

Create `docs/30-phases/phase1-8-template-schema-tooling/design.md`:

```markdown
# Phase 1.8 Template Schema and Tooling

The approved design lives at `docs/superpowers/specs/2026-07-25-phase1-8-template-schema-tooling-design.md`.
```

- [ ] **Step 5: Link docs index**

Modify `docs/README.md`:

```markdown
- Phase 1.8 Template Schema and Tooling Design: `superpowers/specs/2026-07-25-phase1-8-template-schema-tooling-design.md`
- Phase 1.8 Template Schema and Tooling Implementation Plan: `superpowers/plans/2026-07-25-phase1-8-template-schema-tooling.md`
- Answer Sheet Engine: `20-modules/answer-sheet-engine/README.md`
```

Place the phase links in the phase design section and the module link in the module design section.

- [ ] **Step 6: Run schema smoke tests and doc link check**

Run:

```bash
rtk cargo test -p answer-sheet-engine --test template_schema
python3 - <<'PY'
from pathlib import Path
import re, sys
root = Path('docs')
errors = []
for md in root.rglob('*.md'):
    text = md.read_text(encoding='utf-8')
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path = target.split('#', 1)[0]
        if not path:
            continue
        resolved = (md.parent / path).resolve()
        if not resolved.exists():
            errors.append(f'{md}:{match.start()}: missing {target}')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: schema tests pass and `markdown_links=ok`.

- [ ] **Step 7: Commit Task 1**

```bash
rtk git add docs/20-modules/answer-sheet-engine docs/30-phases/phase1-8-template-schema-tooling docs/README.md crates/answer-sheet-engine/tests/template_schema.rs
rtk git commit -m "docs: publish answer sheet template schema"
```

## Task 2: Add template lint diagnostics API

**Files:**
- Create: `crates/answer-sheet-engine/src/template_lint.rs`
- Modify: `crates/answer-sheet-engine/src/lib.rs`
- Test: `crates/answer-sheet-engine/tests/template_lint.rs`

- [ ] **Step 1: Write failing lint API tests**

Create `crates/answer-sheet-engine/tests/template_lint.rs`:

```rust
use answer_sheet_engine::template::{
    AnswerSheetTemplate, BubbleDirection, BubbleSize, FieldBlock, FieldType, Gap, TemplateDefaults,
};
use answer_sheet_engine::template_lint::{lint_template, TemplateLintCode, TemplateLintSeverity};
use fusion_core::{ImageSize, Point};

fn valid_template() -> AnswerSheetTemplate {
    AnswerSheetTemplate {
        template_id: "lint-valid-v1".to_string(),
        version: "1.0.0".to_string(),
        page: ImageSize { width: 120, height: 100 },
        defaults: TemplateDefaults {
            bubble_width: 10.0,
            bubble_height: 10.0,
            empty_value: "".to_string(),
        },
        field_blocks: vec![FieldBlock {
            block_id: "choice_block".to_string(),
            field_type: FieldType::SingleChoice,
            field_labels: vec!["q1..2".to_string()],
            bubble_values: vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()],
            origin: Point { x: 10.0, y: 10.0 },
            bubble_gap: Gap { x: 12.0, y: 0.0 },
            label_gap: Gap { x: 0.0, y: 20.0 },
            direction: BubbleDirection::Horizontal,
            bubble_size: Some(BubbleSize { width: 8.0, height: 8.0 }),
        }],
        output_columns: vec!["q1".to_string(), "q2".to_string()],
    }
}

#[test]
fn valid_template_has_no_lint_diagnostics() {
    let diagnostics = lint_template(&valid_template());
    assert!(diagnostics.is_empty(), "unexpected diagnostics: {diagnostics:?}");
}

#[test]
fn duplicate_field_labels_are_reported_with_stable_code_and_path() {
    let mut template = valid_template();
    template.field_blocks[0].field_labels = vec!["q1".to_string(), "q1".to_string()];

    let diagnostics = lint_template(&template);

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == TemplateLintCode::DuplicateFieldLabel
            && diagnostic.severity == TemplateLintSeverity::Error
            && diagnostic.path == "/field_blocks/0/field_labels/1"
            && diagnostic.message.contains("q1")
    }), "diagnostics: {diagnostics:?}");
}

#[test]
fn invalid_geometry_is_reported_without_panicking() {
    let mut template = valid_template();
    template.field_blocks[0].bubble_size = Some(BubbleSize { width: 0.0, height: 8.0 });

    let diagnostics = lint_template(&template);

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == TemplateLintCode::InvalidBubbleSize
            && diagnostic.path == "/field_blocks/0/bubble_size"
    }), "diagnostics: {diagnostics:?}");
}

#[test]
fn out_of_bounds_expanded_bubbles_are_reported() {
    let mut template = valid_template();
    template.field_blocks[0].origin.x = 118.0;

    let diagnostics = lint_template(&template);

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == TemplateLintCode::BubbleRegionOutOfBounds
            && diagnostic.path == "/field_blocks/0"
    }), "diagnostics: {diagnostics:?}");
}

#[test]
fn invalid_ranges_are_reported() {
    let mut template = valid_template();
    template.field_blocks[0].field_labels = vec!["q5..3".to_string()];

    let diagnostics = lint_template(&template);

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == TemplateLintCode::InvalidRange
            && diagnostic.path == "/field_blocks/0/field_labels/0"
    }), "diagnostics: {diagnostics:?}");
}

#[test]
fn output_column_mismatches_are_warnings() {
    let mut template = valid_template();
    template.output_columns = vec!["q1".to_string(), "ghost".to_string()];

    let diagnostics = lint_template(&template);

    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == TemplateLintCode::UnusedOutputColumn
            && diagnostic.severity == TemplateLintSeverity::Warning
            && diagnostic.path == "/output_columns/1"
    }), "diagnostics: {diagnostics:?}");
    assert!(diagnostics.iter().any(|diagnostic| {
        diagnostic.code == TemplateLintCode::MissingOutputColumn
            && diagnostic.severity == TemplateLintSeverity::Warning
            && diagnostic.path == "/output_columns"
    }), "diagnostics: {diagnostics:?}");
}
```

- [ ] **Step 2: Run tests and confirm RED**

Run:

```bash
rtk cargo test -p answer-sheet-engine --test template_lint
```

Expected: FAIL because `template_lint` module does not exist.

- [ ] **Step 3: Export module**

Modify `crates/answer-sheet-engine/src/lib.rs`:

```rust
pub mod template_lint;
```

Add it next to `template_io`.

- [ ] **Step 4: Implement diagnostic types and lint API**

Create `crates/answer-sheet-engine/src/template_lint.rs` with these public types and functions:

```rust
use crate::field_range::expand_field_labels;
use crate::template::{AnswerSheetTemplate, BubbleDirection, BubbleSize, FieldBlock, FieldType};
use fusion_core::Region;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLintSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TemplateLintCode {
    EmptyTemplateId,
    EmptyVersion,
    InvalidPageSize,
    InvalidDefaultBubbleSize,
    EmptyFieldBlockId,
    DuplicateFieldBlockId,
    EmptyFieldLabels,
    EmptyFieldLabel,
    DuplicateFieldLabel,
    EmptyBubbleValues,
    EmptyBubbleValue,
    DuplicateBubbleValue,
    InvalidGap,
    InvalidBubbleSize,
    InvalidBubbleRegion,
    BubbleRegionOutOfBounds,
    InvalidRange,
    InconsistentChoiceDefinition,
    UnusedOutputColumn,
    MissingOutputColumn,
    DigitFieldNonDigitValue,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TemplateLintDiagnostic {
    pub code: TemplateLintCode,
    pub severity: TemplateLintSeverity,
    pub path: String,
    pub message: String,
}

impl TemplateLintDiagnostic {
    fn error(code: TemplateLintCode, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code, severity: TemplateLintSeverity::Error, path: path.into(), message: message.into() }
    }

    fn warning(code: TemplateLintCode, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code, severity: TemplateLintSeverity::Warning, path: path.into(), message: message.into() }
    }
}

pub fn lint_template(template: &AnswerSheetTemplate) -> Vec<TemplateLintDiagnostic> {
    let mut diagnostics = Vec::new();
    lint_template_identity(template, &mut diagnostics);
    lint_blocks(template, &mut diagnostics);
    lint_output_columns(template, &mut diagnostics);
    diagnostics
}

pub fn lint_errors(diagnostics: &[TemplateLintDiagnostic]) -> Vec<&TemplateLintDiagnostic> {
    diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == TemplateLintSeverity::Error)
        .collect()
}
```

Then add private helpers for identity, blocks, ranges, bubble geometry, and output columns. Keep helper code deterministic by iterating in template order and sorting any derived sets before emitting diagnostics.

- [ ] **Step 5: Implement helper behavior**

The implementation must satisfy these exact rules:

```rust
fn lint_template_identity(template: &AnswerSheetTemplate, diagnostics: &mut Vec<TemplateLintDiagnostic>) {
    if template.template_id.trim().is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyTemplateId,
            "/template_id",
            "template_id must not be empty",
        ));
    }
    if template.version.trim().is_empty() {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::EmptyVersion,
            "/version",
            "version must not be empty",
        ));
    }
    if template.page.width == 0 || template.page.height == 0 {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidPageSize,
            "/page",
            "page width and height must be greater than zero",
        ));
    }
    if !template.defaults.bubble_width.is_finite()
        || !template.defaults.bubble_height.is_finite()
        || template.defaults.bubble_width <= 0.0
        || template.defaults.bubble_height <= 0.0
    {
        diagnostics.push(TemplateLintDiagnostic::error(
            TemplateLintCode::InvalidDefaultBubbleSize,
            "/defaults",
            "default bubble dimensions must be finite and greater than zero",
        ));
    }
}
```

For each field block:

- blank `block_id` emits `empty_field_block_id` at `/field_blocks/{i}/block_id`.
- repeated `block_id` emits `duplicate_field_block_id` at `/field_blocks/{i}/block_id`.
- empty `field_labels` emits `empty_field_labels` at `/field_blocks/{i}/field_labels`.
- blank field label emits `empty_field_label` at `/field_blocks/{i}/field_labels/{j}`.
- range expansion failure emits `invalid_range` at the first label path in that block.
- repeated expanded label emits `duplicate_field_label` at the repeated label path if available, otherwise the block `field_labels` path.
- empty `bubble_values` emits `empty_bubble_values` at `/field_blocks/{i}/bubble_values`.
- blank bubble value emits `empty_bubble_value` at `/field_blocks/{i}/bubble_values/{j}`.
- repeated bubble value emits `duplicate_bubble_value` at `/field_blocks/{i}/bubble_values/{j}`.
- non-finite or negative gaps emit `invalid_gap` at the exact gap path.
- invalid block bubble size emits `invalid_bubble_size` at `/field_blocks/{i}/bubble_size`.
- a failed `Region::new` emits `invalid_bubble_region` at `/field_blocks/{i}`.
- a valid region that does not fit the page emits `bubble_region_out_of_bounds` at `/field_blocks/{i}`.
- `single_choice` or `multiple_choice` with fewer than two unique values emits `inconsistent_choice_definition` at `/field_blocks/{i}/bubble_values`.
- `digit_bubbles` values that are not exactly one ASCII digit emit `digit_field_non_digit_value` warnings at the value path.

For output columns:

- output columns not present in expanded labels emit `unused_output_column` warnings at `/output_columns/{i}`.
- expanded labels not present in output columns emit `missing_output_column` warnings at `/output_columns`.

- [ ] **Step 6: Run lint API tests**

Run:

```bash
rtk cargo test -p answer-sheet-engine --test template_lint
rtk cargo test -p answer-sheet-engine
```

Expected: all pass.

- [ ] **Step 7: Commit Task 2**

```bash
rtk git add crates/answer-sheet-engine/src/lib.rs crates/answer-sheet-engine/src/template_lint.rs crates/answer-sheet-engine/tests/template_lint.rs
rtk git commit -m "feat: add answer sheet template lint diagnostics"
```

## Task 3: Route template loading through lint errors

**Files:**
- Modify: `crates/answer-sheet-engine/src/template_io.rs`
- Test: `crates/answer-sheet-engine/src/template_io.rs`

- [ ] **Step 1: Add failing warning-only loader test**

Add this test to `crates/answer-sheet-engine/src/template_io.rs` tests:

```rust
#[test]
fn loads_template_with_warning_only_lint_diagnostics() {
    let warning_only = valid_template_json().replace(
        "\"output_columns\": [\"q1\"]",
        "\"output_columns\": [\"q1\", \"ghost\"]",
    );

    let template = load_template_json_str(&warning_only)
        .expect("warning-only lint diagnostics should not fail loading");

    assert_eq!(template.output_columns, vec!["q1", "ghost"]);
}
```

- [ ] **Step 2: Add failing lint-error loader test**

Add this test to the same module:

```rust
#[test]
fn rejects_template_with_lint_error_code() {
    let invalid = valid_template_json().replace(
        "\"field_labels\": [\"q1\"]",
        "\"field_labels\": [\"q1\", \"q1\"]",
    );

    let error = load_template_json_str(&invalid).expect_err("duplicate field labels fail loading");

    assert!(error.message().contains("duplicate_field_label"));
    assert!(error.message().contains("/field_blocks/0/field_labels/1"));
}
```

- [ ] **Step 3: Run tests and confirm RED**

Run:

```bash
rtk cargo test -p answer-sheet-engine template_io::tests::loads_template_with_warning_only_lint_diagnostics template_io::tests::rejects_template_with_lint_error_code
```

Expected: at least `rejects_template_with_lint_error_code` fails because loader does not use lint codes yet.

- [ ] **Step 4: Update `validate_loaded_template`**

Modify `crates/answer-sheet-engine/src/template_io.rs`:

```rust
use crate::template_lint::{lint_errors, lint_template};
```

Change `validate_loaded_template` to:

```rust
fn validate_loaded_template(template: AnswerSheetTemplate) -> FusionResult<AnswerSheetTemplate> {
    let diagnostics = lint_template(&template);
    let errors = lint_errors(&diagnostics);
    if let Some(first) = errors.first() {
        return Err(FusionError::template_invalid(format!(
            "template lint error {:?} at {}: {}",
            first.code, first.path, first.message
        )));
    }
    expand_template_bubbles(&template)?;
    Ok(template)
}
```

- [ ] **Step 5: Run loader and crate tests**

Run:

```bash
rtk cargo test -p answer-sheet-engine template_io::tests::loads_template_with_warning_only_lint_diagnostics template_io::tests::rejects_template_with_lint_error_code
rtk cargo test -p answer-sheet-engine
```

Expected: all pass.

- [ ] **Step 6: Commit Task 3**

```bash
rtk git add crates/answer-sheet-engine/src/template_io.rs
rtk git commit -m "feat: validate templates with lint diagnostics"
```

## Task 4: Add minimal `template-tools check` CLI

**Files:**
- Modify: `Cargo.toml`
- Create: `crates/template-tools/Cargo.toml`
- Create: `crates/template-tools/src/main.rs`
- Test: `crates/template-tools/tests/check_cli.rs`

- [ ] **Step 1: Add workspace member and crate manifest**

Modify root `Cargo.toml` members:

```toml
members = [
    "crates/fusion-core",
    "crates/omr-engine",
    "crates/answer-sheet-engine",
    "crates/ocr-runtime",
    "crates/exam-runtime",
    "crates/fusion-api",
    "crates/fusion-sdk",
    "crates/template-tools",
]
```

Create `crates/template-tools/Cargo.toml`:

```toml
[package]
name = "template-tools"
version = "0.1.0"
edition.workspace = true
license.workspace = true
repository.workspace = true

[dependencies]
answer-sheet-engine = { path = "../answer-sheet-engine" }
serde_json = { workspace = true }

[lints]
workspace = true
```

- [ ] **Step 2: Write failing CLI tests**

Create `crates/template-tools/tests/check_cli.rs`:

```rust
use std::fs;
use std::process::Command;

fn real_template_path() -> String {
    format!(
        "{}/../../fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json",
        env!("CARGO_MANIFEST_DIR")
    )
}

fn unique_temp_path(name: &str) -> std::path::PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "edufusion-template-tools-{}-{name}.json",
        std::process::id()
    ));
    path
}

#[test]
fn check_command_accepts_real_template_fixture() {
    let output = Command::new(env!("CARGO_BIN_EXE_template-tools"))
        .args(["check", &real_template_path()])
        .output()
        .expect("run template-tools");

    assert!(output.status.success(), "status: {:?}, stderr: {}", output.status.code(), String::from_utf8_lossy(&output.stderr));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("template_check=ok"), "stdout: {stdout}");
    assert!(stdout.contains("errors=0"), "stdout: {stdout}");
}

#[test]
fn check_command_returns_one_for_lint_errors() {
    let path = unique_temp_path("duplicate-label");
    fs::write(
        &path,
        r#"{
          "template_id": "bad-template",
          "version": "1.0.0",
          "page": { "width": 80, "height": 80 },
          "defaults": { "bubble_width": 10.0, "bubble_height": 10.0, "empty_value": "" },
          "field_blocks": [{
            "block_id": "choice_block",
            "field_type": "single_choice",
            "field_labels": ["q1", "q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 12.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#,
    )
    .expect("write bad template");

    let output = Command::new(env!("CARGO_BIN_EXE_template-tools"))
        .args(["check", path.to_str().expect("utf8 path")])
        .output()
        .expect("run template-tools");
    fs::remove_file(&path).expect("remove bad template");

    assert_eq!(output.status.code(), Some(1));
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("error duplicate_field_label /field_blocks/0/field_labels/1"), "stdout: {stdout}");
}

#[test]
fn check_command_returns_two_for_usage_errors() {
    let output = Command::new(env!("CARGO_BIN_EXE_template-tools"))
        .output()
        .expect("run template-tools");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("usage: template-tools check <template.json>"), "stderr: {stderr}");
}
```

- [ ] **Step 3: Run CLI tests and confirm RED**

Run:

```bash
rtk cargo test -p template-tools --test check_cli
```

Expected: FAIL because `src/main.rs` does not exist.

- [ ] **Step 4: Implement CLI**

Create `crates/template-tools/src/main.rs`:

```rust
use answer_sheet_engine::template::AnswerSheetTemplate;
use answer_sheet_engine::template_lint::{lint_template, TemplateLintCode, TemplateLintDiagnostic, TemplateLintSeverity};
use std::env;
use std::fs;
use std::process::ExitCode;

fn main() -> ExitCode {
    match run(env::args().skip(1).collect()) {
        Ok(code) => code,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(2)
        }
    }
}

fn run(args: Vec<String>) -> Result<ExitCode, String> {
    if args.len() != 2 || args[0] != "check" {
        return Err("usage: template-tools check <template.json>".to_string());
    }

    let path = &args[1];
    let json = fs::read_to_string(path)
        .map_err(|error| format!("template file {path} could not be read: {error}"))?;
    let template: AnswerSheetTemplate = serde_json::from_str(&json)
        .map_err(|error| format!("template JSON could not be parsed: {error}"))?;

    let diagnostics = lint_template(&template);
    for diagnostic in &diagnostics {
        println!("{}", format_diagnostic(diagnostic));
    }

    let errors = diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.severity == TemplateLintSeverity::Error)
        .count();
    let warnings = diagnostics.len() - errors;

    if errors == 0 {
        println!("template_check=ok path={path} errors=0 warnings={warnings}");
        Ok(ExitCode::SUCCESS)
    } else {
        println!("template_check=failed path={path} errors={errors} warnings={warnings}");
        Ok(ExitCode::from(1))
    }
}

fn format_diagnostic(diagnostic: &TemplateLintDiagnostic) -> String {
    format!(
        "{} {} {} {}",
        severity_name(&diagnostic.severity),
        code_name(&diagnostic.code),
        diagnostic.path,
        diagnostic.message
    )
}

fn severity_name(severity: &TemplateLintSeverity) -> &'static str {
    match severity {
        TemplateLintSeverity::Error => "error",
        TemplateLintSeverity::Warning => "warning",
    }
}

fn code_name(code: &TemplateLintCode) -> &'static str {
    match code {
        TemplateLintCode::EmptyTemplateId => "empty_template_id",
        TemplateLintCode::EmptyVersion => "empty_version",
        TemplateLintCode::InvalidPageSize => "invalid_page_size",
        TemplateLintCode::InvalidDefaultBubbleSize => "invalid_default_bubble_size",
        TemplateLintCode::EmptyFieldBlockId => "empty_field_block_id",
        TemplateLintCode::DuplicateFieldBlockId => "duplicate_field_block_id",
        TemplateLintCode::EmptyFieldLabels => "empty_field_labels",
        TemplateLintCode::EmptyFieldLabel => "empty_field_label",
        TemplateLintCode::DuplicateFieldLabel => "duplicate_field_label",
        TemplateLintCode::EmptyBubbleValues => "empty_bubble_values",
        TemplateLintCode::EmptyBubbleValue => "empty_bubble_value",
        TemplateLintCode::DuplicateBubbleValue => "duplicate_bubble_value",
        TemplateLintCode::InvalidGap => "invalid_gap",
        TemplateLintCode::InvalidBubbleSize => "invalid_bubble_size",
        TemplateLintCode::InvalidBubbleRegion => "invalid_bubble_region",
        TemplateLintCode::BubbleRegionOutOfBounds => "bubble_region_out_of_bounds",
        TemplateLintCode::InvalidRange => "invalid_range",
        TemplateLintCode::InconsistentChoiceDefinition => "inconsistent_choice_definition",
        TemplateLintCode::UnusedOutputColumn => "unused_output_column",
        TemplateLintCode::MissingOutputColumn => "missing_output_column",
        TemplateLintCode::DigitFieldNonDigitValue => "digit_field_non_digit_value",
    }
}
```

- [ ] **Step 5: Run CLI tests**

Run:

```bash
rtk cargo test -p template-tools --test check_cli
rtk cargo run -p template-tools -- check fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json
```

Expected: CLI tests pass and command prints `template_check=ok`.

- [ ] **Step 6: Commit Task 4**

```bash
rtk git add Cargo.toml Cargo.lock crates/template-tools
rtk git commit -m "feat: add template check cli"
```

## Task 5: Final verification and boundary gates

**Files:**
- Modify only if previous tasks uncovered verification gaps.

- [ ] **Step 1: Run formatting**

Run:

```bash
rtk cargo fmt --check
```

Expected: PASS. If it fails, run `rtk cargo fmt`, then repeat this step.

- [ ] **Step 2: Run targeted test suites**

Run:

```bash
rtk cargo test -p answer-sheet-engine --test template_schema
rtk cargo test -p answer-sheet-engine --test template_lint
rtk cargo test -p template-tools --test check_cli
rtk cargo test -p answer-sheet-engine
rtk cargo test -p template-tools
```

Expected: all pass.

- [ ] **Step 3: Run real fixture gates**

Run:

```bash
rtk cargo test -p exam-runtime --test real_answer_sheet_fixture
rtk cargo run -p template-tools -- check fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json
```

Expected: real fixture tests pass and CLI prints `template_check=ok`.

- [ ] **Step 4: Run workspace tests**

Run:

```bash
rtk cargo test --workspace
```

Expected: all workspace tests pass.

- [ ] **Step 5: Prove dependency boundaries**

Run:

```bash
rtk cargo metadata --format-version 1 --no-deps > /tmp/edufusion-metadata.json
python3 - <<'PY'
import json
from pathlib import Path
metadata = json.loads(Path('/tmp/edufusion-metadata.json').read_text())
packages = {pkg['name']: pkg for pkg in metadata['packages']}
def deps(name):
    return {dep['name'] for dep in packages[name]['dependencies']}
for forbidden in ['answer-sheet-engine', 'ocr-runtime', 'template-tools']:
    if forbidden in deps('omr-engine'):
        raise SystemExit(f'omr-engine must not depend on {forbidden}')
if 'answer-sheet-engine' not in deps('template-tools'):
    raise SystemExit('template-tools should depend on answer-sheet-engine')
print('template_tooling_dependency_boundary=ok')
PY
```

Expected: `template_tooling_dependency_boundary=ok`.

- [ ] **Step 6: Run markdown link check**

Run:

```bash
python3 - <<'PY'
from pathlib import Path
import re, sys
root = Path('docs')
errors = []
for md in root.rglob('*.md'):
    text = md.read_text(encoding='utf-8')
    for match in re.finditer(r'\[[^\]]+\]\(([^)]+)\)', text):
        target = match.group(1)
        if '://' in target or target.startswith('#') or target.startswith('mailto:'):
            continue
        path = target.split('#', 1)[0]
        if not path:
            continue
        resolved = (md.parent / path).resolve()
        if not resolved.exists():
            errors.append(f'{md}:{match.start()}: missing {target}')
if errors:
    print('\n'.join(errors))
    sys.exit(1)
print('markdown_links=ok')
PY
```

Expected: `markdown_links=ok`.

- [ ] **Step 7: Commit verification fixes if needed**

If final verification required changes, commit only those fixes:

```bash
rtk git status --short
rtk git add <changed-files>
rtk git commit -m "fix: close phase1.8 template tooling verification gaps"
```

Expected: no commit is needed if previous task commits already satisfy final verification.

## Final Review Checklist

Before claiming Phase 1.8 complete, verify every item below with command output or committed files:

- JSON Schema exists and is linked from module docs.
- `template_lint` exposes stable diagnostics and returns all deterministic diagnostics it can discover.
- Runtime template loading rejects lint errors and allows warning-only templates.
- `template-tools check` exits `0` for valid templates, `1` for lint errors, and `2` for usage/read/parse errors.
- Real answer-sheet fixture template passes the lint gate.
- Existing OMR and OCR tests still pass.
- Dependency metadata proves `omr-engine` does not depend on `answer-sheet-engine`, `ocr-runtime`, or `template-tools`.
- Working tree is clean after final commits.

## Two-Stage Review Handoff

After implementation and verification, request two read-only reviews:

1. **Spec compliance review:** Confirm Phase 1.8 scope, schema/tooling requirements, external handoff contract, and OMR/OCR boundary preservation.
2. **Code quality review:** Confirm idiomatic Rust, deterministic diagnostics, stable CLI output, maintainable linter structure, and sufficient tests.

Do not claim final completion until Critical and Important review findings are fixed or explicitly documented as non-blocking with evidence.
