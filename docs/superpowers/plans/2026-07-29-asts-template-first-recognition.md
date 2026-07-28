# ASTS Template-First Recognition Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Refactor `/v1/answer-sheet-regions:recognize` so callers send the latest ASTS template spec and sheet inputs, while region crops and recognition rules are derived from the template for better accuracy.

**Architecture:** Add focused ASTS DTO and compiler modules. The public HTTP handler accepts `TemplateRecognitionRequest`, compiles it to an internal `RegionBatchRequest`, and reuses the existing crop/archive/OCR/OMR execution path. Old manual `regions` and `recognition_rules` are removed from the route contract and route tests.

**Tech Stack:** Rust, Axum, Serde, Tokio, existing `RegionRecognitionService`, existing `PixelOmrRecognizer`, integration tests in `services/vision-service/tests`.

---

## File structure

Create:

- `services/vision-service/src/template_api.rs`
  - Public ASTS template-first request DTOs and ASTS spec DTOs.
  - Enum deserialization for uppercase app values.
  - `TemplateRecognitionRequest::template_spec()` helper.

- `services/vision-service/src/template_compiler.rs`
  - Validates ASTS template input.
  - Compiles `TemplateRecognitionRequest` into internal `RegionBatchRequest`.
  - Returns stable `TemplateCompileError` codes.

- `services/vision-service/tests/template_api.rs`
  - DTO deserialization and public contract tests.

- `services/vision-service/tests/template_compiler.rs`
  - Compiler/validator tests.

Modify:

- `services/vision-service/src/lib.rs`
  - Export `template_api` and `template_compiler`.

- `services/vision-service/src/server/handlers.rs`
  - Change `/v1/answer-sheet-regions:recognize` handler JSON type from `RegionBatchRequest` to `TemplateRecognitionRequest`.
  - Compile template-first request before calling `region_service.recognize`.

- `services/vision-service/tests/region_http.rs`
  - Replace route tests that post old manual `regions`/`recognition_rules` shape.
  - Keep lower-level service tests that call `RegionRecognitionService::recognize` directly if they still test internals.

- `services/vision-service/tests/region_api_contract.rs`
  - Replace old public request contract tests with template-first request contract tests, or move internal `RegionBatchRequest` tests into compiler/service-specific tests only if needed.

Do not modify or commit:

- `services/vision-service/Cargo.toml`
- `services/vision-service/config/vision-service.toml`

They currently contain user-local edits.

---

## Task 1: Add ASTS template-first DTOs

**Files:**
- Create: `services/vision-service/src/template_api.rs`
- Modify: `services/vision-service/src/lib.rs`
- Test: `services/vision-service/tests/template_api.rs`

- [ ] **Step 1: Write failing DTO deserialization tests**

Create `services/vision-service/tests/template_api.rs`:

```rust
use std::fs;

use vision_service::template_api::{
    AstsCoordinate, AstsRecognitionEngine, AstsTemplateEnvelope, AstsTemplateSpec,
    TemplateRecognitionRequest,
};

#[test]
fn template_spec_deserializes_current_example_envelope() {
    let text = fs::read_to_string("examples/template-spec.json").unwrap();
    let envelope: AstsTemplateEnvelope = serde_json::from_str(&text).unwrap();
    let spec = envelope.into_spec().unwrap();

    assert_eq!(spec.document.page_count, Some(2));
    assert_eq!(spec.document.page_size.as_ref().unwrap().unit.as_deref(), Some("pt"));
    assert!(spec.regions.len() >= 3);

    let single_choice = spec
        .regions
        .iter()
        .find(|region| region.region_id == "single_choice")
        .unwrap();
    assert_eq!(single_choice.geometry.coordinate, AstsCoordinate::Page);
    assert_eq!(single_choice.recognition.engine, AstsRecognitionEngine::Omr);
    assert_eq!(
        single_choice.question.as_ref().unwrap().options,
        vec!["A", "B", "C", "D"]
    );
    assert_eq!(
        single_choice
            .recognition
            .omr
            .as_ref()
            .unwrap()
            .layout
            .as_ref()
            .unwrap()
            .rows
            .len(),
        2
    );
}

#[test]
fn template_first_request_accepts_direct_spec() {
    let request: TemplateRecognitionRequest = serde_json::from_value(serde_json::json!({
        "request_id": "req-template-001",
        "template_id": "ASTS-A4-001",
        "template_spec": minimal_template_spec_json(),
        "sheets": [{
            "sheet_id": "sheet-001",
            "business_id": "biz-001",
            "oss_key": "sheets/sheet-001.png"
        }]
    }))
    .unwrap();

    assert_eq!(request.request_id, "req-template-001");
    assert_eq!(request.sheets[0].business_id.as_deref(), Some("biz-001"));
    assert_eq!(request.template_spec().unwrap().regions[0].region_id, "name_area");
}

#[test]
fn template_first_request_rejects_manual_regions_and_rules() {
    let error = serde_json::from_value::<TemplateRecognitionRequest>(serde_json::json!({
        "request_id": "req-old-001",
        "template_id": "old-template",
        "recognition_rules": {},
        "sheets": [{
            "sheet_id": "sheet-001",
            "oss_key": "sheets/sheet-001.png",
            "regions": []
        }]
    }))
    .unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

fn minimal_template_spec_json() -> serde_json::Value {
    serde_json::json!({
        "document": {
            "pageCount": 1,
            "pageSize": { "width": 595.0, "height": 842.0, "unit": "pt" },
            "scan": { "dpi": 72, "color": "GRAY" }
        },
        "regions": [{
            "regionId": "name_area",
            "type": "NAME",
            "page": 1,
            "geometry": { "coordinate": "PAGE", "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 },
            "recognition": { "engine": "OCR", "profile": "HANDWRITING" }
        }]
    })
}
```

