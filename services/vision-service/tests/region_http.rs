use std::collections::BTreeMap;
use std::ffi::OsString;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use image::{ImageBuffer, Luma};
use omr_engine::{pdf_render::PdfRenderOptions, GrayImageBuffer};
use serde_json::Value;
use tokio::sync::Barrier;
use tower::ServiceExt;
use vision_service::config::ServiceConfig;
#[cfg(not(feature = "franken-ocr"))]
use vision_service::recognizers::RuntimeOcrRecognizer;
use vision_service::region_api::{
    RegionBatchLimits, RegionBatchRequest, RegionBatchSheet, RegionMethod, RegionRect, RegionRule,
};
use vision_service::region_recognition::{
    OcrRecognitionOutput, OmrRecognitionOutput, RegionObjectStore, RegionOcrRecognizer,
    RegionOmrRecognizer, RegionRecognitionOptions, RegionRecognitionService,
};
use vision_service::region_rules::RegionRuleRegistry;
use vision_service::server::{
    build_router, build_router_from_config, build_router_with_region_recognition,
    build_router_with_region_recognition_and_readiness, ReadinessState, READYZ_PATH,
    RECOGNIZE_ANSWER_SHEET_REGIONS_PATH,
};

#[tokio::test]
async fn recognize_regions_route_returns_batch_response_from_injected_service() {
    let store =
        FakeRegionStore::with_image("sheets/sheet-001.png", gray_png(3, 2, &[1, 2, 3, 4, 5, 6]));
    let service = RegionRecognitionService::new(
        store.clone(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" },
        "choice_a": {
            "method": "omr",
            "layout": {
                "bubbleDimensions": { "width": 1.0, "height": 1.0 },
                "fieldBlocks": [{
                    "fieldType": "single_choice",
                    "fieldLabels": ["q1"],
                    "bubbleValues": ["A", "B", "C", "D"],
                    "origin": { "x": 0.0, "y": 0.0 },
                    "bubblesGap": { "x": 1.0, "y": 0.0 },
                    "labelsGap": { "x": 0.0, "y": 0.0 },
                    "direction": "horizontal"
                }],
                "outputColumns": ["q1"]
            }
        }
    }));
    request["sheets"][0]["regions"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "region_id": "choice-a",
            "region_type": "choice_a",
            "method": "omr",
            "region": { "x": 2.0, "y": 0.0, "width": 1.0, "height": 1.0 }
        }));

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["request_id"], "req-http-001");
    assert_eq!(json["template_id"], "template-http-v1");
    assert_eq!(json["status"], "succeeded");
    assert_eq!(json["sheets"][0]["sheet_id"], "sheet-001");
    assert_eq!(json["sheets"][0]["business_id"], "biz-001");
    assert_eq!(json["sheets"][0]["regions"][0]["region_id"], "answer-1");
    assert_eq!(json["sheets"][0]["regions"][0]["rule_source"], "request");
    assert_eq!(
        json["sheets"][0]["regions"][0]["ocr"]["text"],
        "ocr:answer-1:2x1"
    );
    assert_eq!(
        json["sheets"][0]["regions"][0]["archive"]["oss_key"],
        "archive/req-http-001/template-http-v1/sheet-001/answer-1.png"
    );
    assert_eq!(json["sheets"][0]["regions"][1]["omr"]["fields"]["q1"], "A");
    assert_eq!(
        json["sheets"][0]["regions"][1]["omr"]["answers"],
        serde_json::json!(["A"])
    );
    assert_eq!(
        store.put_keys(),
        vec![
            "archive/req-http-001/template-http-v1/sheet-001/answer-1.png",
            "archive/req-http-001/template-http-v1/sheet-001/choice-a.png"
        ]
    );
}

