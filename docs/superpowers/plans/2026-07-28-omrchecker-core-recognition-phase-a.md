# OMRChecker Core Recognition Phase A Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Implement OMRChecker-style core bubble-grid recognition inside existing `vision-service` region crops, then leave Phase B image preprocessing and alignment as a separate follow-up.

**Architecture:** Phase A keeps the current region pipeline and `method` dispatch unchanged. It replaces the simplified band-based `PixelOmrRecognizer` with deterministic bubble ROI expansion, grayscale sampling, global/local thresholding, field-type interpretation, and a backward-compatible field-keyed OMR output. Phase B is documented but intentionally not implemented in this plan.

**Tech Stack:** Rust, `vision-service`, `omr_engine::GrayImageBuffer`, Serde, Tokio tests, `rtk cargo fmt`, `rtk cargo test -p vision-service`.

---

## File Structure

Modify these files:

- `services/vision-service/src/region_recognition.rs`
  - Add `fields: BTreeMap<String, String>` to `OmrRecognitionOutput`.
  - Keep `answers: Vec<String>` for backward compatibility.
- `services/vision-service/src/recognizers.rs`
  - Replace band-based Pixel OMR helper functions with OMRChecker-style bubble grid helpers.
  - Add thresholding helpers and field interpretation helpers.
  - Update recognizer unit tests.
- `services/vision-service/tests/region_recognition.rs`
  - Update fake OMR outputs to populate `fields`.
  - Add or update service-level assertions for serialized OMR output.
- `services/vision-service/tests/region_http.rs`
  - Update fake HTTP OMR outputs to populate `fields`.
  - Add response JSON assertion that `omr.fields` is present.
- `services/vision-service/tests/region_api_contract.rs`
  - Add API contract coverage for `fields` while keeping `answers`.
- `services/vision-service/examples/region-recognition-request.json`
  - No required change for Phase A unless a test reveals the example uses one-question-only layout. If changed, keep coordinates in `pt`.

Do not modify in Phase A:

- PDF point-to-pixel conversion.
- Default PDF DPI.
- OCR behavior.
- Registry rule resolution semantics.
- Phase B preprocessing/alignment internals.

---

### Task 1: Add field-keyed OMR output while preserving `answers`

**Files:**
- Modify: `services/vision-service/src/region_recognition.rs`
- Modify: `services/vision-service/tests/region_recognition.rs`
- Modify: `services/vision-service/tests/region_http.rs`
- Modify: `services/vision-service/tests/region_api_contract.rs`

- [ ] **Step 1: Write the failing API contract test**

Add this test to `services/vision-service/tests/region_api_contract.rs`:

```rust
#[test]
fn omr_output_serializes_answers_and_fields() {
    use std::collections::BTreeMap;
    use vision_service::region_recognition::OmrRecognitionOutput;

    let output = OmrRecognitionOutput {
        answers: vec!["A".to_string(), "BD".to_string()],
        fields: BTreeMap::from([
            ("q1".to_string(), "A".to_string()),
            ("q2".to_string(), "BD".to_string()),
        ]),
        confidence: 0.82,
    };

    let json = serde_json::to_value(output).expect("output serializes");
    assert_eq!(json["answers"], serde_json::json!(["A", "BD"]));
    assert_eq!(json["fields"]["q1"], "A");
    assert_eq!(json["fields"]["q2"], "BD");
    assert_eq!(json["confidence"], serde_json::json!(0.82));
}
```

