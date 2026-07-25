# Phase 1.7 Task 8 App-Annotated Template Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Generate `real-answer-sheet-template.draft.json` and `real-answer-sheet-template.json` from a deterministic app-annotated-region baseline, without depending on OpenCV candidate detection quality.

**Architecture:** The fixture models the business contract where the application provides confirmed region annotations for identity, admission number, single-choice, multiple-choice, fill-in, and free-response regions. Phase 1.7 Task 8 commits only runtime-consumable template JSON fixtures. OpenCV remains an optional dev/compatibility aid and does not block template fixture generation.

**Tech Stack:** Rust workspace fixture schema in `answer-sheet-engine`, JSON fixtures, Python 3 for deterministic fixture generation and shape checks, existing `cargo test` verification.

---

## Scope Rules

- Runtime consumes application-owned template coordinates and PNG/JPEG images only.
- Do not add production PDF ingestion.
- Do not add `answer-sheet-engine` as an `omr-engine` dependency.
- Do not rely on OpenCV detection to produce the confirmed template.
- Include only machine-readable bubble fields in `AnswerSheetTemplate`; non-bubble regions such as name/class, fill-in, and free-response are represented in fixture metadata comments outside runtime template only if needed in later tasks. The current `AnswerSheetTemplate` schema has no non-bubble ROI fields.
- The confirmed template must be loadable and expandable by `answer-sheet-engine`.

## File Structure

- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json`  
  Draft runtime template generated from app-annotated regions and manual bubble grid measurements.

- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json`  
  Human-confirmed runtime template consumed by later regression tests.

- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-regions.json`  
  Fixture-only representation of the application-provided annotated regions. This documents the business handoff and is not loaded by runtime.

- Create: `fixtures/answer-sheets/real-samples/templates/README.md`  
  Documents that regions are app-owned, confirmed template is runtime-owned input, and OpenCV draft detection is optional.

- Optional temporary script only: use `python3 - <<'PY'` inline to generate deterministic JSON. Do not commit a generator unless repeated use becomes necessary.

---

### Task 8A: Record App-Provided Region Fixture Contract

**Files:**
- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-regions.json`
- Create: `fixtures/answer-sheets/real-samples/templates/README.md`

- [ ] **Step 1: Create templates directory and region contract fixture**

Run:

```bash
mkdir -p fixtures/answer-sheets/real-samples/templates
cat > fixtures/answer-sheets/real-samples/templates/real-answer-sheet-regions.json <<'JSON'
{
  "fixture_id": "real-answer-sheet-regions-v1",
  "version": "1.0.0",
  "source_image": "../rendered/answer-sheet-template-page1-200dpi.png",
  "page": { "width": 1654, "height": 2339 },
  "coordinate_space": "rendered PNG pixels at 200 DPI",
  "business_contract": "Application provides confirmed annotated regions before runtime recognition.",
  "regions": [
    {
      "region_id": "student_identity_region",
      "kind": "student_identity",
      "label": "姓名/班级信息区域",
      "rect": { "x": 90, "y": 165, "width": 760, "height": 120 },
      "runtime_template_mapping": "not represented in AnswerSheetTemplate v1; OCR/business extraction is out of Phase 1 runtime scope"
    },
    {
      "region_id": "admission_number_region",
      "kind": "digit_bubbles",
      "label": "准考证号区域",
      "rect": { "x": 1000, "y": 520, "width": 505, "height": 405 },
      "runtime_template_mapping": "field block admission_number_digits"
    },
    {
      "region_id": "single_choice_region",
      "kind": "single_choice",
      "label": "单选题区域",
      "rect": { "x": 95, "y": 1040, "width": 1015, "height": 170 },
      "runtime_template_mapping": "field blocks single_choice_1_15_left, single_choice_1_15_middle"
    },
    {
      "region_id": "multiple_choice_region",
      "kind": "multiple_choice",
      "label": "多选题区域",
      "rect": { "x": 90, "y": 1580, "width": 1035, "height": 230 },
      "runtime_template_mapping": "field blocks multiple_choice_1_9_left, multiple_choice_1_9_middle, multiple_choice_1_9_right"
    },
    {
      "region_id": "fill_in_region",
      "kind": "written_response",
      "label": "填空题区域",
      "rect": { "x": 85, "y": 1850, "width": 400, "height": 130 },
      "runtime_template_mapping": "not represented in AnswerSheetTemplate v1; manual/OCR extraction is out of Phase 1 runtime scope"
    },
    {
      "region_id": "free_response_region",
      "kind": "written_response",
      "label": "解答题区域",
      "rect": { "x": 80, "y": 380, "width": 1475, "height": 1575 },
      "runtime_template_mapping": "not represented in AnswerSheetTemplate v1; manual/OCR extraction is out of Phase 1 runtime scope"
    }
  ]
}
JSON
```