- [ ] **Step 2: Run the DTO test and verify it fails**

Run:

```bash
cd services/vision-service && rtk cargo test --test template_api
```

Expected: FAIL because `vision_service::template_api` does not exist.

- [ ] **Step 3: Add the module export**

Modify `services/vision-service/src/lib.rs`:

```rust
pub mod template_api;
pub mod template_compiler;
```

Add these below the existing module exports. `template_compiler` will be created in Task 2, so if compiling Task 1 alone, create a temporary empty `services/vision-service/src/template_compiler.rs` containing only:

```rust
//! ASTS template compiler. Implemented by the next task.
```

- [ ] **Step 4: Implement ASTS DTOs**

Create `services/vision-service/src/template_api.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRecognitionRequest {
    pub request_id: String,
    pub template_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template_spec: Option<AstsTemplateSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub template: Option<AstsTemplateEnvelope>,
    pub sheets: Vec<TemplateRecognitionSheet>,
}

impl TemplateRecognitionRequest {
    pub fn template_spec(&self) -> Result<&AstsTemplateSpec, TemplateRequestError> {
        match (&self.template_spec, &self.template) {
            (Some(spec), None) => Ok(spec),
            (None, Some(envelope)) => envelope.spec(),
            (Some(_), Some(_)) => Err(TemplateRequestError::new(
                "template_spec_conflict",
                "provide either template_spec or template, not both",
            )),
            (None, None) => Err(TemplateRequestError::new(
                "template_spec_missing",
                "template-first recognition requires template_spec or template",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateRequestError {
    code: String,
    message: String,
}

impl TemplateRequestError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }

    pub fn code(&self) -> &str { &self.code }
    pub fn message(&self) -> &str { &self.message }
}

impl std::fmt::Display for TemplateRequestError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for TemplateRequestError {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TemplateRecognitionSheet {
    pub sheet_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub business_id: Option<String>,
    pub oss_key: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsTemplateEnvelope {
    #[serde(default)]
    pub code: Option<i32>,
    #[serde(default)]
    pub msg: Option<String>,
    pub data: AstsTemplateEnvelopeData,
}

impl AstsTemplateEnvelope {
    pub fn spec(&self) -> Result<&AstsTemplateSpec, TemplateRequestError> {
        Ok(&self.data.spec)
    }

    pub fn into_spec(self) -> Result<AstsTemplateSpec, TemplateRequestError> {
        Ok(self.data.spec)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsTemplateEnvelopeData {
    pub spec: AstsTemplateSpec,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsTemplateSpec {
    pub document: AstsDocumentSpec,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub calibration: Option<serde_json::Value>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub regions: Vec<AstsRegionSpec>,
    #[serde(rename = "outputSchema", default, skip_serializing_if = "Option::is_none")]
    pub output_schema: Option<serde_json::Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsDocumentSpec {
    #[serde(rename = "pageCount", default)]
    pub page_count: Option<u32>,
    #[serde(rename = "pageSize", default)]
    pub page_size: Option<AstsPageSize>,
    #[serde(default)]
    pub scan: Option<AstsScanSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsPageSize {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub unit: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsScanSpec {
    #[serde(default)]
    pub dpi: Option<u16>,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsRegionSpec {
    #[serde(rename = "regionId")]
    pub region_id: String,
    #[serde(rename = "type")]
    pub region_type: String,
    pub page: u32,
    pub geometry: AstsGeometrySpec,
    #[serde(default)]
    pub question: Option<AstsQuestionSpec>,
    pub recognition: AstsRecognitionSpec,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsGeometrySpec {
    pub coordinate: AstsCoordinate,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstsCoordinate {
    Page,
    Region,
    Image,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsRecognitionSpec {
    pub engine: AstsRecognitionEngine,
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub ocr: Option<serde_json::Value>,
    #[serde(default)]
    pub omr: Option<AstsOmrConfig>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstsRecognitionEngine {
    Ocr,
    Omr,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsOmrConfig {
    #[serde(default)]
    pub bubble: Option<AstsBubbleSpec>,
    #[serde(default)]
    pub layout: Option<AstsLayoutSpec>,
    #[serde(default)]
    pub threshold: Option<AstsThresholdSpec>,
    #[serde(rename = "multipleEnabled", default)]
    pub multiple_enabled: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsBubbleSpec {
    pub width: f32,
    pub height: f32,
    #[serde(default)]
    pub shape: Option<String>,
    #[serde(default)]
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsLayoutSpec {
    pub direction: AstsLayoutDirection,
    #[serde(rename = "questionGap", default)]
    pub question_gap: Option<AstsGapSpec>,
    #[serde(rename = "optionGap", default)]
    pub option_gap: Option<AstsGapSpec>,
    #[serde(default)]
    pub rows: Vec<AstsLayoutRowSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstsLayoutDirection {
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsGapSpec {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsLayoutRowSpec {
    pub start: u32,
    pub end: u32,
    pub origin: AstsPointSpec,
    #[serde(rename = "questionGap", default)]
    pub question_gap: Option<AstsGapSpec>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsPointSpec {
    pub coordinate: AstsCoordinate,
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsThresholdSpec {
    #[serde(default)]
    pub filled: Option<f32>,
    #[serde(default)]
    pub empty: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AstsQuestionSpec {
    #[serde(rename = "type")]
    pub question_type: AstsQuestionType,
    pub start: u32,
    pub end: u32,
    #[serde(default)]
    pub options: Vec<String>,
    #[serde(default)]
    pub items: Vec<serde_json::Value>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AstsQuestionType {
    SingleChoice,
    MultipleChoice,
    FillBlank,
}
```

- [ ] **Step 5: Run test to verify DTOs pass**

Run:

```bash
cd services/vision-service && rtk cargo test --test template_api
```

Expected: all tests in `template_api` pass.

