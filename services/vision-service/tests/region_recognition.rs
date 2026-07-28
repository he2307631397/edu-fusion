use async_trait::async_trait;
use fusion_core::ImageSize;
use omr_engine::{pdf_render::PdfRenderOptions, GrayImageBuffer};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};
use vision_service::region_api::{
    OmrDirection, OmrLayoutRule, RegionBatchLimits, RegionBatchRegion, RegionBatchRequest,
    RegionBatchSheet, RegionMethod, RegionRect, RegionRule,
};
use vision_service::region_image::encode_gray_png_bytes;
use vision_service::region_recognition::{
    BatchStatus, OcrRecognitionOutput, OmrRecognitionOutput, RegionObjectStore,
    RegionOcrRecognizer, RegionOmrRecognizer, RegionRecognitionOptions, RegionRecognitionService,
    SheetStatus,
};
use vision_service::region_rules::RegionRuleRegistry;

#[tokio::test]
async fn orchestrates_batch_crops_archives_rules_and_partial_failures() {
    let source = GrayImageBuffer::new(
        ImageSize {
            width: 4,
            height: 3,
        },
        vec![1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12],
    )
    .unwrap();
    let source_png = encode_gray_png_bytes(&source).unwrap();

    let store = FakeRegionObjectStore::new();
    store.insert("sheet-001.png", source_png);

    let registry = RegionRuleRegistry::from_toml_str(
        r#"
        [[templates]]
        template_id = "template-a-v1"

        [templates.rules.choice_a]
        method = "omr"
        question_count = 1
        options = ["A", "B", "C", "D"]
        orientation = "horizontal"
        multi_select = false
        question_order = "left_to_right"
        option_order = "left_to_right"
        threshold_policy = "auto"
        "#,
    )
    .unwrap();

    let service = RegionRecognitionService::new(
        store.clone(),
        registry,
        FakeOcrRecognizer::default(),
        FakeOmrRecognizer::default(),
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits {
                max_sheets_per_request: 10,
                max_regions_per_sheet: 10,
            },
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );

    let mut request_rules = BTreeMap::new();
    request_rules.insert("student_name".to_string(), RegionRule::ocr("names"));

    let request = RegionBatchRequest {
        request_id: "req-001".to_string(),
        template_id: "template-a-v1".to_string(),
        recognition_rules: Some(request_rules),
        sheets: vec![
            RegionBatchSheet {
                sheet_id: "sheet-001".to_string(),
                business_id: Some("biz-001".to_string()),
                oss_key: "sheet-001.png".to_string(),
                regions: vec![
                    region(
                        "student_name",
                        "student_name",
                        RegionMethod::Ocr,
                        1.0,
                        1.0,
                        2.0,
                        2.0,
                    ),
                    region(
                        "choice_a",
                        "choice_a",
                        RegionMethod::Omr,
                        0.0,
                        0.0,
                        2.0,
                        1.0,
                    ),
                    region("essay", "essay", RegionMethod::Ocr, 0.0, 0.0, 1.0, 1.0),
                ],
            },
            RegionBatchSheet {
                sheet_id: "sheet-002".to_string(),
                business_id: Some("biz-002".to_string()),
                oss_key: "missing-sheet.png".to_string(),
                regions: vec![region(
                    "student_name",
                    "student_name",
                    RegionMethod::Ocr,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                )],
            },
        ],
    };

    let response = service.recognize(request).await.unwrap();

    assert_eq!(response.request_id, "req-001");
    assert_eq!(response.template_id, "template-a-v1");
    assert_eq!(response.status, BatchStatus::PartialSucceeded);
    assert_eq!(response.status.as_str(), "partial_succeeded");
    assert_eq!(response.sheets.len(), 2);

    let first = &response.sheets[0];
    assert_eq!(first.sheet_id, "sheet-001");
    assert_eq!(first.business_id.as_deref(), Some("biz-001"));
    assert_eq!(first.status, SheetStatus::PartialSucceeded);
    assert_eq!(first.regions.len(), 3);
    assert!(first.error.is_none());

    let ocr_region = &first.regions[0];
    assert_eq!(ocr_region.region_id, "student_name");
    assert_eq!(ocr_region.status.as_str(), "succeeded");
    assert_eq!(ocr_region.rule_source.as_deref(), Some("request"));
    assert_eq!(
        ocr_region.archive.as_ref().unwrap().artifact_type.as_str(),
        "crop_png"
    );
    assert!(ocr_region
        .archive
        .as_ref()
        .unwrap()
        .oss_key
        .contains("archive/req-001/template-a-v1/sheet-001/student_name.png"));
    assert_eq!(
        ocr_region.ocr.as_ref().unwrap().text,
        "ocr:student_name:2x2"
    );

    let omr_region = &first.regions[1];
    assert_eq!(omr_region.region_id, "choice_a");
    assert_eq!(omr_region.rule_source.as_deref(), Some("registry"));
    let omr = omr_region.omr.as_ref().expect("omr output is present");
    assert_eq!(omr.fields.get("q1"), Some(&"A".to_string()));
    assert_eq!(omr.answers, vec!["A".to_string()]);

    let missing_rule = &first.regions[2];
    assert_eq!(missing_rule.status.as_str(), "failed");
    assert_eq!(missing_rule.error.as_ref().unwrap().code, "missing_rule");
    assert!(missing_rule.archive.is_none());

    let second = &response.sheets[1];
    assert_eq!(second.sheet_id, "sheet-002");
    assert_eq!(second.business_id.as_deref(), Some("biz-002"));
    assert_eq!(second.status, SheetStatus::Failed);
    assert_eq!(second.error.as_ref().unwrap().code, "image_read_failed");
    assert!(second.regions.is_empty());

    assert_eq!(
        store.get_calls(),
        vec!["sheet-001.png", "missing-sheet.png"]
    );
    let puts = store.puts();
    assert_eq!(puts.len(), 2);
    assert_eq!(
        puts[0].0,
        "archive/req-001/template-a-v1/sheet-001/student_name.png"
    );
    assert_eq!(decode_crop_pixels(&puts[0].1), vec![6, 7, 10, 11]);
    assert_eq!(
        puts[1].0,
        "archive/req-001/template-a-v1/sheet-001/choice_a.png"
    );
    assert_eq!(decode_crop_pixels(&puts[1].1), vec![1, 2]);
}