Expected: file exists and contains six region entries.

- [ ] **Step 2: Document template fixture boundary**

Run:

```bash
cat > fixtures/answer-sheets/real-samples/templates/README.md <<'MD'
# Real Answer-Sheet Template Fixtures

These fixtures model the production handoff boundary for Phase 1.7.

The application layer provides confirmed region annotations before recognition:

- 姓名/班级信息区域
- 准考证号区域
- 单选题区域
- 多选题区域
- 填空题区域
- 解答题区域

`real-answer-sheet-regions.json` records that region-level handoff for the rendered blank PNG coordinate space.

`real-answer-sheet-template.draft.json` and `real-answer-sheet-template.json` contain only runtime OMR bubble coordinates supported by `AnswerSheetTemplate` v1. Name/class, fill-in, and free-response areas are intentionally documented as regions but are not converted into runtime bubble fields.

OpenCV candidate detection is an optional development aid. The confirmed runtime fixture does not depend on OpenCV producing a complete grid.
MD
```

Expected: README explains app-owned regions and runtime scope.

- [ ] **Step 3: Validate region JSON shape**

Run:

```bash
python3 - <<'PY'
import json
from pathlib import Path
path = Path('fixtures/answer-sheets/real-samples/templates/real-answer-sheet-regions.json')
data = json.loads(path.read_text())
assert data['fixture_id'] == 'real-answer-sheet-regions-v1'
assert data['page'] == {'width': 1654, 'height': 2339}
regions = data['regions']
assert [r['kind'] for r in regions] == [
    'student_identity',
    'digit_bubbles',
    'single_choice',
    'multiple_choice',
    'written_response',
    'written_response',
]
for region in regions:
    rect = region['rect']
    assert rect['width'] > 0 and rect['height'] > 0
    assert rect['x'] >= 0 and rect['y'] >= 0
    assert rect['x'] + rect['width'] <= data['page']['width']
    assert rect['y'] + rect['height'] <= data['page']['height']
print('real_answer_sheet_regions=ok')
PY
```

Expected: prints `real_answer_sheet_regions=ok`.

- [ ] **Step 4: Commit Task 8A**

Run:

```bash
git add fixtures/answer-sheets/real-samples/templates/real-answer-sheet-regions.json \
  fixtures/answer-sheets/real-samples/templates/README.md
git commit -m "test: document real answer sheet annotated regions"
```

Expected: commit succeeds.

---

### Task 8B: Generate Draft and Confirmed Runtime Template JSON

**Files:**
- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json`
- Create: `fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json`

- [ ] **Step 1: Generate deterministic template JSON from measured bubble grids**

Run:

```bash
python3 - <<'PY'
import json
from pathlib import Path

page = {"width": 1654, "height": 2339}

