# ASTS OMR Accuracy Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build ASTS-to-region-recognition conversion so OMR layouts saved in PDF `pt` units, including multi-row `layout.rows`, are converted into accurate crop-local pixel OMR sampling layouts.

**Architecture:** Keep `RegionBatchRequest` and existing OMR recognizer as the execution model. Add a focused `asts_api` adapter module that parses the recognition-relevant ASTS subset, normalizes enums, validates layout intent, converts page/region point coordinates into crop-local pixels, and returns a regular `RegionBatchRequest`.

**Tech Stack:** Rust, serde, axum tests later, existing `vision-service` modules `region_api`, `region_recognition`, `recognizers`, and `region_rules`.

---

## File structure

- Create `services/vision-service/src/asts_api.rs`: ASTS serde structs, tolerant enum parsing, ASTS request structs, adapter conversion, and adapter validation errors.
- Modify `services/vision-service/src/lib.rs`: export `asts_api`.
- Create `services/vision-service/tests/asts_api.rs`: pure adapter tests and conversion accuracy tests.
- Modify `services/vision-service/tests/region_recognition.rs`: add one integration-style test that feeds an adapter-generated request into the current region recognition service.
- Later phase, not in this first plan: add HTTP route once the adapter is stable.

## Task 1: Add ASTS serde model and simple OCR/OMR region conversion

**Files:**
- Create: `services/vision-service/src/asts_api.rs`
- Modify: `services/vision-service/src/lib.rs`
- Create: `services/vision-service/tests/asts_api.rs`

- [ ] **Step 1: Write failing tests for simple ASTS conversion**

Create `services/vision-service/tests/asts_api.rs` with:

```rust
use vision_service::asts_api::{asts_to_region_batch_request, AstsSheetInput};
use vision_service::region_api::{RegionMethod, OmrFieldType};

fn simple_asts_spec() -> serde_json::Value {
    serde_json::json!({
        "schemaVersion": "1.0",
        "template": { "templateId": "ASTS-A4-001", "name": "A4", "version": "1.0" },
        "document": {
            "pageCount": 1,
            "pageSize": { "width": 595.0, "height": 842.0, "unit": "pt" },
            "scan": { "dpi": 300, "color": "GRAY" }
        },
        "regions": [
            {
                "regionId": "student_name",
                "page": 1,
                "type": "NAME",
                "geometry": { "x": 48.0, "y": 48.0, "width": 180.0, "height": 64.0, "coordinate": "PAGE" },
                "recognition": { "engine": "OCR", "profile": "PRINTED_NAME", "ocr": { "language": "zh" } }
            },
            {
                "regionId": "choice_1_2",
                "page": 1,
                "type": "QUESTION_BLOCK",
                "geometry": { "x": 48.0, "y": 150.0, "width": 260.0, "height": 60.0, "coordinate": "PAGE" },
                "recognition": {
                    "engine": "OMR",
                    "omr": {
                        "bubble": { "width": 12.0, "height": 12.0, "shape": "CIRCLE", "color": "BLACK_GRAY" },
                        "layout": {
                            "direction": "HORIZONTAL",
                            "questionGap": { "x": 0.0, "y": 20.0 },
                            "optionGap": { "x": 28.0, "y": 0.0 }
                        },
                        "threshold": { "filled": 0.5, "empty": 0.2 },
                        "multipleEnabled": false
                    }
                },
                "question": { "type": "SINGLE_CHOICE", "start": 1, "end": 2, "options": ["A", "B", "C", "D"] }
            }
        ]
    })
}

#[test]
fn simple_asts_spec_converts_to_region_batch_request() {
    let spec = serde_json::from_value(simple_asts_spec()).unwrap();
    let request = asts_to_region_batch_request(
        "req-asts-001",
        spec,
        vec![AstsSheetInput {
            sheet_id: "sheet-001".to_string(),
            business_id: Some("biz-001".to_string()),
            oss_key: "sheets/001.pdf".to_string(),
        }],
    ).unwrap();

    assert_eq!(request.request_id, "req-asts-001");
    assert_eq!(request.template_id, "ASTS-A4-001");
    assert_eq!(request.sheets[0].regions.len(), 2);
    assert_eq!(request.sheets[0].regions[0].method, RegionMethod::Ocr);
    assert_eq!(request.sheets[0].regions[1].method, RegionMethod::Omr);

    let rules = request.recognition_rules.as_ref().unwrap();
    assert_eq!(rules["NAME"].ocr_profile.as_deref(), Some("PRINTED_NAME"));

    let layout = rules["QUESTION_BLOCK"].layout.as_ref().unwrap();
    assert_eq!(layout.bubble_dimensions.width, 50.0);
    assert_eq!(layout.bubble_dimensions.height, 50.0);
    assert_eq!(layout.field_blocks.len(), 1);
    let block = &layout.field_blocks[0];
    assert_eq!(block.field_type, OmrFieldType::SingleChoice);
    assert_eq!(block.field_labels, vec!["q1", "q2"]);
    assert_eq!(block.bubble_values, vec!["A", "B", "C", "D"]);
    assert_eq!(block.origin.x, 0.0);
    assert_eq!(block.origin.y, 0.0);
    assert!((block.bubbles_gap.x - 116.66667).abs() < 0.01);
    assert_eq!(block.bubbles_gap.y, 0.0);
    assert_eq!(block.labels_gap.x, 0.0);
    assert!((block.labels_gap.y - 83.33334).abs() < 0.01);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
rtk cargo test -p vision-service simple_asts_spec_converts_to_region_batch_request
```