- [ ] **Step 6: Commit DTO work**

Run:

```bash
git add services/vision-service/src/lib.rs services/vision-service/src/template_api.rs services/vision-service/src/template_compiler.rs services/vision-service/tests/template_api.rs
git commit -m "feat(vision): add ASTS template request DTOs"
```

---

## Task 2: Add template compiler and validator

**Files:**
- Modify: `services/vision-service/src/template_compiler.rs`
- Test: `services/vision-service/tests/template_compiler.rs`

- [ ] **Step 1: Write failing compiler tests**

Create `services/vision-service/tests/template_compiler.rs`:

```rust
use vision_service::region_api::{OmrCoordinate, OmrFieldType, RegionMethod};
use vision_service::template_api::TemplateRecognitionRequest;
use vision_service::template_compiler::{TemplateCompileError, TemplateRecognitionCompiler};

#[test]
fn template_compiler_emits_internal_regions_and_rules_for_omr_rows() {
    let request: TemplateRecognitionRequest = serde_json::from_value(template_request_json()).unwrap();

    let compiled = TemplateRecognitionCompiler::compile(request).unwrap();

    assert_eq!(compiled.request.request_id, "req-template-001");
    assert_eq!(compiled.request.sheets.len(), 1);
    assert_eq!(compiled.request.sheets[0].regions.len(), 2);

    let ocr_region = &compiled.request.sheets[0].regions[0];
    assert_eq!(ocr_region.region_id, "name_area");
    assert_eq!(ocr_region.method, RegionMethod::Ocr);
    assert_eq!(ocr_region.region.x, 0.0);
    assert_eq!(ocr_region.region.y, 0.0);

    let omr_region = &compiled.request.sheets[0].regions[1];
    assert_eq!(omr_region.region_id, "single_choice");
    assert_eq!(omr_region.method, RegionMethod::Omr);

    let omr_rule = compiled.request.recognition_rules.as_ref().unwrap().get("single_choice").unwrap();
    let layout = omr_rule.layout.as_ref().unwrap();
    assert_eq!(layout.bubble_dimensions.width, 4.0);
    assert_eq!(layout.bubble_dimensions.height, 4.0);
    assert_eq!(layout.output_columns, vec!["q1", "q2", "q3"]);
    assert_eq!(layout.field_blocks.len(), 2);
    assert_eq!(layout.field_blocks[0].field_type, OmrFieldType::SingleChoice);
    assert_eq!(layout.field_blocks[0].field_labels, vec!["q1", "q2"]);
    assert_eq!(layout.field_blocks[0].bubble_values, vec!["A", "B"]);
    assert_eq!(layout.field_blocks[0].origin.coordinate, Some(OmrCoordinate::Page));
    assert_eq!(layout.field_blocks[1].field_labels, vec!["q3"]);
}

#[test]
fn template_compiler_rejects_omr_without_rows() {
    let mut value = template_request_json();
    value["template_spec"]["regions"][1]["recognition"]["omr"]["layout"]["rows"] = serde_json::json!([]);
    let request: TemplateRecognitionRequest = serde_json::from_value(value).unwrap();

    let error = TemplateRecognitionCompiler::compile(request).unwrap_err();

    assert_eq!(error.code(), "omr_missing_layout_rows");
    assert!(error.message().contains("single_choice"));
}

#[test]
fn template_compiler_rejects_missing_bubble_dimensions() {
    let mut value = template_request_json();
    value["template_spec"]["regions"][1]["recognition"]["omr"]["bubble"]["width"] = serde_json::json!(0.0);
    let request: TemplateRecognitionRequest = serde_json::from_value(value).unwrap();

    let error = TemplateRecognitionCompiler::compile(request).unwrap_err();

    assert_eq!(error.code(), "omr_invalid_bubble_dimensions");
}

#[test]
fn template_compiler_rejects_region_coordinate_image_for_now() {
    let mut value = template_request_json();
    value["template_spec"]["regions"][0]["geometry"]["coordinate"] = serde_json::json!("IMAGE");
    let request: TemplateRecognitionRequest = serde_json::from_value(value).unwrap();

    let error = TemplateRecognitionCompiler::compile(request).unwrap_err();

    assert_eq!(error.code(), "region_unsupported_coordinate");
}

fn template_request_json() -> serde_json::Value {
    serde_json::json!({
        "request_id": "req-template-001",
        "template_id": "ASTS-A4-001",
        "template_spec": {
            "document": {
                "pageCount": 1,
                "pageSize": { "width": 100.0, "height": 100.0, "unit": "pt" },
                "scan": { "dpi": 72, "color": "GRAY" }
            },
            "regions": [
                {
                    "regionId": "name_area",
                    "type": "NAME",
                    "page": 1,
                    "geometry": { "coordinate": "PAGE", "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 },
                    "recognition": { "engine": "OCR", "profile": "HANDWRITING" }
                },
                {
                    "regionId": "single_choice",
                    "type": "QUESTION_BLOCK",
                    "page": 1,
                    "geometry": { "coordinate": "PAGE", "x": 10.0, "y": 10.0, "width": 20.0, "height": 10.0 },
                    "question": { "type": "SINGLE_CHOICE", "start": 1, "end": 3, "options": ["A", "B"] },
                    "recognition": {
                        "engine": "OMR",
                        "omr": {
                            "bubble": { "width": 4.0, "height": 4.0, "shape": "SQUARE" },
                            "layout": {
                                "direction": "HORIZONTAL",
                                "optionGap": { "x": 5.0, "y": 0.0 },
                                "questionGap": { "x": 8.0, "y": 0.0 },
                                "rows": [
                                    { "start": 1, "end": 2, "origin": { "coordinate": "PAGE", "x": 12.0, "y": 12.0 }, "questionGap": { "x": 8.0, "y": 0.0 } },
                                    { "start": 3, "end": 3, "origin": { "coordinate": "PAGE", "x": 12.0, "y": 18.0 }, "questionGap": { "x": 8.0, "y": 0.0 } }
                                ]
                            },
                            "multipleEnabled": false,
                            "threshold": { "filled": 0.5, "empty": 0.2 }
                        }
                    }
                }
            ]
        },
        "sheets": [{ "sheet_id": "sheet-001", "business_id": "biz-001", "oss_key": "sheets/sheet-001.png" }]
    })
}
```