# Coordinates are in rendered blank PNG pixels at 200 DPI.
# They are measured from visible bubble bounding boxes and represented as top-left ROIs.
template = {
    "template_id": "real-answer-sheet-v1",
    "version": "1.0.0",
    "page": page,
    "defaults": {
        "bubble_width": 42.0,
        "bubble_height": 26.0,
        "empty_value": ""
    },
    "field_blocks": [
        {
            "block_id": "admission_number_digits",
            "field_type": "digit_bubbles",
            "field_labels": ["admission_digit_1..9"],
            "bubble_values": ["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"],
            "origin": {"x": 1004.0, "y": 557.0},
            "bubble_gap": {"x": 0.0, "y": 37.5},
            "label_gap": {"x": 54.0, "y": 0.0},
            "direction": "vertical",
            "bubble_size": {"width": 42.0, "height": 26.0}
        },
        {
            "block_id": "single_choice_1_5_left",
            "field_type": "single_choice",
            "field_labels": ["q1..5"],
            "bubble_values": ["A", "B", "C", "D"],
            "origin": {"x": 125.0, "y": 1055.0},
            "bubble_gap": {"x": 16.0, "y": 0.0},
            "label_gap": {"x": 0.0, "y": 57.5},
            "direction": "horizontal",
            "bubble_size": {"width": 14.0, "height": 21.0}
        },
        {
            "block_id": "single_choice_6_10_middle",
            "field_type": "single_choice",
            "field_labels": ["q6..10"],
            "bubble_values": ["A", "B", "C", "D"],
            "origin": {"x": 564.0, "y": 1055.0},
            "bubble_gap": {"x": 16.0, "y": 0.0},
            "label_gap": {"x": 0.0, "y": 57.5},
            "direction": "horizontal",
            "bubble_size": {"width": 14.0, "height": 21.0}
        },
        {
            "block_id": "single_choice_11_15_right",
            "field_type": "single_choice",
            "field_labels": ["q11..15"],
            "bubble_values": ["A", "B", "C", "D"],
            "origin": {"x": 1002.0, "y": 1055.0},
            "bubble_gap": {"x": 16.0, "y": 0.0},
            "label_gap": {"x": 0.0, "y": 57.5},
            "direction": "horizontal",
            "bubble_size": {"width": 14.0, "height": 21.0}
        },
        {
            "block_id": "multiple_choice_1_3_left",
            "field_type": "multiple_choice",
            "field_labels": ["mq1..3"],
            "bubble_values": ["A", "B", "C", "D"],
            "origin": {"x": 125.0, "y": 1608.0},
            "bubble_gap": {"x": 16.0, "y": 0.0},
            "label_gap": {"x": 0.0, "y": 86.0},
            "direction": "horizontal",
            "bubble_size": {"width": 14.0, "height": 21.0}
        },
        {
            "block_id": "multiple_choice_4_6_middle",
            "field_type": "multiple_choice",
            "field_labels": ["mq4..6"],
            "bubble_values": ["A", "B", "C", "D"],
            "origin": {"x": 564.0, "y": 1608.0},
            "bubble_gap": {"x": 16.0, "y": 0.0},
            "label_gap": {"x": 0.0, "y": 86.0},
            "direction": "horizontal",
            "bubble_size": {"width": 14.0, "height": 21.0}
        },
        {
            "block_id": "multiple_choice_7_9_right",
            "field_type": "multiple_choice",
            "field_labels": ["mq7..9"],
            "bubble_values": ["A", "B", "C", "D"],
            "origin": {"x": 1002.0, "y": 1608.0},
            "bubble_gap": {"x": 16.0, "y": 0.0},
            "label_gap": {"x": 0.0, "y": 86.0},
            "direction": "horizontal",
            "bubble_size": {"width": 14.0, "height": 21.0}
        }
    ],
    "output_columns": [
        "admission_digit_1..9",
        "q1..15",
        "mq1..9"
    ]
}