Expected: compile failure because `vision_service::asts_api` does not exist.

- [ ] **Step 3: Implement ASTS structs and simple conversion**

Create `services/vision-service/src/asts_api.rs` with the ASTS structs, a custom case-insensitive string enum helper, and `asts_to_region_batch_request`. Key implementation requirements:

```rust
use crate::region_api::{
    OmrBubbleDimensions, OmrDirection, OmrFieldBlock, OmrFieldType, OmrGap, OmrLayoutRule,
    OmrPageDimensions, OmrPoint, RegionBatchRegion, RegionBatchRequest, RegionBatchSheet,
    RegionMethod, RegionRect, RegionRule,
};
use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Deserialize)]
pub struct AstsTemplateSpec {
    pub template: Option<AstsTemplateMetadata>,
    pub document: Option<AstsDocumentSpec>,
    #[serde(default)]
    pub regions: Vec<AstsRegionSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsTemplateMetadata {
    #[serde(rename = "templateId")]
    pub template_id: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsDocumentSpec {
    pub scan: Option<AstsScanSpec>,
    #[serde(rename = "pageSize")]
    pub page_size: Option<AstsPageSize>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsScanSpec {
    pub dpi: Option<u16>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsPageSize {
    pub width: f32,
    pub height: f32,
    pub unit: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsRegionSpec {
    #[serde(rename = "regionId")]
    pub region_id: String,
    #[serde(rename = "type")]
    pub region_type: String,
    pub geometry: AstsGeometrySpec,
    pub recognition: AstsRecognitionSpec,
    pub question: Option<AstsQuestionSpec>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct AstsGeometrySpec {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub coordinate: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsRecognitionSpec {
    pub engine: String,
    pub profile: Option<String>,
    pub omr: Option<AstsOmrConfig>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsOmrConfig {
    pub bubble: AstsBubbleSpec,
    pub layout: AstsLayoutSpec,
    #[serde(rename = "multipleEnabled")]
    pub multiple_enabled: Option<bool>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsBubbleSpec {
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsLayoutSpec {
    pub direction: String,
    #[serde(rename = "questionGap")]
    pub question_gap: Option<OmrGap>,
    #[serde(rename = "optionGap")]
    pub option_gap: OmrGap,
    #[serde(default)]
    pub rows: Vec<AstsLayoutRowSpec>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsLayoutRowSpec {
    pub start: u32,
    pub end: u32,
    pub origin: AstsPointSpec,
    #[serde(rename = "questionGap")]
    pub question_gap: OmrGap,
}

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct AstsPointSpec {
    pub x: f32,
    pub y: f32,
    pub coordinate: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AstsQuestionSpec {
    #[serde(rename = "type")]
    pub question_type: String,
    pub start: u32,
    pub end: u32,
    pub options: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstsSheetInput {
    pub sheet_id: String,
    pub business_id: Option<String>,
    pub oss_key: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AstsAdapterError {
    code: &'static str,
    message: String,
}

impl AstsAdapterError {
    pub fn code(&self) -> &'static str { self.code }
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }
}

impl std::fmt::Display for AstsAdapterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AstsAdapterError {}
```