- [ ] **Step 2: Run compiler tests and verify failure**

Run:

```bash
cd services/vision-service && rtk cargo test --test template_compiler
```

Expected: FAIL because `TemplateRecognitionCompiler::compile` and related types are not implemented.

- [ ] **Step 3: Implement compiler types and errors**

Replace `services/vision-service/src/template_compiler.rs` with:

```rust
use std::collections::BTreeMap;

use crate::region_api::{
    OmrBubbleDimensions, OmrCoordinate, OmrDirection, OmrFieldBlock, OmrFieldType, OmrGap,
    OmrLayoutRule, OmrPageDimensions, OmrPoint, RegionBatchRegion, RegionBatchRequest,
    RegionBatchSheet, RegionMethod, RegionRect, RegionRule,
};
use crate::template_api::{
    AstsCoordinate, AstsLayoutDirection, AstsQuestionType, AstsRecognitionEngine, AstsRegionSpec,
    AstsTemplateSpec, TemplateRecognitionRequest,
};

#[derive(Debug, Clone, PartialEq)]
pub struct CompiledTemplateRecognitionRequest {
    pub request: RegionBatchRequest,
    pub warnings: Vec<TemplateCompileWarning>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateCompileWarning {
    pub code: String,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateCompileError {
    code: String,
    message: String,
}

impl TemplateCompileError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self { code: code.into(), message: message.into() }
    }

    pub fn code(&self) -> &str { &self.code }
    pub fn message(&self) -> &str { &self.message }
}

impl std::fmt::Display for TemplateCompileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for TemplateCompileError {}

pub struct TemplateRecognitionCompiler;

impl TemplateRecognitionCompiler {
    pub fn compile(
        request: TemplateRecognitionRequest,
    ) -> Result<CompiledTemplateRecognitionRequest, TemplateCompileError> {
        let spec = request
            .template_spec()
            .map_err(|error| TemplateCompileError::new(error.code(), error.message()))?
            .clone();
        compile_request(request, &spec)
    }
}

fn compile_request(
    request: TemplateRecognitionRequest,
    spec: &AstsTemplateSpec,
) -> Result<CompiledTemplateRecognitionRequest, TemplateCompileError> {
    if spec.regions.is_empty() {
        return Err(TemplateCompileError::new(
            "template_missing_regions",
            "template spec must contain at least one region",
        ));
    }
    if request.sheets.is_empty() {
        return Err(TemplateCompileError::new(
            "empty_sheets",
            "template recognition request must contain at least one sheet",
        ));
    }

    let mut recognition_rules = BTreeMap::new();
    let mut compiled_regions = Vec::with_capacity(spec.regions.len());
    for region in &spec.regions {
        let (batch_region, rule) = compile_region(region, spec)?;
        recognition_rules.insert(region.region_id.clone(), rule);
        compiled_regions.push(batch_region);
    }

    let sheets = request
        .sheets
        .into_iter()
        .map(|sheet| RegionBatchSheet {
            sheet_id: sheet.sheet_id,
            business_id: sheet.business_id,
            oss_key: sheet.oss_key,
            regions: compiled_regions.clone(),
        })
        .collect();

    Ok(CompiledTemplateRecognitionRequest {
        request: RegionBatchRequest {
            request_id: request.request_id,
            template_id: request.template_id,
            recognition_rules: Some(recognition_rules),
            sheets,
        },
        warnings: Vec::new(),
    })
}

fn compile_region(
    region: &AstsRegionSpec,
    spec: &AstsTemplateSpec,
) -> Result<(RegionBatchRegion, RegionRule), TemplateCompileError> {
    if region.geometry.width <= 0.0 || region.geometry.height <= 0.0 {
        return Err(TemplateCompileError::new(
            "region_invalid_geometry",
            format!("region {} geometry width/height must be positive", region.region_id),
        ));
    }
    if region.geometry.coordinate != AstsCoordinate::Page {
        return Err(TemplateCompileError::new(
            "region_unsupported_coordinate",
            format!("region {} must use PAGE geometry in this phase", region.region_id),
        ));
    }

    let method = match region.recognition.engine {
        AstsRecognitionEngine::Ocr => RegionMethod::Ocr,
        AstsRecognitionEngine::Omr => RegionMethod::Omr,
    };
    let batch_region = RegionBatchRegion {
        region_id: region.region_id.clone(),
        region_type: region.region_id.clone(),
        method,
        region: RegionRect {
            x: region.geometry.x,
            y: region.geometry.y,
            width: region.geometry.width,
            height: region.geometry.height,
        },
    };
    let rule = match region.recognition.engine {
        AstsRecognitionEngine::Ocr => RegionRule {
            method: RegionMethod::Ocr,
            ocr_profile: region.recognition.profile.clone(),
            layout: None,
        },
        AstsRecognitionEngine::Omr => RegionRule {
            method: RegionMethod::Omr,
            ocr_profile: None,
            layout: Some(compile_omr_layout(region, spec)?),
        },
    };
    Ok((batch_region, rule))
}

fn compile_omr_layout(
    region: &AstsRegionSpec,
    spec: &AstsTemplateSpec,
) -> Result<OmrLayoutRule, TemplateCompileError> {
    let question = region.question.as_ref().ok_or_else(|| {
        TemplateCompileError::new(
            "omr_missing_question_options",
            format!("OMR region {} must define question options", region.region_id),
        )
    })?;
    if question.options.is_empty() {
        return Err(TemplateCompileError::new(
            "omr_missing_question_options",
            format!("OMR region {} must define at least one option", region.region_id),
        ));
    }
    let omr = region.recognition.omr.as_ref().ok_or_else(|| {
        TemplateCompileError::new(
            "omr_missing_config",
            format!("OMR region {} is missing recognition.omr", region.region_id),
        )
    })?;
    let bubble = omr.bubble.as_ref().ok_or_else(|| {
        TemplateCompileError::new(
            "omr_missing_bubble",
            format!("OMR region {} is missing bubble config", region.region_id),
        )
    })?;
    if bubble.width <= 0.0 || bubble.height <= 0.0 {
        return Err(TemplateCompileError::new(
            "omr_invalid_bubble_dimensions",
            format!("OMR region {} bubble width/height must be positive", region.region_id),
        ));
    }
    let layout = omr.layout.as_ref().ok_or_else(|| {
        TemplateCompileError::new(
            "omr_missing_layout_rows",
            format!("OMR region {} is missing layout", region.region_id),
        )
    })?;
    if layout.rows.is_empty() {
        return Err(TemplateCompileError::new(
            "omr_missing_layout_rows",
            format!("OMR region {} layout rows must not be empty", region.region_id),
        ));
    }

    let field_type = match (question.question_type, omr.multiple_enabled.unwrap_or(false)) {
        (AstsQuestionType::MultipleChoice, _) | (_, true) => OmrFieldType::MultipleChoice,
        _ => OmrFieldType::SingleChoice,
    };
    let bubbles_gap = layout.option_gap.unwrap_or(crate::template_api::AstsGapSpec { x: 0.0, y: 0.0 });
    let default_labels_gap = layout.question_gap.unwrap_or(crate::template_api::AstsGapSpec { x: 0.0, y: 0.0 });

    let mut output_columns = Vec::new();
    let mut field_blocks = Vec::with_capacity(layout.rows.len());
    for row in &layout.rows {
        if row.start > row.end || row.start < question.start || row.end > question.end {
            return Err(TemplateCompileError::new(
                "omr_invalid_row_range",
                format!("OMR region {} row {}..{} is outside question range", region.region_id, row.start, row.end),
            ));
        }
        validate_origin(region, spec, row.origin.coordinate, row.origin.x, row.origin.y)?;
        let labels = (row.start..=row.end)
            .map(|index| format!("q{index}"))
            .collect::<Vec<_>>();
        output_columns.extend(labels.iter().cloned());
        let labels_gap = row.question_gap.unwrap_or(default_labels_gap);
        field_blocks.push(OmrFieldBlock {
            field_type: field_type.clone(),
            field_labels: labels,
            bubble_values: question.options.clone(),
            origin: OmrPoint {
                coordinate: Some(match row.origin.coordinate {
                    AstsCoordinate::Page => OmrCoordinate::Page,
                    AstsCoordinate::Region => OmrCoordinate::Region,
                    AstsCoordinate::Image => {
                        return Err(TemplateCompileError::new(
                            "region_unsupported_coordinate",
                            format!("OMR region {} row origin IMAGE coordinate is unsupported", region.region_id),
                        ));
                    }
                }),
                x: row.origin.x,
                y: row.origin.y,
            },
            bubbles_gap: OmrGap { x: bubbles_gap.x, y: bubbles_gap.y },
            labels_gap: OmrGap { x: labels_gap.x, y: labels_gap.y },
            direction: match layout.direction {
                AstsLayoutDirection::Horizontal => OmrDirection::Horizontal,
                AstsLayoutDirection::Vertical => OmrDirection::Vertical,
            },
            method: Some(RegionMethod::Omr),
        });
    }

    Ok(OmrLayoutRule {
        page_dimensions: spec.document.page_size.map(|page| OmrPageDimensions { width: page.width, height: page.height }),
        bubble_dimensions: OmrBubbleDimensions { width: bubble.width, height: bubble.height },
        field_blocks,
        output_columns,
    })
}

fn validate_origin(
    region: &AstsRegionSpec,
    spec: &AstsTemplateSpec,
    coordinate: AstsCoordinate,
    x: f32,
    y: f32,
) -> Result<(), TemplateCompileError> {
    match coordinate {
        AstsCoordinate::Page => {
            if let Some(page) = spec.document.page_size {
                if x < 0.0 || y < 0.0 || x > page.width || y > page.height {
                    return Err(TemplateCompileError::new(
                        "omr_page_origin_outside_page",
                        format!("OMR region {} page origin is outside declared page", region.region_id),
                    ));
                }
            }
        }
        AstsCoordinate::Region => {
            if x < 0.0 || y < 0.0 || x > region.geometry.width || y > region.geometry.height {
                return Err(TemplateCompileError::new(
                    "omr_region_origin_outside_region",
                    format!("OMR region {} region origin is outside region geometry", region.region_id),
                ));
            }
        }
        AstsCoordinate::Image => {
            return Err(TemplateCompileError::new(
                "region_unsupported_coordinate",
                format!("OMR region {} IMAGE coordinate is unsupported", region.region_id),
            ));
        }
    }
    Ok(())
}
```