#[tokio::test]
async fn rejects_region_when_declared_method_differs_from_resolved_rule_method() {
    let source = GrayImageBuffer::new(
        ImageSize {
            width: 2,
            height: 2,
        },
        vec![1, 2, 3, 4],
    )
    .unwrap();
    let source_png = encode_gray_png_bytes(&source).unwrap();
    let store = FakeRegionObjectStore::new();
    store.insert("sheet.png", source_png);

    let mut request_rules = BTreeMap::new();
    request_rules.insert("student_name".to_string(), RegionRule::ocr("names"));
    let service = service_with_options(
        store.clone(),
        RegionRuleRegistry::empty(),
        RegionRecognitionOptions::default(),
    );

    let response = service
        .recognize(RegionBatchRequest {
            request_id: "req-001".to_string(),
            template_id: "template-a-v1".to_string(),
            recognition_rules: Some(request_rules),
            sheets: vec![RegionBatchSheet {
                sheet_id: "sheet-001".to_string(),
                business_id: None,
                oss_key: "sheet.png".to_string(),
                regions: vec![region(
                    "student_name",
                    "student_name",
                    RegionMethod::Omr,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                )],
            }],
        })
        .await
        .unwrap();

    assert_eq!(response.status, BatchStatus::Failed);
    assert_eq!(response.sheets[0].regions[0].status.as_str(), "failed");
    assert_eq!(
        response.sheets[0].regions[0].error.as_ref().unwrap().code,
        "region_method_mismatch"
    );
    assert!(store.puts().is_empty());
}

#[tokio::test]
async fn rejects_source_image_that_exceeds_in_memory_byte_limit_before_decoding_or_archiving() {
    let source = GrayImageBuffer::new(
        ImageSize {
            width: 2,
            height: 2,
        },
        vec![1, 2, 3, 4],
    )
    .unwrap();
    let source_png = encode_gray_png_bytes(&source).unwrap();
    let store = FakeRegionObjectStore::new();
    store.insert("sheet.png", source_png);
    let service = service_with_options(
        store.clone(),
        RegionRuleRegistry::empty(),
        RegionRecognitionOptions {
            max_source_image_bytes_in_memory: 1,
            ..RegionRecognitionOptions::default()
        },
    );

    let mut request_rules = BTreeMap::new();
    request_rules.insert("student_name".to_string(), RegionRule::ocr("names"));
    let response = service
        .recognize(RegionBatchRequest {
            request_id: "req-001".to_string(),
            template_id: "template-a-v1".to_string(),
            recognition_rules: Some(request_rules),
            sheets: vec![RegionBatchSheet {
                sheet_id: "sheet-001".to_string(),
                business_id: None,
                oss_key: "sheet.png".to_string(),
                regions: vec![region(
                    "student_name",
                    "student_name",
                    RegionMethod::Ocr,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                )],
            }],
        })
        .await
        .unwrap();

    assert_eq!(response.status, BatchStatus::Failed);
    assert_eq!(response.sheets[0].status, SheetStatus::Failed);
    assert_eq!(
        response.sheets[0].error.as_ref().unwrap().code,
        "source_image_too_large"
    );
    assert!(store.puts().is_empty());
}