Then add conversion functions with exact behavior:

```rust
pub fn asts_to_region_batch_request(
    request_id: impl Into<String>,
    spec: AstsTemplateSpec,
    sheets: Vec<AstsSheetInput>,
) -> Result<RegionBatchRequest, AstsAdapterError> {
    if spec.regions.is_empty() {
        return Err(AstsAdapterError::new("empty_asts_regions", "ASTS spec must contain at least one region"));
    }
    if sheets.is_empty() {
        return Err(AstsAdapterError::new("empty_sheets", "ASTS request must contain at least one sheet"));
    }
    let template_id = spec.template.as_ref()
        .map(|template| template.template_id.clone())
        .filter(|id| !id.trim().is_empty())
        .ok_or_else(|| AstsAdapterError::new("missing_template_id", "ASTS template.templateId is required"))?;
    let dpi = spec.document.as_ref().and_then(|doc| doc.scan.as_ref()).and_then(|scan| scan.dpi).unwrap_or(300);
    let scale = f32::from(dpi) / 72.0;

    let mut rules = BTreeMap::new();
    let mut region_defs = Vec::new();
    for region in &spec.regions {
        let method = parse_method(&region.recognition.engine)?;
        let rule = match method {
            RegionMethod::Ocr => RegionRule { method, ocr_profile: region.recognition.profile.clone(), layout: None },
            RegionMethod::Omr => RegionRule { method, ocr_profile: None, layout: Some(convert_omr_layout(region, scale)?) },
        };
        rules.insert(region.region_type.clone(), rule);
        region_defs.push(RegionBatchRegion {
            region_id: region.region_id.clone(),
            region_type: region.region_type.clone(),
            method,
            region: RegionRect { x: region.geometry.x, y: region.geometry.y, width: region.geometry.width, height: region.geometry.height },
        });
    }

    Ok(RegionBatchRequest {
        request_id: request_id.into(),
        template_id,
        recognition_rules: Some(rules),
        sheets: sheets.into_iter().map(|sheet| RegionBatchSheet {
            sheet_id: sheet.sheet_id,
            business_id: sheet.business_id,
            oss_key: sheet.oss_key,
            regions: region_defs.clone(),
        }).collect(),
    })
}
```

- [ ] **Step 4: Export module**

Modify `services/vision-service/src/lib.rs`:

```rust
pub mod asts_api;
pub mod config;
pub mod cos;
pub mod error;
pub mod ocr_model_admin;
pub mod recognizers;
pub mod region_api;
pub mod region_image;
pub mod region_recognition;
pub mod region_rules;
pub mod server;
```

- [ ] **Step 5: Run focused test**

Run:

```bash
rtk cargo test -p vision-service simple_asts_spec_converts_to_region_batch_request
```

Expected: PASS.

- [ ] **Step 6: Commit Task 1**

```bash
git add services/vision-service/src/asts_api.rs services/vision-service/src/lib.rs services/vision-service/tests/asts_api.rs
git commit -m "feat: add asts recognition adapter"
```

## Task 2: Add multi-row `layout.rows` conversion and PAGE/REGION origin handling

**Files:**
- Modify: `services/vision-service/src/asts_api.rs`
- Modify: `services/vision-service/tests/asts_api.rs`

- [ ] **Step 1: Write failing rows tests**

Append tests to `services/vision-service/tests/asts_api.rs`:

```rust
#[test]
fn asts_rows_use_page_origin_and_convert_to_region_local_px() {
    let mut value = simple_asts_spec();
    value["regions"][1]["geometry"] = serde_json::json!({ "x": 48.0, "y": 150.0, "width": 420.0, "height": 90.0, "coordinate": "PAGE" });
    value["regions"][1]["question"] = serde_json::json!({ "type": "SINGLE_CHOICE", "start": 1, "end": 8, "options": ["A", "B", "C", "D"] });
    value["regions"][1]["recognition"]["omr"]["layout"]["rows"] = serde_json::json!([
        { "start": 1, "end": 5, "origin": { "x": 48.0, "y": 150.0, "coordinate": "PAGE" }, "questionGap": { "x": 56.0, "y": 0.0 } },
        { "start": 6, "end": 8, "origin": { "x": 48.0, "y": 200.0, "coordinate": "PAGE" }, "questionGap": { "x": 56.0, "y": 0.0 } }
    ]);

    let spec = serde_json::from_value(value).unwrap();
    let request = asts_to_region_batch_request("req-rows", spec, vec![AstsSheetInput { sheet_id: "s1".into(), business_id: None, oss_key: "s1.pdf".into() }]).unwrap();
    let layout = request.recognition_rules.unwrap()["QUESTION_BLOCK"].layout.as_ref().unwrap().clone();

    assert_eq!(layout.field_blocks.len(), 2);
    assert_eq!(layout.field_blocks[0].field_labels, vec!["q1", "q2", "q3", "q4", "q5"]);
    assert_eq!(layout.field_blocks[1].field_labels, vec!["q6", "q7", "q8"]);
    assert_eq!(layout.field_blocks[0].origin.x, 0.0);
    assert_eq!(layout.field_blocks[0].origin.y, 0.0);
    assert_eq!(layout.field_blocks[1].origin.x, 0.0);
    assert!((layout.field_blocks[1].origin.y - 208.33334).abs() < 0.01);
    assert!((layout.field_blocks[0].labels_gap.x - 233.33334).abs() < 0.01);
}

#[test]
fn asts_rows_use_region_origin_directly() {
    let mut value = simple_asts_spec();
    value["regions"][1]["question"] = serde_json::json!({ "type": "SINGLE_CHOICE", "start": 1, "end": 2, "options": ["A", "B"] });
    value["regions"][1]["recognition"]["omr"]["layout"]["rows"] = serde_json::json!([
        { "start": 1, "end": 2, "origin": { "x": 10.0, "y": 12.0, "coordinate": "REGION" }, "questionGap": { "x": 20.0, "y": 0.0 } }
    ]);

    let spec = serde_json::from_value(value).unwrap();
    let request = asts_to_region_batch_request("req-region-origin", spec, vec![AstsSheetInput { sheet_id: "s1".into(), business_id: None, oss_key: "s1.pdf".into() }]).unwrap();
    let rules = request.recognition_rules.unwrap();
    let block = &rules["QUESTION_BLOCK"].layout.as_ref().unwrap().field_blocks[0];

    assert!((block.origin.x - 41.66667).abs() < 0.01);
    assert!((block.origin.y - 50.0).abs() < 0.01);
}
```

- [ ] **Step 2: Run tests to verify failure**

Run:

```bash
rtk cargo test -p vision-service asts_rows
```

Expected: FAIL because row conversion is not complete.

- [ ] **Step 3: Implement rows conversion**

Update `convert_omr_layout` in `asts_api.rs` so:

```rust
fn convert_omr_layout(region: &AstsRegionSpec, scale: f32) -> Result<OmrLayoutRule, AstsAdapterError> {
    let omr = region.recognition.omr.as_ref().ok_or_else(|| AstsAdapterError::new("missing_omr_config", "OMR region is missing recognition.omr"))?;
    let question = region.question.as_ref().ok_or_else(|| AstsAdapterError::new("missing_question", "OMR region is missing question config"))?;
    if question.options.is_empty() {
        return Err(AstsAdapterError::new("missing_options", "OMR question.options must not be empty"));
    }
    if question.start > question.end {
        return Err(AstsAdapterError::new("invalid_question_range", "OMR question.start must be <= question.end"));
    }

    let field_type = parse_field_type(&question.question_type, omr.multiple_enabled.unwrap_or(false))?;
    let direction = parse_direction(&omr.layout.direction)?;
    let mut field_blocks = Vec::new();

    if omr.layout.rows.is_empty() {
        let labels = question_labels(question.start, question.end);
        let question_gap = omr.layout.question_gap.ok_or_else(|| AstsAdapterError::new("missing_question_gap", "OMR layout.questionGap is required when rows is empty"))?;
        field_blocks.push(OmrFieldBlock {
            field_type,
            field_labels: labels,
            bubble_values: question.options.clone(),
            origin: scale_point(OmrPoint { x: 0.0, y: 0.0 }, scale),
            bubbles_gap: scale_gap(omr.layout.option_gap, scale),
            labels_gap: scale_gap(question_gap, scale),
            direction,
            method: Some(RegionMethod::Omr),
        });
    } else {
        for row in &omr.layout.rows {
            if row.start > row.end || row.start < question.start || row.end > question.end {
                return Err(AstsAdapterError::new("invalid_row_range", format!("OMR row {}-{} is outside question range {}-{}", row.start, row.end, question.start, question.end)));
            }
            let origin_pt = row_origin_region_pt(row.origin, region.geometry)?;
            if origin_pt.x < 0.0 || origin_pt.y < 0.0 {
                return Err(AstsAdapterError::new("invalid_row_origin", "OMR row origin must be inside or after the region top-left"));
            }
            field_blocks.push(OmrFieldBlock {
                field_type: field_type.clone(),
                field_labels: question_labels(row.start, row.end),
                bubble_values: question.options.clone(),
                origin: scale_point(origin_pt, scale),
                bubbles_gap: scale_gap(omr.layout.option_gap, scale),
                labels_gap: scale_gap(row.question_gap, scale),
                direction,
                method: Some(RegionMethod::Omr),
            });
        }
    }

    Ok(OmrLayoutRule {
        page_dimensions: None,
        bubble_dimensions: OmrBubbleDimensions { width: omr.bubble.width * scale, height: omr.bubble.height * scale },
        field_blocks,
        output_columns: question_labels(question.start, question.end),
    })
}
```