- [ ] **Step 4: Run compiler tests**

Run:

```bash
cd services/vision-service && rtk cargo test --test template_compiler
```

Expected: all compiler tests pass.

- [ ] **Step 5: Run DTO tests too**

Run:

```bash
cd services/vision-service && rtk cargo test --test template_api
```

Expected: all DTO tests pass.

- [ ] **Step 6: Commit compiler work**

Run:

```bash
git add services/vision-service/src/template_compiler.rs services/vision-service/tests/template_compiler.rs
git commit -m "feat(vision): compile ASTS template recognition rules"
```

---


## Task 3: Wire `/v1/answer-sheet-regions:recognize` to template-first request

**Files:**
- Modify: `services/vision-service/src/server/handlers.rs`
- Test: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Write failing route tests for template-first request**

In `services/vision-service/tests/region_http.rs`, update `recognize_regions_route_returns_batch_response_from_injected_service` so it posts this template-first request:

```rust
let request = serde_json::json!({
    "request_id": "req-http-001",
    "template_id": "template-http-v1",
    "template_spec": {
        "document": {
            "pageCount": 1,
            "pageSize": { "width": 10.0, "height": 10.0, "unit": "pt" },
            "scan": { "dpi": 72, "color": "GRAY" }
        },
        "regions": [
            {
                "regionId": "answer-1",
                "type": "ANSWER_TEXT",
                "page": 1,
                "geometry": { "coordinate": "PAGE", "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 },
                "recognition": { "engine": "OCR", "profile": "default" }
            },
            {
                "regionId": "choice-a",
                "type": "QUESTION_BLOCK",
                "page": 1,
                "geometry": { "coordinate": "PAGE", "x": 2.0, "y": 0.0, "width": 1.0, "height": 1.0 },
                "question": { "type": "SINGLE_CHOICE", "start": 1, "end": 1, "options": ["A", "B", "C", "D"] },
                "recognition": {
                    "engine": "OMR",
                    "omr": {
                        "bubble": { "width": 1.0, "height": 1.0, "shape": "SQUARE" },
                        "layout": {
                            "direction": "HORIZONTAL",
                            "optionGap": { "x": 1.0, "y": 0.0 },
                            "questionGap": { "x": 0.0, "y": 0.0 },
                            "rows": [{ "start": 1, "end": 1, "origin": { "coordinate": "REGION", "x": 0.0, "y": 0.0 } }]
                        },
                        "multipleEnabled": false
                    }
                }
            }
        ]
    },
    "sheets": [{
        "sheet_id": "sheet-001",
        "business_id": "biz-001",
        "oss_key": "sheets/sheet-001.png"
    }]
});
```