out_dir = Path('fixtures/answer-sheets/real-samples/templates')
out_dir.mkdir(parents=True, exist_ok=True)
text = json.dumps(template, ensure_ascii=False, indent=2) + '\n'
(out_dir / 'real-answer-sheet-template.draft.json').write_text(text)
(out_dir / 'real-answer-sheet-template.json').write_text(text)
print('draft_and_confirmed_template_written=ok')
PY
```

Expected: prints `draft_and_confirmed_template_written=ok`.

- [ ] **Step 2: Validate template JSON shape and expected expansion count**

Run:

```bash
python3 - <<'PY'
import json
from pathlib import Path
path = Path('fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json')
data = json.loads(path.read_text())
assert data['template_id'] == 'real-answer-sheet-v1'
assert data['version'] == '1.0.0'
assert data['page'] == {'width': 1654, 'height': 2339}
blocks = data['field_blocks']
assert len(blocks) == 7
expected = 0
for block in blocks:
    values = len(block['bubble_values'])
    labels = block['field_labels'][0]
    if '..' in labels:
        start, end = labels.split('..')
        import re
        prefix = re.match(r'^(.*?)(\d+)$', start).group(1)
        first = int(re.match(r'^(.*?)(\d+)$', start).group(2))
        last = int(end)
        label_count = last - first + 1
    else:
        label_count = len(block['field_labels'])
    expected += label_count * values
assert expected == 162, expected
print('real_answer_sheet_template_shape=ok expanded_bubbles=162')
PY
```

Expected: prints `real_answer_sheet_template_shape=ok expanded_bubbles=162`.

- [ ] **Step 3: Add a focused fixture expansion test**

Modify `crates/answer-sheet-engine/src/template_io.rs` by adding this test to the existing `#[cfg(test)] mod tests` block:

```rust
#[test]
fn loads_real_answer_sheet_template_fixture() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json");
    let template = load_template_from_path(path).expect("load real answer sheet template");
    let bubbles = crate::layout::expand_template_bubbles(&template).expect("expand template");

    assert_eq!(template.template_id, "real-answer-sheet-v1");
    assert_eq!(template.page.width, 1654);
    assert_eq!(template.page.height, 2339);
    assert_eq!(bubbles.len(), 162);
    assert!(bubbles.iter().any(|bubble| {
        bubble.field_label == "admission_digit_1" && bubble.value == "0"
    }));
    assert!(bubbles.iter().any(|bubble| {
        bubble.field_label == "q15" && bubble.value == "D"
    }));
    assert!(bubbles.iter().any(|bubble| {
        bubble.field_label == "mq9" && bubble.value == "D"
    }));
}
```

Expected: the test compiles after the fixture is present.

- [ ] **Step 4: Run focused test**

Run:

```bash
rtk cargo test -p answer-sheet-engine loads_real_answer_sheet_template_fixture
```

Expected: test passes.

- [ ] **Step 5: Run default production-boundary checks**

Run:

```bash
rtk cargo test -p answer-sheet-engine
rtk cargo test -p omr-engine --no-default-features
rtk cargo check -p omr-engine --no-default-features
```

Expected: all commands pass without enabling OpenCV.

- [ ] **Step 6: Commit Task 8B**

Run:

```bash
git add fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.draft.json \
  fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json \
  crates/answer-sheet-engine/src/template_io.rs
git commit -m "test: add confirmed real answer sheet template"
```

Expected: commit succeeds.

---

## Self-Review

- Spec coverage: This plan covers the confirmed user input that the application supplies annotated regions before business integration. It keeps non-bubble regions out of runtime `AnswerSheetTemplate` because the schema supports bubble fields only.
- Placeholder scan: No TBD, TODO, or unspecified implementation steps remain.
- Type consistency: The JSON keys match `AnswerSheetTemplate`, `FieldBlock`, `TemplateDefaults`, `BubbleSize`, `Point`, `Gap`, and `ImageSize` serde field names.
- Dependency boundary: No `omr-engine` to `answer-sheet-engine` dependency is introduced. OpenCV is not required for Task 8.