#[tokio::test]
async fn pdf_decode_uses_configured_render_options() {
    let store = FakeRegionObjectStore::new();
    store.insert("sheet.pdf", b"%PDF-1.7\nnot a valid pdf".to_vec());
    let service = service_with_options(
        store.clone(),
        RegionRuleRegistry::empty(),
        RegionRecognitionOptions {
            pdf_render: PdfRenderOptions {
                page_number: 0,
                dpi: 200,
            },
            ..RegionRecognitionOptions::default()
        },
    );

    let response = service
        .recognize(RegionBatchRequest {
            request_id: "req-001".to_string(),
            template_id: "template-a-v1".to_string(),
            recognition_rules: None,
            sheets: vec![RegionBatchSheet {
                sheet_id: "sheet-001".to_string(),
                business_id: None,
                oss_key: "sheet.pdf".to_string(),
                regions: vec![region(
                    "student_name",
                    "student_name",
                    RegionMethod::Ocr,
                    0.0,
                    0.0,
                    1.0,
                    1.0,
                )],
            }],
        })
        .await
        .unwrap();

    assert_eq!(response.status, BatchStatus::Failed);
    assert_eq!(response.sheets[0].status, SheetStatus::Failed);
    let error = response.sheets[0].error.as_ref().expect("sheet error");
    assert_eq!(error.code, "image_decode_failed");
    assert!(error.message.contains("page_number"), "{}", error.message);
    assert!(store.puts().is_empty());
}

fn service_with_options(
    store: FakeRegionObjectStore,
    registry: RegionRuleRegistry,
    options: RegionRecognitionOptions,
) -> RegionRecognitionService<FakeRegionObjectStore, FakeOcrRecognizer, FakeOmrRecognizer> {
    RegionRecognitionService::new(
        store,
        registry,
        FakeOcrRecognizer::default(),
        FakeOmrRecognizer::default(),
        options,
    )
}

fn region(
    region_id: &str,
    region_type: &str,
    method: RegionMethod,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> RegionBatchRegion {
    RegionBatchRegion {
        region_id: region_id.to_string(),
        region_type: region_type.to_string(),
        method,
        region: RegionRect {
            x,
            y,
            width,
            height,
        },
    }
}

fn decode_crop_pixels(bytes: &[u8]) -> Vec<u8> {
    vision_service::region_image::decode_source_image(bytes, PdfRenderOptions::default())
        .unwrap()
        .image
        .pixels()
        .to_vec()
}

#[derive(Clone, Default)]
struct FakeRegionObjectStore {
    objects: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    gets: Arc<Mutex<Vec<String>>>,
    puts: Arc<Mutex<Vec<(String, Vec<u8>)>>>,
}

impl FakeRegionObjectStore {
    fn new() -> Self {
        Self::default()
    }

    fn insert(&self, key: &str, bytes: Vec<u8>) {
        self.objects.lock().unwrap().insert(key.to_string(), bytes);
    }

    fn get_calls(&self) -> Vec<String> {
        self.gets.lock().unwrap().clone()
    }

    fn puts(&self) -> Vec<(String, Vec<u8>)> {
        self.puts.lock().unwrap().clone()
    }
}

#[async_trait]
impl RegionObjectStore for FakeRegionObjectStore {
    async fn get_object_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        self.gets.lock().unwrap().push(key.to_string());
        self.objects
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| format!("not found: {key}"))
    }

    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.puts
            .lock()
            .unwrap()
            .push((key.to_string(), bytes.to_vec()));
        Ok(())
    }
}

#[derive(Clone, Default)]
struct FakeOcrRecognizer;

#[async_trait]
impl RegionOcrRecognizer for FakeOcrRecognizer {
    async fn recognize_ocr(
        &self,
        region_id: &str,
        profile: Option<&str>,
        crop: &GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String> {
        assert_eq!(profile, Some("names"));
        Ok(OcrRecognitionOutput {
            text: format!(
                "ocr:{region_id}:{}x{}",
                crop.size().width,
                crop.size().height
            ),
            confidence: 0.91,
        })
    }
}

#[derive(Clone, Default)]
struct FakeOmrRecognizer;

#[async_trait]
impl RegionOmrRecognizer for FakeOmrRecognizer {
    async fn recognize_omr(
        &self,
        _region_id: &str,
        layout: &OmrLayoutRule,
        crop: &GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String> {
        assert_eq!(layout.field_blocks[0].direction, OmrDirection::Horizontal);
        assert_eq!(crop.size().width, 2);
        let value = layout.field_blocks[0].bubble_values[0].clone();
        Ok(OmrRecognitionOutput {
            answers: vec![value.clone()],
            fields: BTreeMap::from([("q1".to_string(), value)]),
            confidence: 0.88,
        })
    }
}