Add helpers:

```rust
fn question_labels(start: u32, end: u32) -> Vec<String> {
    (start..=end).map(|number| format!("q{number}")).collect()
}

fn scale_point(point: OmrPoint, scale: f32) -> OmrPoint {
    OmrPoint { x: point.x * scale, y: point.y * scale }
}

fn scale_gap(gap: OmrGap, scale: f32) -> OmrGap {
    OmrGap { x: gap.x * scale, y: gap.y * scale }
}

fn row_origin_region_pt(point: AstsPointSpec, region: AstsGeometrySpec) -> Result<OmrPoint, AstsAdapterError> {
    match normalized(point.coordinate.as_deref().unwrap_or("REGION")).as_str() {
        "page" => Ok(OmrPoint { x: point.x - region.x, y: point.y - region.y }),
        "region" => Ok(OmrPoint { x: point.x, y: point.y }),
        other => Err(AstsAdapterError::new("unsupported_origin_coordinate", format!("unsupported OMR row origin coordinate {other}"))),
    }
}
```

- [ ] **Step 4: Run rows tests**

Run:

```bash
rtk cargo test -p vision-service asts_rows
```

Expected: PASS.

- [ ] **Step 5: Commit Task 2**

```bash
git add services/vision-service/src/asts_api.rs services/vision-service/tests/asts_api.rs
git commit -m "feat: support asts omr rows layout"
```

## Task 3: Add validation tests for accuracy-critical bad layouts

**Files:**
- Modify: `services/vision-service/src/asts_api.rs`
- Modify: `services/vision-service/tests/asts_api.rs`

- [ ] **Step 1: Write failing validation tests**

Append:

```rust
#[test]
fn asts_omr_rejects_missing_options() {
    let mut value = simple_asts_spec();
    value["regions"][1]["question"]["options"] = serde_json::json!([]);
    let spec = serde_json::from_value(value).unwrap();
    let error = asts_to_region_batch_request("req-bad", spec, vec![AstsSheetInput { sheet_id: "s1".into(), business_id: None, oss_key: "s1.pdf".into() }]).unwrap_err();
    assert_eq!(error.code(), "missing_options");
}

#[test]
fn asts_omr_rejects_row_outside_question_range() {
    let mut value = simple_asts_spec();
    value["regions"][1]["recognition"]["omr"]["layout"]["rows"] = serde_json::json!([
        { "start": 2, "end": 9, "origin": { "x": 0.0, "y": 0.0, "coordinate": "REGION" }, "questionGap": { "x": 20.0, "y": 0.0 } }
    ]);
    let spec = serde_json::from_value(value).unwrap();
    let error = asts_to_region_batch_request("req-bad-row", spec, vec![AstsSheetInput { sheet_id: "s1".into(), business_id: None, oss_key: "s1.pdf".into() }]).unwrap_err();
    assert_eq!(error.code(), "invalid_row_range");
}

#[test]
fn asts_omr_rejects_page_origin_before_region() {
    let mut value = simple_asts_spec();
    value["regions"][1]["recognition"]["omr"]["layout"]["rows"] = serde_json::json!([
        { "start": 1, "end": 2, "origin": { "x": 40.0, "y": 140.0, "coordinate": "PAGE" }, "questionGap": { "x": 20.0, "y": 0.0 } }
    ]);
    let spec = serde_json::from_value(value).unwrap();
    let error = asts_to_region_batch_request("req-bad-origin", spec, vec![AstsSheetInput { sheet_id: "s1".into(), business_id: None, oss_key: "s1.pdf".into() }]).unwrap_err();
    assert_eq!(error.code(), "invalid_row_origin");
}
```