#[tokio::test]
async fn recognize_regions_route_accepts_template_spec_request() {
    let store = FakeRegionStore::with_image(
        "sheets/sheet-template.png",
        gray_png(4, 2, &[1, 2, 3, 4, 5, 6, 7, 8]),
    );
    let service = RegionRecognitionService::new(
        store,
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let request = serde_json::json!({
        "request_id": "req-template-http-001",
        "template_id": "template-http-v1",
        "template_spec": {
            "template": { "templateId": "template-http-v1" },
            "document": {
                "pageSize": { "width": 595.0, "height": 842.0, "unit": "pt" }
            },
            "calibration": {
                "transform": { "offset": true, "scale": true, "rotation": false }
            },
            "regions": [{
                "regionId": "answer_text",
                "type": "NAME",
                "page": 1,
                "geometry": { "coordinate": "PAGE", "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 },
                "recognition": { "engine": "OCR", "profile": "HANDWRITING" },
                "field": null
            }]
        },
        "sheets": [{
            "sheet_id": "sheet-001",
            "business_id": "biz-001",
            "oss_key": "sheets/sheet-template.png"
        }]
    });

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["request_id"], "req-template-http-001");
    assert_eq!(json["template_id"], "template-http-v1");
    assert_eq!(json["sheets"][0]["regions"][0]["region_id"], "answer_text");
    assert_eq!(json["sheets"][0]["regions"][0]["rule_source"], "request");
    assert_eq!(
        json["sheets"][0]["regions"][0]["ocr"]["text"],
        "ocr:answer_text:2x1"
    );
}

#[tokio::test]
async fn recognize_regions_route_converts_pt_region_to_pixels_using_pdf_dpi() {
    let store = FakeRegionStore::with_image(
        "sheets/sheet-pt.png",
        gray_png(4, 2, &[1, 2, 3, 4, 5, 6, 7, 8]),
    );
    let service = RegionRecognitionService::new(
        store,
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 300,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let request = serde_json::json!({
        "request_id": "req-pt-001",
        "template_id": "template-pt-v1",
        "recognition_rules": {
            "answer_text": { "method": "ocr", "ocr_profile": "default" }
        },
        "sheets": [{
            "sheet_id": "sheet-001",
            "oss_key": "sheets/sheet-pt.png",
            "regions": [{
                "region_id": "answer-1",
                "region_type": "answer_text",
                "method": "ocr",
                "region": { "x": 0.0, "y": 0.0, "width": 0.48, "height": 0.24 }
            }]
        }]
    });

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(
        json["sheets"][0]["regions"][0]["ocr"]["text"],
        "ocr:answer-1:2x1"
    );
}

#[tokio::test]
async fn region_recognition_archives_crop_at_page_pt_region_position() {
    let mut pixels = Vec::new();
    for y in 0..6u8 {
        for x in 0..6u8 {
            pixels.push(y * 10 + x);
        }
    }
    let store = FakeRegionStore::with_image("sheets/sheet-page.png", gray_png(6, 6, &pixels));
    let service = RegionRecognitionService::new(
        store.clone(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let request = serde_json::json!({
        "request_id": "req-page-crop-001",
        "template_id": "template-page-crop-v1",
        "recognition_rules": {
            "answer_text": { "method": "ocr", "ocr_profile": "default" }
        },
        "sheets": [{
            "sheet_id": "sheet-001",
            "oss_key": "sheets/sheet-page.png",
            "regions": [{
                "region_id": "answer-1",
                "region_type": "answer_text",
                "method": "ocr",
                "region": { "x": 2.0, "y": 3.0, "width": 2.0, "height": 2.0 }
            }]
        }]
    });

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let archive = store
        .object("archive/req-page-crop-001/template-page-crop-v1/sheet-001/answer-1.png")
        .unwrap();
    let image = image::load_from_memory(&archive).unwrap().to_luma8();
    assert_eq!(image.dimensions(), (2, 2));
    assert_eq!(image.as_raw(), &[32, 33, 42, 43]);
}

#[tokio::test]
async fn readyz_returns_ready_for_ready_router() {
    let response = build_router()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(READYZ_PATH)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["status"], "ready");
    assert_eq!(json["service"], "vision-service");
    assert_eq!(json["ocr"]["enabled"], false);
    assert_eq!(json["ocr"]["backend"], "none");
    assert_eq!(json["ocr"]["warmup"], "not_applicable");
    assert_eq!(json["ocr"]["model_loaded"], false);
}

#[tokio::test]
async fn readyz_reports_franken_ocr_loaded_when_readiness_state_says_warmup_succeeded() {
    let service = RegionRecognitionService::new(
        FakeRegionStore::default(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions::default(),
    );

    let response = build_router_with_region_recognition_and_readiness(
        service,
        ReadinessState::ready()
            .with_ocr(vision_service::server::OcrReadinessStatus::franken_ready()),
    )
    .oneshot(
        Request::builder()
            .method("GET")
            .uri(READYZ_PATH)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["ocr"]["enabled"], true);
    assert_eq!(json["ocr"]["backend"], "franken");
    assert_eq!(json["ocr"]["warmup"], "succeeded");
    assert_eq!(json["ocr"]["model_loaded"], true);
}

#[tokio::test]
async fn readyz_returns_service_unavailable_while_warming() {
    let service = RegionRecognitionService::new(
        FakeRegionStore::default(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions::default(),
    );

    let response = build_router_with_region_recognition_and_readiness(
        service,
        ReadinessState::warming("ocr warmup pending"),
    )
    .oneshot(
        Request::builder()
            .method("GET")
            .uri(READYZ_PATH)
            .body(Body::empty())
            .unwrap(),
    )
    .await
    .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let json = response_json(response).await;
    assert_eq!(json["status"], "warming");
    assert_eq!(json["service"], "vision-service");
    assert!(json["message"]
        .as_str()
        .unwrap()
        .contains("ocr warmup pending"));
    assert_eq!(json["ocr"]["enabled"], true);
    assert_eq!(json["ocr"]["backend"], "franken");
    assert_eq!(json["ocr"]["warmup"], "warming");
    assert_eq!(json["ocr"]["model_loaded"], false);
}

#[tokio::test]
async fn recognize_regions_route_rejects_malformed_json_as_transport_error() {
    let service = RegionRecognitionService::new(
        FakeRegionStore::default(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );

    let response = build_router_with_region_recognition(service)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{"))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let json = response_json(response).await;
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"]
        .as_str()
        .unwrap()
        .contains("invalid JSON"));
}

#[tokio::test]
async fn recognize_regions_route_rejects_unknown_fields_as_transport_error() {
    let service = RegionRecognitionService::new(
        FakeRegionStore::default(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    request["api_version"] = serde_json::json!("v1");

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let json = response_json(response).await;
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown field `api_version`"));
}

#[tokio::test]
async fn recognize_regions_route_maps_validation_failure_to_bad_request() {
    let service = RegionRecognitionService::new(
        FakeRegionStore::default(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    request["request_id"] = serde_json::json!("");

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let json = response_json(response).await;
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"]
        .as_str()
        .unwrap()
        .contains("invalid region batch request"));
}

#[tokio::test]
async fn default_router_returns_structured_sheet_error_when_cos_is_not_configured() {
    let request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));

    let response = build_router()
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["request_id"], "req-http-001");
    assert_eq!(json["status"], "failed");
    assert_eq!(json["sheets"][0]["status"], "failed");
    assert_eq!(json["sheets"][0]["error"]["code"], "image_read_failed");
}

#[tokio::test]
async fn production_router_uses_region_recognition_limits_from_service_config() {
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = false;
    config.region_recognition.max_sheets_per_request = 1;
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    let duplicate = request["sheets"][0].clone();
    request["sheets"].as_array_mut().unwrap().push(duplicate);

    let response = build_router_from_config(config)
        .unwrap()
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let json = response_json(response).await;
    assert!(json["error"]["message"]
        .as_str()
        .unwrap()
        .contains("too_many_sheets"));
}

#[test]
fn production_router_rejects_enabled_region_recognition_without_cos() {
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = true;
    config.cos.enabled = false;

    let error = match build_router_from_config(config) {
        Ok(_) => panic!("expected region recognition without COS to be rejected"),
        Err(error) => error,
    };

    assert!(error.contains("cos.enabled must be true"));
}

#[test]
#[cfg(not(feature = "franken-ocr"))]
fn production_router_allows_enabled_region_recognition_without_franken_ocr_feature() {
    let _secret_id = EnvVarGuard::set("EDUFUSION_COS_SECRET_ID", "test-secret-id");
    let _secret_key = EnvVarGuard::set("EDUFUSION_COS_SECRET_KEY", "test-secret-key");
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = true;
    config.cos.enabled = true;
    config.cos.region = Some("ap-guangzhou".to_string());
    config.cos.bucket = Some("test-bucket".to_string());

    build_router_from_config(config)
        .expect("region recognition should start with OCR unavailable in no-franken builds");
}

#[tokio::test]
#[cfg(not(feature = "franken-ocr"))]
async fn no_franken_ocr_recognizer_returns_explicit_unavailable_error() {
    let mut crop = GrayImageBuffer::filled(3, 2, 255).unwrap();
    crop.set(1, 0, 0).unwrap();

    let error = RuntimeOcrRecognizer::default()
        .recognize_ocr("answer-1", Some("default"), &crop)
        .await
        .expect_err("OCR should fail explicitly when no OCR backend is compiled in");

    assert_eq!(
        error,
        "OCR backend is unavailable because vision-service was built without franken-ocr"
    );
}

#[tokio::test]
#[cfg(feature = "franken-ocr")]
async fn production_router_starts_warming_with_missing_local_ocr_model() {
    let _secret_id = EnvVarGuard::set("EDUFUSION_COS_SECRET_ID", "test-secret-id");
    let _secret_key = EnvVarGuard::set("EDUFUSION_COS_SECRET_KEY", "test-secret-key");
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = true;
    config.cos.enabled = true;
    config.cos.region = Some("ap-guangzhou".to_string());
    config.cos.bucket = Some("test-bucket".to_string());
    config.models.ocr.dirs = vec![std::env::temp_dir().join("edufusion-missing-ocr-model-dir")];
    config.models.ocr.use_platform_defaults = false;
    config.models.ocr.use_upstream_cache_fallback = false;

    let router = build_router_from_config(config)
        .expect("missing local OCR model should not prevent admin download startup");
    let response = router
        .oneshot(
            Request::builder()
                .method("GET")
                .uri(READYZ_PATH)
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let json = response_json(response).await;
    assert_eq!(json["status"], "warming");
    assert_eq!(json["ocr"]["enabled"], true);
    assert_eq!(json["ocr"]["backend"], "franken");
    assert_eq!(json["ocr"]["warmup"], "warming");
    assert_eq!(json["ocr"]["model_loaded"], false);
    let message = json["message"].as_str().unwrap();
    assert!(message.contains("OCR model"), "{message}");
    assert!(message.contains("missing"), "{message}");
}

#[tokio::test]
async fn recognize_regions_route_returns_partial_response_for_missing_region_rule() {
    let store =
        FakeRegionStore::with_image("sheets/sheet-001.png", gray_png(3, 2, &[1, 2, 3, 4, 5, 6]));
    let service = RegionRecognitionService::new(
        store,
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    request["sheets"][0]["regions"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "region_id": "missing-1",
            "region_type": "missing_text",
            "method": "ocr",
            "region": { "x": 0.0, "y": 1.0, "width": 2.0, "height": 1.0 }
        }));

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["status"], "partial_succeeded");
    assert_eq!(json["sheets"][0]["status"], "partial_succeeded");
    assert_eq!(json["sheets"][0]["regions"][1]["status"], "failed");
    assert_eq!(
        json["sheets"][0]["regions"][1]["error"]["code"],
        "missing_rule"
    );
}

#[tokio::test]
async fn recognize_regions_route_reports_pdf_decode_error_at_sheet_level() {
    let store =
        FakeRegionStore::with_image("sheets/sheet-001.png", gray_png(3, 2, &[1, 2, 3, 4, 5, 6]));
    store.insert(
        "sheets/bad-sheet.pdf",
        b"%PDF-1.7\nnot a valid pdf".to_vec(),
    );
    let service = RegionRecognitionService::new(
        store.clone(),
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    request["sheets"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "sheet_id": "sheet-pdf",
            "business_id": "biz-pdf",
            "oss_key": "sheets/bad-sheet.pdf",
            "regions": [{
                "region_id": "answer-pdf",
                "region_type": "answer_text",
                "method": "ocr",
                "region": { "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 }
            }]
        }));

    let response = build_router_with_region_recognition(service)
        .oneshot(json_post(RECOGNIZE_ANSWER_SHEET_REGIONS_PATH, request))
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let json = response_json(response).await;
    assert_eq!(json["status"], "partial_succeeded");
    assert_eq!(json["sheets"][0]["status"], "succeeded");
    assert_eq!(json["sheets"][0]["regions"][0]["status"], "succeeded");
    assert_eq!(json["sheets"][1]["status"], "failed");
    assert_eq!(json["sheets"][1]["error"]["code"], "image_decode_failed");
    assert!(json["sheets"][1]["error"]["message"]
        .as_str()
        .unwrap()
        .contains("PDF"));
    assert_eq!(json["sheets"][1]["regions"].as_array().unwrap().len(), 0);
    assert_eq!(
        store.put_keys(),
        vec!["archive/req-http-001/template-http-v1/sheet-001/answer-1.png"]
    );
}

#[tokio::test]
async fn region_recognition_processes_sheets_concurrently_up_to_configured_limit() {
    let store = BarrierGetStore {
        image: gray_png(3, 2, &[1, 2, 3, 4, 5, 6]),
        barrier: Arc::new(Barrier::new(2)),
    };
    let service = RegionRecognitionService::new(
        store,
        RegionRuleRegistry::empty(),
        FakeOcr,
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            max_concurrent_sheets: 2,
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    request["sheets"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "sheet_id": "sheet-002",
            "business_id": "biz-002",
            "oss_key": "sheets/sheet-002.png",
            "regions": [{
                "region_id": "answer-2",
                "region_type": "answer_text",
                "method": "ocr",
                "region": { "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 }
            }]
        }));
    let request: RegionBatchRequest = serde_json::from_value(request).unwrap();

    let response = tokio::time::timeout(Duration::from_millis(200), service.recognize(request))
        .await
        .expect("sheet processing should not stall on a per-sheet barrier")
        .unwrap();

    assert_eq!(response.sheets.len(), 2);
    assert!(response
        .sheets
        .iter()
        .all(|sheet| sheet.status.as_str() == "succeeded"));
}

#[tokio::test]
async fn region_recognition_processes_regions_within_a_sheet_concurrently() {
    let store =
        FakeRegionStore::with_image("sheets/sheet-001.png", gray_png(3, 2, &[1, 2, 3, 4, 5, 6]));
    let service = RegionRecognitionService::new(
        store.clone(),
        RegionRuleRegistry::empty(),
        BarrierOcr {
            barrier: Arc::new(Barrier::new(2)),
        },
        FakeOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            limits: RegionBatchLimits::default(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let mut request = region_request(serde_json::json!({
        "answer_text": { "method": "ocr", "ocr_profile": "default" }
    }));
    request["sheets"][0]["regions"]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({
            "region_id": "answer-2",
            "region_type": "answer_text",
            "method": "ocr",
            "region": { "x": 0.0, "y": 1.0, "width": 2.0, "height": 1.0 }
        }));
    let request: RegionBatchRequest = serde_json::from_value(request).unwrap();

    let response = tokio::time::timeout(Duration::from_millis(200), service.recognize(request))
        .await
        .expect("region processing should not stall on a per-region OCR barrier")
        .unwrap();

    assert_eq!(response.sheets[0].regions.len(), 2);
    assert_eq!(
        store.put_keys().len(),
        2,
        "crop archives must still be uploaded"
    );
}

#[tokio::test]
async fn region_recognition_marks_empty_omr_result_as_needs_review() {
    let store = FakeRegionStore::with_image("sheets/sheet-001.png", gray_png(2, 1, &[240, 240]));
    let service = RegionRecognitionService::new(
        store,
        RegionRuleRegistry::empty(),
        FakeOcr,
        EmptyOmr,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let request = region_request(serde_json::json!({
        "answer_text": {
            "method": "omr",
            "layout": {
                "bubbleDimensions": { "width": 1.0, "height": 1.0 },
                "fieldBlocks": [{
                    "fieldType": "single_choice",
                    "fieldLabels": ["q1"],
                    "bubbleValues": ["A"],
                    "origin": { "x": 0.0, "y": 0.0 },
                    "bubblesGap": { "x": 1.0, "y": 0.0 },
                    "labelsGap": { "x": 0.0, "y": 1.0 },
                    "direction": "horizontal"
                }]
            }
        }
    }));
    let mut request: RegionBatchRequest = serde_json::from_value(request).unwrap();
    request.sheets[0].regions[0].method = RegionMethod::Omr;

    let response = service.recognize(request).await.unwrap();

    assert_eq!(
        response.sheets[0].regions[0].status.as_str(),
        "needs_review"
    );
    assert_eq!(response.sheets[0].status.as_str(), "partial_succeeded");
}

#[tokio::test]
async fn region_recognition_converts_page_pt_omr_layout_to_crop_local_pixels() {
    let mut pixels = vec![240; 40 * 30];
    for y in 15..19 {
        for x in 15..19 {
            pixels[y * 40 + x] = 20;
        }
    }
    let store = FakeRegionStore::with_image("sheets/sheet-001.png", gray_png(40, 30, &pixels));
    let service = RegionRecognitionService::new(
        store,
        RegionRuleRegistry::empty(),
        FakeOcr,
        vision_service::recognizers::PixelOmrRecognizer,
        RegionRecognitionOptions {
            archive_prefix: "archive".to_string(),
            allow_request_rules: true,
            prefer_request_rules: true,
            pdf_render: PdfRenderOptions {
                page_number: 1,
                dpi: 72,
            },
            ..RegionRecognitionOptions::default()
        },
    );
    let request = region_request(serde_json::json!({
        "answer_text": {
            "method": "omr",
            "layout": {
                "bubbleDimensions": { "width": 4.0, "height": 4.0 },
                "fieldBlocks": [{
                    "fieldType": "single_choice",
                    "fieldLabels": ["q1"],
                    "bubbleValues": ["A", "B"],
                    "origin": { "coordinate": "page", "x": 15.0, "y": 15.0 },
                    "bubblesGap": { "x": 5.0, "y": 0.0 },
                    "labelsGap": { "x": 0.0, "y": 1.0 },
                    "direction": "horizontal"
                }],
                "outputColumns": ["q1"]
            }
        }
    }));
    let mut request: RegionBatchRequest = serde_json::from_value(request).unwrap();
    request.sheets[0].regions[0].method = RegionMethod::Omr;
    request.sheets[0].regions[0].region = RegionRect {
        x: 10.0,
        y: 10.0,
        width: 20.0,
        height: 10.0,
    };

    let response = service.recognize(request).await.unwrap();

    assert_eq!(response.sheets[0].regions[0].status.as_str(), "succeeded");
    assert_eq!(
        response.sheets[0].regions[0].omr.as_ref().unwrap().answers,
        vec!["A".to_string()]
    );
}

fn region_request(recognition_rules: Value) -> Value {
    serde_json::json!({
        "request_id": "req-http-001",
        "template_id": "template-http-v1",
        "recognition_rules": recognition_rules,
        "sheets": [{
            "sheet_id": "sheet-001",
            "business_id": "biz-001",
            "oss_key": "sheets/sheet-001.png",
            "regions": [{
                "region_id": "answer-1",
                "region_type": "answer_text",
                "method": "ocr",
                "region": { "x": 0.0, "y": 0.0, "width": 2.0, "height": 1.0 }
            }]
        }]
    })
}

fn json_post(uri: &str, body: Value) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri(uri)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_string()))
        .unwrap()
}

async fn response_json(response: axum::response::Response) -> Value {
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    serde_json::from_slice(&body).unwrap()
}

fn gray_png(width: u32, height: u32, pixels: &[u8]) -> Vec<u8> {
    let image = ImageBuffer::<Luma<u8>, Vec<u8>>::from_raw(width, height, pixels.to_vec()).unwrap();
    let mut cursor = std::io::Cursor::new(Vec::new());
    image
        .write_to(&mut cursor, image::ImageFormat::Png)
        .unwrap();
    cursor.into_inner()
}

#[derive(Clone, Default)]
struct FakeRegionStore {
    objects: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    puts: Arc<Mutex<Vec<String>>>,
}

impl FakeRegionStore {
    fn with_image(key: &str, bytes: Vec<u8>) -> Self {
        let store = Self::default();
        store.insert(key, bytes);
        store
    }

    fn insert(&self, key: &str, bytes: Vec<u8>) {
        self.objects.lock().unwrap().insert(key.to_string(), bytes);
    }

    fn put_keys(&self) -> Vec<String> {
        self.puts.lock().unwrap().clone()
    }

    fn object(&self, key: &str) -> Option<Vec<u8>> {
        self.objects.lock().unwrap().get(key).cloned()
    }
}

#[async_trait]
impl RegionObjectStore for FakeRegionStore {
    async fn get_object_bytes(&self, key: &str) -> Result<Vec<u8>, String> {
        self.objects
            .lock()
            .unwrap()
            .get(key)
            .cloned()
            .ok_or_else(|| format!("missing object {key}"))
    }

    async fn put_object(&self, key: &str, bytes: &[u8]) -> Result<(), String> {
        self.objects
            .lock()
            .unwrap()
            .insert(key.to_string(), bytes.to_vec());
        self.puts.lock().unwrap().push(key.to_string());
        Ok(())
    }
}

#[derive(Clone)]
struct BarrierGetStore {
    image: Vec<u8>,
    barrier: Arc<Barrier>,
}

#[async_trait]
impl RegionObjectStore for BarrierGetStore {
    async fn get_object_bytes(&self, _key: &str) -> Result<Vec<u8>, String> {
        self.barrier.wait().await;
        Ok(self.image.clone())
    }

    async fn put_object(&self, _key: &str, _bytes: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Clone)]
struct FakeOcr;

#[async_trait]
impl RegionOcrRecognizer for FakeOcr {
    async fn recognize_ocr(
        &self,
        region_id: &str,
        _profile: Option<&str>,
        crop: &omr_engine::GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String> {
        Ok(OcrRecognitionOutput {
            text: format!(
                "ocr:{region_id}:{}x{}",
                crop.size().width,
                crop.size().height
            ),
            confidence: 0.9,
        })
    }
}

#[derive(Clone)]
struct BarrierOcr {
    barrier: Arc<Barrier>,
}

#[async_trait]
impl RegionOcrRecognizer for BarrierOcr {
    async fn recognize_ocr(
        &self,
        region_id: &str,
        _profile: Option<&str>,
        crop: &omr_engine::GrayImageBuffer,
    ) -> Result<OcrRecognitionOutput, String> {
        self.barrier.wait().await;
        Ok(OcrRecognitionOutput {
            text: format!(
                "ocr:{region_id}:{}x{}",
                crop.size().width,
                crop.size().height
            ),
            confidence: 0.9,
        })
    }
}

#[derive(Clone)]
struct FakeOmr;

#[async_trait]
impl RegionOmrRecognizer for FakeOmr {
    async fn recognize_omr(
        &self,
        _region_id: &str,
        _layout: &vision_service::region_api::OmrLayoutRule,
        _crop: &omr_engine::GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String> {
        Ok(OmrRecognitionOutput {
            answers: vec!["A".to_string()],
            fields: BTreeMap::from([("q1".to_string(), "A".to_string())]),
            confidence: 1.0,
        })
    }
}

#[derive(Clone)]
struct EmptyOmr;

#[async_trait]
impl RegionOmrRecognizer for EmptyOmr {
    async fn recognize_omr(
        &self,
        _region_id: &str,
        _layout: &vision_service::region_api::OmrLayoutRule,
        _crop: &omr_engine::GrayImageBuffer,
    ) -> Result<OmrRecognitionOutput, String> {
        Ok(OmrRecognitionOutput {
            answers: vec![String::new()],
            fields: BTreeMap::from([("q1".to_string(), String::new())]),
            confidence: 0.0,
        })
    }
}

#[allow(dead_code)]
fn compile_time_request_shape(
    _request: RegionBatchRequest,
    _sheet: RegionBatchSheet,
    _rule: RegionRule,
    _rect: RegionRect,
    _method: RegionMethod,
) {
}

struct EnvVarGuard {
    name: &'static str,
    previous: Option<OsString>,
}

impl EnvVarGuard {
    fn set(name: &'static str, value: &str) -> Self {
        let previous = std::env::var_os(name);
        std::env::set_var(name, value);
        Self { name, previous }
    }
}

impl Drop for EnvVarGuard {
    fn drop(&mut self) {
        if let Some(value) = &self.previous {
            std::env::set_var(self.name, value);
        } else {
            std::env::remove_var(self.name);
        }
    }
}