Keep these assertions in the test:

```rust
assert_eq!(response.status(), StatusCode::OK);
let json = response_json(response).await;
assert_eq!(json["request_id"], "req-http-001");
assert_eq!(json["template_id"], "template-http-v1");
assert_eq!(json["status"], "succeeded");
assert_eq!(json["sheets"][0]["sheet_id"], "sheet-001");
assert_eq!(json["sheets"][0]["business_id"], "biz-001");
assert_eq!(json["sheets"][0]["regions"][0]["region_id"], "answer-1");
assert_eq!(json["sheets"][0]["regions"][0]["rule_source"], "request");
assert_eq!(json["sheets"][0]["regions"][0]["ocr"]["text"], "ocr:answer-1:2x1");
assert_eq!(json["sheets"][0]["regions"][0]["archive"]["oss_key"], "archive/req-http-001/template-http-v1/sheet-001/answer-1.png");
assert_eq!(json["sheets"][0]["regions"][1]["omr"]["fields"]["q1"], "A");
assert_eq!(json["sheets"][0]["regions"][1]["omr"]["answers"], serde_json::json!(["A"]));
assert_eq!(
    store.put_keys(),
    vec![
        "archive/req-http-001/template-http-v1/sheet-001/answer-1.png",
        "archive/req-http-001/template-http-v1/sheet-001/choice-a.png"
    ]
);
```

- [ ] **Step 2: Add an old-shape rejection route test**

Add this test to `services/vision-service/tests/region_http.rs`:

```rust
#[tokio::test]
async fn recognize_regions_route_rejects_old_manual_regions_shape() {
    let service = RegionRecognitionService::new(
        FakeRegionStore::default(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions::default(),
    );
    let request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let json = response_json(response).await;
    assert!(json["message"].as_str().unwrap().contains("unknown field"));
}
```

- [ ] **Step 3: Run route test and verify it fails**

Run:

```bash
cd services/vision-service && rtk cargo test --test region_http recognize_regions_route_returns_batch_response_from_injected_service recognize_regions_route_rejects_old_manual_regions_shape
```

Expected: FAIL because the route still deserializes `RegionBatchRequest`.

- [ ] **Step 4: Wire handler through compiler**

Modify imports in `services/vision-service/src/server/handlers.rs`:

```rust
use crate::template_api::TemplateRecognitionRequest;
use crate::template_compiler::TemplateRecognitionCompiler;
```

Change the handler signature and body:

```rust
pub async fn recognize_answer_sheet_regions<S, OCR, OMR>(
    State(state): State<AppState<S, OCR, OMR>>,
    request: Result<Json<TemplateRecognitionRequest>, JsonRejection>,
) -> Result<Json<RegionBatchResponse>, HttpError>
where
    S: RegionObjectStore,
    OCR: RegionOcrRecognizer,
    OMR: RegionOmrRecognizer,
{
    let Json(request) = request.map_err(|rejection| HttpError::BadRequest {
        message: format!("invalid JSON request body: {}", rejection.body_text()),
    })?;

    let compiled = TemplateRecognitionCompiler::compile(request).map_err(|error| {
        HttpError::BadRequest {
            message: format!("invalid ASTS template recognition request: {error}"),
        }
    })?;

    let response = state
        .region_service
        .recognize(compiled.request)
        .await
        .map_err(|error| {
            if error.kind() == &FusionErrorKind::InvalidInput {
                HttpError::BadRequest {
                    message: error.message().to_string(),
                }
            } else {
                HttpError::BadRequest {
                    message: error.to_string(),
                }
            }
        })?;
    Ok(Json(response))
}
```

- [ ] **Step 5: Run updated route tests**

Run:

```bash
cd services/vision-service && rtk cargo test --test region_http recognize_regions_route_returns_batch_response_from_injected_service recognize_regions_route_rejects_old_manual_regions_shape
```

Expected: both tests pass.

- [ ] **Step 6: Commit route wiring**

Run:

```bash
git add services/vision-service/src/server/handlers.rs services/vision-service/tests/region_http.rs
git commit -m "feat(vision): route region recognition through ASTS templates"
```

---

## Task 4: Replace old route contract tests with template-first contract tests

**Files:**
- Modify: `services/vision-service/tests/region_api_contract.rs`

- [ ] **Step 1: Replace old contract file content**

Replace `services/vision-service/tests/region_api_contract.rs` with:

```rust
use vision_service::template_api::{
    AstsCoordinate, AstsRecognitionEngine, TemplateRecognitionRequest,
};
use vision_service::template_compiler::TemplateRecognitionCompiler;

fn canonical_template_request_json() -> serde_json::Value {
    serde_json::json!({
        "request_id": "req-001",
        "template_id": "template-a-v1",
        "template_spec": {
            "document": {
                "pageCount": 1,
                "pageSize": { "width": 595.28, "height": 841.89, "unit": "pt" },
                "scan": { "dpi": 72, "color": "GRAY" }
            },
            "regions": [{
                "regionId": "choice_block_1_20",
                "type": "QUESTION_BLOCK",
                "page": 1,
                "geometry": { "coordinate": "PAGE", "x": 100.0, "y": 200.0, "width": 300.0, "height": 400.0 },
                "question": { "type": "SINGLE_CHOICE", "start": 1, "end": 1, "options": ["A", "B", "C", "D"] },
                "recognition": {
                    "engine": "OMR",
                    "omr": {
                        "bubble": { "width": 12.0, "height": 12.0, "shape": "SQUARE" },
                        "layout": {
                            "direction": "HORIZONTAL",
                            "optionGap": { "x": 36.0, "y": 0.0 },
                            "questionGap": { "x": 0.0, "y": 0.0 },
                            "rows": [{ "start": 1, "end": 1, "origin": { "coordinate": "REGION", "x": 24.0, "y": 18.0 } }]
                        },
                        "multipleEnabled": false
                    }
                }
            }]
        },
        "sheets": [{
            "sheet_id": "sheet-001",
            "business_id": "biz-001",
            "oss_key": "answer-sheets/001.png"
        }]
    })
}

#[test]
fn canonical_template_request_deserializes_and_compiles() {
    let request: TemplateRecognitionRequest = serde_json::from_value(canonical_template_request_json()).unwrap();

    assert_eq!(request.request_id, "req-001");
    assert_eq!(request.template_id, "template-a-v1");
    assert_eq!(request.sheets[0].business_id.as_deref(), Some("biz-001"));
    let spec = request.template_spec().unwrap();
    assert_eq!(spec.regions[0].geometry.coordinate, AstsCoordinate::Page);
    assert_eq!(spec.regions[0].recognition.engine, AstsRecognitionEngine::Omr);

    let compiled = TemplateRecognitionCompiler::compile(request).unwrap();
    assert_eq!(compiled.request.sheets[0].regions[0].region_id, "choice_block_1_20");
}

#[test]
fn unknown_top_level_field_is_rejected() {
    let mut value = canonical_template_request_json();
    value.as_object_mut().unwrap().insert("secret_id".into(), serde_json::json!("bad"));

    let error = serde_json::from_value::<TemplateRecognitionRequest>(value).unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn unknown_nested_template_field_is_rejected() {
    let mut value = canonical_template_request_json();
    value["template_spec"]["regions"][0]["recognition"]["omr"]["secret_key"] = serde_json::json!("bad");

    let error = serde_json::from_value::<TemplateRecognitionRequest>(value).unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn old_manual_recognition_rules_field_is_rejected() {
    let mut value = canonical_template_request_json();
    value.as_object_mut().unwrap().insert("recognition_rules".into(), serde_json::json!({}));

    let error = serde_json::from_value::<TemplateRecognitionRequest>(value).unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn old_sheet_regions_field_is_rejected() {
    let mut value = canonical_template_request_json();
    value["sheets"][0]["regions"] = serde_json::json!([]);

    let error = serde_json::from_value::<TemplateRecognitionRequest>(value).unwrap_err();

    assert!(error.to_string().contains("unknown field"));
}

#[test]
fn duplicate_sheet_id_is_rejected_by_compiler() {
    let mut value = canonical_template_request_json();
    let clone = value["sheets"][0].clone();
    value["sheets"].as_array_mut().unwrap().push(clone);
    let request: TemplateRecognitionRequest = serde_json::from_value(value).unwrap();

    let error = TemplateRecognitionCompiler::compile(request).unwrap_err();

    assert_eq!(error.code(), "duplicate_sheet_id");
}
```

- [ ] **Step 2: Add duplicate sheet validation to compiler**

In `compile_request` before compiling regions, add:

```rust
let mut sheet_ids = std::collections::BTreeSet::new();
for sheet in &request.sheets {
    if !sheet_ids.insert(sheet.sheet_id.clone()) {
        return Err(TemplateCompileError::new(
            "duplicate_sheet_id",
            format!("duplicate sheet_id {}", sheet.sheet_id),
        ));
    }
}
```

- [ ] **Step 3: Run contract tests**

Run:

```bash
cd services/vision-service && rtk cargo test --test region_api_contract
```

Expected: all contract tests pass.

- [ ] **Step 4: Commit contract replacement**

Run:

```bash
git add services/vision-service/src/template_compiler.rs services/vision-service/tests/region_api_contract.rs
git commit -m "test(vision): replace region route contract with ASTS template contract"
```

---

## Task 5: Preserve crop/archive behavior and PAGE-origin OMR normalization through template input

**Files:**
- Modify: `services/vision-service/tests/region_http.rs`