If `vision_service::region_recognition` is not public from integration tests, place the same test in the existing unit test module in `services/vision-service/src/region_recognition.rs` instead.

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p vision-service omr_output_serializes_answers_and_fields
```

Expected: FAIL because `OmrRecognitionOutput` does not have a `fields` member.

- [ ] **Step 3: Add `fields` to the output struct**

In `services/vision-service/src/region_recognition.rs`, add the import near existing imports:

```rust
use std::collections::BTreeMap;
```

Replace `OmrRecognitionOutput` with:

```rust
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OmrRecognitionOutput {
    pub answers: Vec<String>,
    pub fields: BTreeMap<String, String>,
    pub confidence: f32,
}
```

- [ ] **Step 4: Update existing constructors**

Search for `OmrRecognitionOutput {` in the repo. For every existing fake or production construction that has only `answers` and `confidence`, add a deterministic `fields` value.

For blank OMR outputs use:

```rust
fields: BTreeMap::new(),
```

For single-answer test outputs use:

```rust
fields: BTreeMap::from([("q1".to_string(), "A".to_string())]),
```

If the test does not know the field name, use the region id as the key only in the fake test recognizer:

```rust
fields: BTreeMap::from([(region_id.to_string(), "A".to_string())]),
```

- [ ] **Step 5: Run tests for output compilation**

Run:

```bash
rtk cargo test -p vision-service omr_output_serializes_answers_and_fields
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```bash
rtk cargo fmt
rtk git diff
rtk git status --short
git add services/vision-service/src/region_recognition.rs services/vision-service/tests/region_recognition.rs services/vision-service/tests/region_http.rs services/vision-service/tests/region_api_contract.rs
git commit -m "feat: add field-keyed omr output"
```

---

### Task 2: Add OMRChecker bubble grid expansion tests

**Files:**
- Modify: `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Write failing multi-question horizontal test**

In the `#[cfg(test)] mod tests` section of `services/vision-service/src/recognizers.rs`, add:

```rust
#[tokio::test]
async fn pixel_omr_recognizes_multi_question_horizontal_grid() {
    let mut crop = white_crop(140, 60);
    fill_rect(&mut crop, 10, 10, 10, 10, 20); // q1 A
    fill_rect(&mut crop, 70, 10, 10, 10, 20); // q2 C
    fill_rect(&mut crop, 100, 30, 10, 10, 20); // q3 D

    let layout = OmrLayoutRule {
        bubble_dimensions: OmrBubbleDimensions { width: 10.0, height: 10.0 },
        field_blocks: vec![OmrFieldBlock {
            field_type: OmrFieldType::SingleChoice,
            field_labels: vec!["q1..3".to_string()],
            bubble_values: vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()],
            origin: OmrPoint { x: 10.0, y: 10.0 },
            bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
            labels_gap: OmrGap { x: 0.0, y: 20.0 },
            direction: OmrDirection::Horizontal,
            method: None,
        }],
        ..layout()
    };

    let output = PixelOmrRecognizer
        .recognize_omr("choices", &layout, &crop)
        .await
        .unwrap();

    assert_eq!(output.fields.get("q1"), Some(&"A".to_string()));
    assert_eq!(output.fields.get("q2"), Some(&"C".to_string()));
    assert_eq!(output.fields.get("q3"), Some(&"D".to_string()));
    assert_eq!(output.answers, vec!["A".to_string(), "C".to_string(), "D".to_string()]);
    assert!(output.confidence > 0.5);
}
```

Add these helper functions in the same test module:

```rust
fn white_crop(width: u32, height: u32) -> GrayImageBuffer {
    GrayImageBuffer::new(
        ImageSize { width, height },
        vec![245; (width * height) as usize],
    )
    .unwrap()
}

fn fill_rect(crop: &mut GrayImageBuffer, left: u32, top: u32, width: u32, height: u32, value: u8) {
    for y in top..top + height {
        for x in left..left + width {
            crop.set(x, y, value).expect("test fill stays in bounds");
        }
    }
}
```

If `GrayImageBuffer` does not have `set`, replace the helper with direct pixel-vector construction for the fixture.

- [ ] **Step 2: Write failing vertical digit test**

Add:

```rust
#[tokio::test]
async fn pixel_omr_recognizes_vertical_digit_bubbles() {
    let mut crop = white_crop(50, 120);
    fill_rect(&mut crop, 10, 40, 8, 8, 15); // digit1 = 4
    fill_rect(&mut crop, 30, 90, 8, 8, 15); // digit2 = 9

    let layout = OmrLayoutRule {
        bubble_dimensions: OmrBubbleDimensions { width: 8.0, height: 8.0 },
        field_blocks: vec![OmrFieldBlock {
            field_type: OmrFieldType::DigitBubbles,
            field_labels: vec!["digit1..2".to_string()],
            bubble_values: (0..=9).map(|value| value.to_string()).collect(),
            origin: OmrPoint { x: 10.0, y: 0.0 },
            bubbles_gap: OmrGap { x: 0.0, y: 10.0 },
            labels_gap: OmrGap { x: 20.0, y: 0.0 },
            direction: OmrDirection::Vertical,
            method: None,
        }],
        output_columns: Some(vec!["digit1".to_string(), "digit2".to_string()]),
        ..layout()
    };

    let output = PixelOmrRecognizer
        .recognize_omr("digits", &layout, &crop)
        .await
        .unwrap();

    assert_eq!(output.fields.get("digit1"), Some(&"4".to_string()));
    assert_eq!(output.fields.get("digit2"), Some(&"9".to_string()));
    assert_eq!(output.answers, vec!["4".to_string(), "9".to_string()]);
}
```

- [ ] **Step 3: Run tests to verify they fail**

Run:

```bash
rtk cargo test -p vision-service pixel_omr_recognizes_multi_question_horizontal_grid pixel_omr_recognizes_vertical_digit_bubbles
```

Expected: FAIL. The current recognizer rejects multi-question crops or ignores configured bubble geometry.

- [ ] **Step 4: Commit failing tests if your workflow allows red commits, otherwise leave uncommitted**

Preferred for this repo is not to commit failing tests. Keep them uncommitted and proceed to Task 3.

---

### Task 3: Implement bubble ROI expansion and sampling

**Files:**
- Modify: `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Add imports**

At the top of `services/vision-service/src/recognizers.rs`, add:

```rust
use answer_sheet_engine::field_range::expand_field_labels;
use std::collections::BTreeMap;
```

If `vision-service` does not already depend on `answer-sheet-engine`, add the workspace dependency to `services/vision-service/Cargo.toml`:

```toml
answer-sheet-engine = { path = "../../crates/answer-sheet-engine" }
```

- [ ] **Step 2: Replace old band helpers with bubble structs**

Remove or stop using `single_supported_block`, `option_bands`, and `PixelBand` for OMR recognition. Add these structs and helpers below the recognizer impl:

```rust
#[derive(Debug, Clone)]
struct BubbleSample {
    field_label: String,
    field_type: OmrFieldType,
    value: String,
    mean: f32,
}

#[derive(Clone, Copy)]
struct PixelRect {
    left: u32,
    top: u32,
    right: u32,
    bottom: u32,
}

fn expand_bubble_samples(
    layout: &OmrLayoutRule,
    crop: &GrayImageBuffer,
) -> Result<Vec<BubbleSample>, String> {
    if layout.field_blocks.is_empty() {
        return Err("OMR layout must contain at least one fieldBlock".to_string());
    }

    let mut samples = Vec::new();
    for block in &layout.field_blocks {
        let labels = expand_field_labels(&block.field_labels)
            .map_err(|error| format!("invalid OMR fieldLabels: {}", error.message()))?;
        if labels.is_empty() {
            return Err("OMR fieldBlock must expand to at least one fieldLabel".to_string());
        }
        for (label_index, label) in labels.iter().enumerate() {
            for (value_index, value) in block.bubble_values.iter().enumerate() {
                let rect = bubble_rect(layout, block, label_index, value_index, crop)?;
                let mean = mean_gray(crop, rect)?;
                samples.push(BubbleSample {
                    field_label: label.clone(),
                    field_type: block.field_type.clone(),
                    value: value.clone(),
                    mean,
                });
            }
        }
    }

    if samples.is_empty() {
        return Err("OMR layout did not produce any bubble samples".to_string());
    }
    Ok(samples)
}

fn bubble_rect(
    layout: &OmrLayoutRule,
    block: &OmrFieldBlock,
    label_index: usize,
    value_index: usize,
    crop: &GrayImageBuffer,
) -> Result<PixelRect, String> {
    let left = block.origin.x
        + label_index as f32 * block.labels_gap.x
        + value_index as f32 * block.bubbles_gap.x;
    let top = block.origin.y
        + label_index as f32 * block.labels_gap.y
        + value_index as f32 * block.bubbles_gap.y;
    let width = layout.bubble_dimensions.width;
    let height = layout.bubble_dimensions.height;

    if !left.is_finite() || !top.is_finite() || !width.is_finite() || !height.is_finite() {
        return Err("OMR bubble ROI contains non-finite geometry".to_string());
    }
    if width <= 0.0 || height <= 0.0 {
        return Err("OMR bubbleDimensions must be positive".to_string());
    }

    let left = left.round() as i64;
    let top = top.round() as i64;
    let right = (left as f32 + width).round() as i64;
    let bottom = (top as f32 + height).round() as i64;
    if right <= left || bottom <= top {
        return Err("OMR bubble ROI rounded to zero pixels".to_string());
    }

    let size = crop.size();
    if left < 0 || top < 0 || right > size.width as i64 || bottom > size.height as i64 {
        return Err(format!(
            "OMR bubble ROI [{left},{top},{right},{bottom}] exceeds crop bounds {}x{}",
            size.width, size.height
        ));
    }

    Ok(PixelRect {
        left: left as u32,
        top: top as u32,
        right: right as u32,
        bottom: bottom as u32,
    })
}
```

- [ ] **Step 3: Update `mean_gray` signature**

Replace the old `mean_gray(crop, band: PixelBand)` helper with:

```rust
fn mean_gray(crop: &GrayImageBuffer, rect: PixelRect) -> Result<f32, String> {
    let mut total = 0u64;
    let mut count = 0u64;
    for y in rect.top..rect.bottom {
        for x in rect.left..rect.right {
            total += u64::from(
                crop.get(x, y)
                    .ok_or_else(|| "OMR bubble ROI exceeded crop bounds".to_string())?,
            );
            count += 1;
        }
    }
    if count == 0 {
        return Err("OMR bubble ROI is empty".to_string());
    }
    Ok(total as f32 / count as f32)
}
```

- [ ] **Step 4: Run tests to see threshold/output still missing**

Run:

```bash
rtk cargo test -p vision-service pixel_omr_recognizes_multi_question_horizontal_grid
```

Expected: still FAIL until Task 4 updates recognition logic.

---

### Task 4: Implement global/local thresholding and field interpretation

**Files:**
- Modify: `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Add threshold constants and helpers**

Add below the sampling helpers:

```rust
const GLOBAL_THRESHOLD_WHITE: f32 = 200.0;
const MIN_LOCAL_GAP: f32 = 30.0;
const MIN_GLOBAL_JUMP: f32 = 25.0;

fn global_threshold(samples: &[BubbleSample]) -> f32 {
    threshold_from_values(
        samples.iter().map(|sample| sample.mean).collect(),
        MIN_GLOBAL_JUMP,
        GLOBAL_THRESHOLD_WHITE,
    )
}

fn local_threshold(values: &[f32], global: f32) -> f32 {
    threshold_from_values(values.to_vec(), MIN_LOCAL_GAP, global)
}

fn threshold_from_values(mut values: Vec<f32>, min_jump: f32, fallback: f32) -> f32 {
    if values.len() < 2 {
        return fallback;
    }
    values.sort_by(|left, right| left.total_cmp(right));

    let mut best_jump = 0.0;
    let mut best_midpoint = fallback;
    for window in values.windows(2) {
        let jump = window[1] - window[0];
        if jump > best_jump {
            best_jump = jump;
            best_midpoint = (window[0] + window[1]) / 2.0;
        }
    }

    if best_jump >= min_jump {
        best_midpoint
    } else {
        fallback
    }
}
```

- [ ] **Step 2: Add field response helper**

Add:

```rust
fn recognize_fields(
    layout: &OmrLayoutRule,
    samples: &[BubbleSample],
) -> (BTreeMap<String, String>, Vec<String>, f32) {
    let global = global_threshold(samples);
    let mut grouped: BTreeMap<String, Vec<&BubbleSample>> = BTreeMap::new();
    let mut traversal_order = Vec::<String>::new();

    for sample in samples {
        if !grouped.contains_key(&sample.field_label) {
            traversal_order.push(sample.field_label.clone());
        }
        grouped
            .entry(sample.field_label.clone())
            .or_default()
            .push(sample);
    }

    let mut fields = BTreeMap::new();
    let mut confidences = Vec::new();

    for label in &traversal_order {
        let field_samples = grouped.get(label).expect("label came from grouped samples");
        let means: Vec<f32> = field_samples.iter().map(|sample| sample.mean).collect();
        let threshold = local_threshold(&means, global);
        let mut marked: Vec<&BubbleSample> = field_samples
            .iter()
            .copied()
            .filter(|sample| sample.mean < threshold)
            .collect();

        let field_type = &field_samples[0].field_type;
        let value = if field_type.allows_multiple() {
            marked
                .iter()
                .map(|sample| sample.value.as_str())
                .collect::<String>()
        } else if marked.is_empty() {
            String::new()
        } else {
            marked.sort_by(|left, right| left.mean.total_cmp(&right.mean));
            marked[0].value.clone()
        };

        let darkest = means
            .iter()
            .copied()
            .min_by(|left, right| left.total_cmp(right))
            .unwrap_or(255.0);
        let lightest = means
            .iter()
            .copied()
            .max_by(|left, right| left.total_cmp(right))
            .unwrap_or(darkest);
        confidences.push(((lightest - darkest) / 255.0).clamp(0.0, 1.0));
        fields.insert(label.clone(), value);
    }

    let answers = answers_in_output_order(layout, &fields, &traversal_order);
    let confidence = if confidences.is_empty() {
        0.0
    } else {
        confidences.iter().sum::<f32>() / confidences.len() as f32
    };

    (fields, answers, confidence)
}

fn answers_in_output_order(
    layout: &OmrLayoutRule,
    fields: &BTreeMap<String, String>,
    traversal_order: &[String],
) -> Vec<String> {
    let order = layout.output_columns.as_deref().unwrap_or(traversal_order);
    order
        .iter()
        .filter_map(|label| fields.get(label).cloned())
        .collect()
}
```

- [ ] **Step 3: Replace `recognize_omr` body**

Replace the current `PixelOmrRecognizer::recognize_omr` implementation body with:

```rust
let samples = expand_bubble_samples(layout, crop)?;
let (fields, answers, confidence) = recognize_fields(layout, &samples);
Ok(OmrRecognitionOutput {
    answers,
    fields,
    confidence,
})
```

- [ ] **Step 4: Run the new geometry tests**

Run:

```bash
rtk cargo test -p vision-service pixel_omr_recognizes_multi_question_horizontal_grid pixel_omr_recognizes_vertical_digit_bubbles
```

Expected: PASS.

- [ ] **Step 5: Run existing recognizer tests**

Run:

```bash
rtk cargo test -p vision-service recognizers::tests::pixel_omr
```

Expected: Some old tests may fail because they expected band-based behavior. Update those tests to use explicit `origin`, `bubbleDimensions`, and gaps, not full-crop bands.

- [ ] **Step 6: Commit**

Run:

```bash
rtk cargo fmt
rtk cargo test -p vision-service pixel_omr_recognizes_multi_question_horizontal_grid pixel_omr_recognizes_vertical_digit_bubbles
rtk git diff
git add services/vision-service/src/recognizers.rs services/vision-service/Cargo.toml
git commit -m "feat: expand omr bubble grid from field blocks"
```

---

### Task 5: Add multiple-choice, custom, outputColumns, blank, and bounds tests

**Files:**
- Modify: `services/vision-service/src/recognizers.rs`

- [ ] **Step 1: Add multiple-choice test**

Add:

```rust
#[tokio::test]
async fn pixel_omr_concatenates_multiple_choice_values() {
    let mut crop = white_crop(120, 30);
    fill_rect(&mut crop, 40, 10, 10, 10, 20); // B
    fill_rect(&mut crop, 100, 10, 10, 10, 20); // D

    let layout = OmrLayoutRule {
        bubble_dimensions: OmrBubbleDimensions { width: 10.0, height: 10.0 },
        field_blocks: vec![OmrFieldBlock {
            field_type: OmrFieldType::MultipleChoice,
            field_labels: vec!["q1".to_string()],
            bubble_values: vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()],
            origin: OmrPoint { x: 10.0, y: 10.0 },
            bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
            labels_gap: OmrGap { x: 0.0, y: 20.0 },
            direction: OmrDirection::Horizontal,
            method: None,
        }],
        ..layout()
    };

    let output = PixelOmrRecognizer.recognize_omr("multi", &layout, &crop).await.unwrap();
    assert_eq!(output.fields.get("q1"), Some(&"BD".to_string()));
    assert_eq!(output.answers, vec!["BD".to_string()]);
}
```

- [ ] **Step 2: Add outputColumns ordering test**

Add:

```rust
#[tokio::test]
async fn pixel_omr_answers_follow_output_columns() {
    let mut crop = white_crop(140, 60);
    fill_rect(&mut crop, 10, 10, 10, 10, 20); // q1 A
    fill_rect(&mut crop, 70, 30, 10, 10, 20); // q2 C

    let layout = OmrLayoutRule {
        bubble_dimensions: OmrBubbleDimensions { width: 10.0, height: 10.0 },
        output_columns: Some(vec!["q2".to_string(), "q1".to_string()]),
        field_blocks: vec![OmrFieldBlock {
            field_type: OmrFieldType::SingleChoice,
            field_labels: vec!["q1..2".to_string()],
            bubble_values: vec!["A".to_string(), "B".to_string(), "C".to_string(), "D".to_string()],
            origin: OmrPoint { x: 10.0, y: 10.0 },
            bubbles_gap: OmrGap { x: 30.0, y: 0.0 },
            labels_gap: OmrGap { x: 0.0, y: 20.0 },
            direction: OmrDirection::Horizontal,
            method: None,
        }],
        ..layout()
    };

    let output = PixelOmrRecognizer.recognize_omr("ordered", &layout, &crop).await.unwrap();
    assert_eq!(output.answers, vec!["C".to_string(), "A".to_string()]);
}
```

- [ ] **Step 3: Add blank field test**

Add:

```rust
#[tokio::test]
async fn pixel_omr_returns_empty_field_for_blank_marks() {
    let crop = white_crop(120, 30);
    let output = PixelOmrRecognizer
        .recognize_omr("blank", &layout(), &crop)
        .await
        .unwrap();

    assert_eq!(output.fields.get("q1"), Some(&String::new()));
    assert_eq!(output.answers, vec![String::new()]);
    assert!(output.confidence <= 0.05);
}
```

Ensure `layout()` uses geometry that fits the `120x30` crop.

- [ ] **Step 4: Add bounds failure test**

Add:

```rust
#[tokio::test]
async fn pixel_omr_rejects_bubble_roi_outside_crop() {
    let crop = white_crop(20, 20);
    let error = PixelOmrRecognizer
        .recognize_omr("bad", &layout(), &crop)
        .await
        .expect_err("ROI should exceed crop bounds");

    assert!(error.contains("exceeds crop bounds"), "{error}");
}
```

- [ ] **Step 5: Run tests to verify pass**

Run:

```bash
rtk cargo test -p vision-service pixel_omr_concatenates_multiple_choice_values pixel_omr_answers_follow_output_columns pixel_omr_returns_empty_field_for_blank_marks pixel_omr_rejects_bubble_roi_outside_crop
```

Expected: PASS.

- [ ] **Step 6: Commit**

Run:

```bash
rtk cargo fmt
rtk cargo test -p vision-service pixel_omr_concatenates_multiple_choice_values pixel_omr_answers_follow_output_columns pixel_omr_returns_empty_field_for_blank_marks pixel_omr_rejects_bubble_roi_outside_crop
git add services/vision-service/src/recognizers.rs
git commit -m "feat: recognize omr fields with thresholds"
```

---

### Task 6: Update service and HTTP tests for `omr.fields`

**Files:**
- Modify: `services/vision-service/tests/region_recognition.rs`
- Modify: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Update fake recognizers**

In each fake `recognize_omr` implementation, return `fields` alongside `answers`:

```rust
Ok(OmrRecognitionOutput {
    answers: vec!["A".to_string()],
    fields: BTreeMap::from([("q1".to_string(), "A".to_string())]),
    confidence: 0.88,
})
```

Add `use std::collections::BTreeMap;` to the test module if missing.

- [ ] **Step 2: Add service-level assertion**

Where a service OMR region response is asserted, add:

```rust
let omr = region.omr.as_ref().expect("omr output is present");
assert_eq!(omr.fields.get("q1"), Some(&"A".to_string()));
assert_eq!(omr.answers, vec!["A".to_string()]);
```

- [ ] **Step 3: Add HTTP JSON assertion**

Where HTTP response JSON is asserted for OMR, add:

```rust
assert_eq!(json["sheets"][0]["regions"][0]["omr"]["fields"]["q1"], "A");
assert_eq!(json["sheets"][0]["regions"][0]["omr"]["answers"], serde_json::json!(["A"]));
```

Adjust array indexes to the existing OMR response position in the test.

- [ ] **Step 4: Run integration tests**

Run:

```bash
rtk cargo test -p vision-service --test region_recognition --test region_http
```

Expected: PASS.

- [ ] **Step 5: Commit**

Run:

```bash
rtk cargo fmt
rtk cargo test -p vision-service --test region_recognition --test region_http
git add services/vision-service/tests/region_recognition.rs services/vision-service/tests/region_http.rs
git commit -m "test: assert field-keyed omr responses"
```

---

### Task 7: Full Phase A verification and docs check

**Files:**
- Modify if needed: `services/vision-service/examples/region-recognition-request.json`
- Modify if needed: `docs/superpowers/specs/2026-07-28-omrchecker-recognition-a-then-b-design.md`

- [ ] **Step 1: Run full formatter and tests**

Run:

```bash
rtk cargo fmt --check && rtk cargo test -p vision-service
```

Expected: PASS. Current baseline before this plan was `114 passed`, so the new total should be at least the baseline plus the added tests.

- [ ] **Step 2: Review JSON example remains valid**

Run the existing example validation test:

```bash
rtk cargo test -p vision-service region_recognition_example_json_is_valid_omrchecker_style_pt_template
```

Expected: PASS.

- [ ] **Step 3: Inspect diff**

Run:

```bash
rtk git diff
rtk git status --short
```

Expected: only Phase A files changed. No accidental changes to DPI, OCR, or pt conversion.

- [ ] **Step 4: Final commit if Step 7 changed docs/example**

If there are remaining doc or example changes, commit them:

```bash
git add docs/superpowers/specs/2026-07-28-omrchecker-recognition-a-then-b-design.md services/vision-service/examples/region-recognition-request.json
git commit -m "docs: document omrchecker recognition phases"
```

If no changes remain, skip this commit.

---

## Phase B Follow-up Plan Placeholder Policy

Do not implement Phase B under this Phase A plan. After Phase A lands, write a separate plan named:

```text
docs/superpowers/plans/2026-07-28-omrchecker-image-processing-phase-b.md
```

That plan must cover:

- opt-in preprocessing chain
- grayscale normalization tests
- page normalization to `pageDimensions`
- marker/page alignment crate decision
- diagnostic overlay archive artifact type

## Self-review

- Spec coverage: Phase A covers bubble grid expansion, sampling, thresholding, field-type behavior, `fields` output, `answers` compatibility, and output ordering. Phase B is intentionally deferred and scoped for a future plan.
- Placeholder scan: This plan contains no implementation placeholders for Phase A. The Phase B section is explicitly a future plan boundary, not a Phase A implementation placeholder.
- Type consistency: The plan uses existing `OmrLayoutRule`, `OmrFieldBlock`, `OmrFieldType`, `OmrDirection`, `OmrBubbleDimensions`, `OmrGap`, `OmrPoint`, `OmrRecognitionOutput`, and `GrayImageBuffer` names. New helper names are local to `recognizers.rs`.