- [ ] **Step 2: Run validation tests**

Run:

```bash
rtk cargo test -p vision-service asts_omr_rejects
```

Expected: PASS after Task 2 validation implementation. If a test fails, update only `asts_api.rs` validation logic until it passes.

- [ ] **Step 3: Commit Task 3**

```bash
git add services/vision-service/src/asts_api.rs services/vision-service/tests/asts_api.rs
git commit -m "test: cover asts omr layout validation"
```

## Task 4: Verify adapter-generated OMR layout recognizes marked bubbles

**Files:**
- Modify: `services/vision-service/tests/region_recognition.rs`

- [ ] **Step 1: Write failing integration-style recognition test**

Add a test that builds an ASTS request, stores a synthetic 300-DPI grayscale image, and asserts the existing recognizer receives the expected OMR layout or the real pixel OMR recognizer returns `q1 = A`. Use existing `FakeRegionObjectStore` patterns in `region_recognition.rs`. The image should have a white crop with one dark bubble at the adapter-computed pixel ROI.

Test skeleton:

```rust
#[tokio::test]
async fn asts_converted_omr_layout_recognizes_marked_bubble() {
    // Build ASTS spec with region x=0, y=0, width=80pt, height=40pt, dpi=300.
    // Bubble 12pt = 50px. Options gap 14pt = 58.33px.
    // Put a dark square in the first bubble ROI.
    // Convert ASTS to RegionBatchRequest.
    // Run RegionRecognitionService with PixelOmrRecognizer.
    // Assert response.sheets[0].regions[0].omr.fields["q1"].value == "A".
}
```

Use exact assertion style matching existing OMR tests once the response field access is visible in `region_recognition.rs`.

- [ ] **Step 2: Run the new recognition test**

Run:

```bash
rtk cargo test -p vision-service asts_converted_omr_layout_recognizes_marked_bubble
```

Expected: FAIL first if any missing wiring exists, then PASS after small fixes.

- [ ] **Step 3: Commit Task 4**

```bash
git add services/vision-service/tests/region_recognition.rs
git commit -m "test: verify asts converted omr recognition"
```

## Task 5: Full verification and docs status

**Files:**
- Modify only if needed: `services/vision-service/examples/region-recognition-request.json` or add an ASTS example later.

- [ ] **Step 1: Format**

Run:

```bash
rtk cargo fmt --check
```

Expected: PASS. If it fails, run `rtk cargo fmt`, then rerun `rtk cargo fmt --check`.

- [ ] **Step 2: Focused tests**

Run:

```bash
rtk cargo test -p vision-service asts
rtk cargo test -p vision-service omr
```

Expected: all focused tests PASS.

- [ ] **Step 3: Full service tests**

Run:

```bash
rtk cargo test -p vision-service
```

Expected: all tests PASS.

- [ ] **Step 4: Review diff and status**

Run:

```bash
rtk git diff
rtk git status --short
```

Expected: only intentional changes remain. The user-owned template spec doc may remain untracked if it was not part of this implementation.

- [ ] **Step 5: Final commit if needed**

If formatting or example changes remain:

```bash
git add services/vision-service/src services/vision-service/tests services/vision-service/examples
git commit -m "chore: finalize asts omr accuracy support"
```

## Self-review

- Spec coverage: ASTS serde model, adapter, pt-to-px conversion, rows support, PAGE/REGION origin handling, validation, and recognition verification are covered.
- Placeholder scan: no task uses TBD or unspecified implementation without a concrete code path. The only flexible section is the integration test field access because it depends on existing response structs, and the task names the exact assertion intent.
- Type consistency: `AstsTemplateSpec`, `AstsSheetInput`, and `asts_to_region_batch_request` are consistently named across tasks.