- [ ] **Step 1: Convert existing crop-position test to template-first request**

In `region_recognition_archives_crop_at_page_pt_region_position`, replace the old request JSON with:

```rust
let request = serde_json::json!({
    "request_id": "req-page-crop-001",
    "template_id": "template-page-crop-v1",
    "template_spec": {
        "document": {
            "pageCount": 1,
            "pageSize": { "width": 6.0, "height": 6.0, "unit": "pt" },
            "scan": { "dpi": 72, "color": "GRAY" }
        },
        "regions": [{
            "regionId": "answer-1",
            "type": "ANSWER_TEXT",
            "page": 1,
            "geometry": { "coordinate": "PAGE", "x": 2.0, "y": 3.0, "width": 2.0, "height": 2.0 },
            "recognition": { "engine": "OCR", "profile": "default" }
        }]
    },
    "sheets": [{
        "sheet_id": "sheet-001",
        "oss_key": "sheets/sheet-page.png"
    }]
});
```

Keep these assertions:

```rust
assert_eq!(response.status(), StatusCode::OK);
let archive = store
    .object("archive/req-page-crop-001/template-page-crop-v1/sheet-001/answer-1.png")
    .unwrap();
let image = image::load_from_memory(&archive).unwrap().to_luma8();
assert_eq!(image.dimensions(), (2, 2));
assert_eq!(image.as_raw(), &[32, 33, 42, 43]);
```

- [ ] **Step 2: Convert PAGE-origin OMR route test to template-first if present**

Search:

```bash
cd services/vision-service && rtk grep "coordinate\": \"page" tests/region_http.rs
```

For any `/v1/answer-sheet-regions:recognize` HTTP test that posts old `recognition_rules`, replace the request with `template_spec` containing an OMR region whose row origin is `{ "coordinate": "PAGE", "x": <same x>, "y": <same y> }`. Preserve the original expected OMR result and archive assertions.

- [ ] **Step 3: Run focused HTTP tests**

Run:

```bash
cd services/vision-service && rtk cargo test --test region_http region_recognition_archives_crop_at_page_pt_region_position recognize_regions_route
```

Expected: all matching focused HTTP tests pass.

- [ ] **Step 4: Commit preservation tests**

Run:

```bash
git add services/vision-service/tests/region_http.rs
git commit -m "test(vision): preserve crop archive with template recognition input"
```

---

## Task 6: Cleanup and full verification

**Files:**
- Modify only files changed by earlier tasks if compiler warnings or tests require small fixes.

- [ ] **Step 1: Search for old public request assumptions**

Run:

```bash
rtk grep "recognition_rules" services/vision-service/src services/vision-service/tests
rtk grep "\"regions\"" services/vision-service/tests/region_http.rs services/vision-service/tests/region_api_contract.rs
```

Expected:
- `recognition_rules` may remain in internal `RegionBatchRequest`, compiler output, and lower-level service tests.
- `recognition_rules` should not remain in public route request tests except the explicit old-shape rejection test.
- `sheets[].regions` should not remain in template-first public route happy-path tests.

- [ ] **Step 2: Run formatting**

Run:

```bash
cd services/vision-service && rtk cargo fmt --check
```

If it fails, run:

```bash
cd services/vision-service && rtk cargo fmt
```

Then re-run:

```bash
cd services/vision-service && rtk cargo fmt --check
```

Expected: PASS.

- [ ] **Step 3: Run focused tests**

Run:

```bash
cd services/vision-service && rtk cargo test --test template_api && rtk cargo test --test template_compiler && rtk cargo test --test region_api_contract && rtk cargo test --test region_rules && rtk cargo test --test region_http
```

Expected:
- `template_api`: PASS
- `template_compiler`: PASS
- `region_api_contract`: PASS
- `region_rules`: PASS
- `region_http`: PASS

- [ ] **Step 4: Inspect git diff and avoid local user edits**

Run:

```bash
rtk git status --short
rtk git diff --stat
```

Expected:
- Only ASTS template implementation/test files remain changed if not already committed.
- Do not stage `services/vision-service/Cargo.toml`.
- Do not stage `services/vision-service/config/vision-service.toml`.

- [ ] **Step 5: Commit final cleanup if needed**

If Task 6 required code/test fixes, commit only those files:

```bash
git add services/vision-service/src/template_api.rs services/vision-service/src/template_compiler.rs services/vision-service/src/server/handlers.rs services/vision-service/tests/template_api.rs services/vision-service/tests/template_compiler.rs services/vision-service/tests/region_api_contract.rs services/vision-service/tests/region_http.rs
git commit -m "chore(vision): finalize ASTS template recognition cleanup"
```

Do not include `services/vision-service/Cargo.toml` or `services/vision-service/config/vision-service.toml`.

---

## Self-review

**Spec coverage:**

- Template-first public request is covered by Tasks 1, 3, and 4.
- App envelope and direct `template_spec` are covered by Task 1.
- Uppercase enum values are covered by Task 1.
- Old public `regions` and `recognition_rules` rejection is covered by Tasks 1, 3, 4, and 6.
- OMR row expansion and PAGE/REGION origins are covered by Tasks 2 and 5.
- Hard validation errors are covered by Task 2 and extended by Task 4.
- Crop archive preservation is covered by Task 5.
- Focused verification suites are covered by Task 6.

**Known implementation guardrails:**

- The first slice intentionally reuses internal `RegionBatchRequest` and request-sourced `RegionRule` so OCR/OMR/crop/archive internals stay stable.
- `rule_source` may still report `request` internally because compiled template rules are injected as request rules. Rename to `template` only in a later response-contract cleanup if the app needs that distinction.
- Threshold fields are parsed in DTOs but not applied to `PixelOmrRecognizer` in this first slice. This matches the approved spec follow-up section.
