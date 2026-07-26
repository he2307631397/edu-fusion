use fusion_core::{Confidence, ImageSize, Region};
use ocr_runtime::{
    NoopOcrBackend, OcrBackend, OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest,
    OcrRuntime, OcrTextStatus, OcrWarning, StaticFixtureOcrBackend, StaticFixtureText,
};
use std::collections::BTreeMap;

fn request() -> OcrRequest {
    OcrRequest {
        image: OcrImage {
            image_id: "normalized-page-1".to_string(),
            size: ImageSize::new(100, 80).expect("size"),
            pixels: vec![240; 100 * 80],
        },
        regions: vec![
            OcrRegion {
                region_id: "student_name".to_string(),
                label: "Student name".to_string(),
                kind: OcrRegionKind::StudentName,
                rect: Region::new(10.0, 10.0, 30.0, 12.0).expect("region"),
                expected_language: Some("zh-Hans".to_string()),
                metadata: BTreeMap::new(),
            },
            OcrRegion {
                region_id: "class_name".to_string(),
                label: "Class".to_string(),
                kind: OcrRegionKind::ClassName,
                rect: Region::new(10.0, 30.0, 30.0, 12.0).expect("region"),
                expected_language: Some("zh-Hans".to_string()),
                metadata: BTreeMap::new(),
            },
        ],
        options: OcrOptions {
            low_confidence_threshold: 0.85,
            expected_language: Some("zh-Hans".to_string()),
        },
        source_image: None,
    }
}

#[test]
fn noop_backend_returns_blank_results_with_clear_warnings() {
    let results = OcrRuntime::new()
        .recognize(&NoopOcrBackend, request())
        .expect("noop recognition");

    assert_eq!(results.len(), 2);
    assert_eq!(results[0].region_id, "student_name");
    assert_eq!(results[0].text, "");
    assert_eq!(results[0].confidence.value(), 0.0);
    assert_eq!(results[0].backend, "noop");
    assert_eq!(results[0].status, OcrTextStatus::BackendUnavailable);
    assert_eq!(results[0].evidence.region, request().regions[0].rect);
    assert_eq!(
        results[0].warnings,
        vec![OcrWarning::NoBackendConfigured {
            region_id: "student_name".to_string()
        }]
    );
    assert_eq!(results[1].region_id, "class_name");
}

#[test]
fn static_fixture_backend_returns_configured_text() {
    let backend = StaticFixtureOcrBackend::new(vec![
        StaticFixtureText {
            region_id: "student_name".to_string(),
            text: "张三".to_string(),
            confidence: Confidence::new(0.96).expect("confidence"),
        },
        StaticFixtureText {
            region_id: "class_name".to_string(),
            text: "三年二班".to_string(),
            confidence: Confidence::new(0.91).expect("confidence"),
        },
    ])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(backend.backend_id(), "static-fixture");
    assert_eq!(results.len(), 2);
    assert_eq!(results[0].region_id, "student_name");
    assert_eq!(results[0].text, "张三");
    assert_eq!(results[0].confidence.value(), 0.96);
    assert_eq!(results[0].backend, "static-fixture");
    assert_eq!(results[0].status, OcrTextStatus::Recognized);
    assert!(results[0].warnings.is_empty());
    assert_eq!(results[0].evidence.region, request().regions[0].rect);
    assert_eq!(results[1].text, "三年二班");
}

#[test]
fn static_fixture_backend_reports_missing_fixture_text_per_region() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.96).expect("confidence"),
    }])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(results.len(), 2);
    assert_eq!(results[1].region_id, "class_name");
    assert_eq!(results[1].text, "");
    assert_eq!(results[1].confidence.value(), 0.0);
    assert_eq!(results[1].status, OcrTextStatus::Blank);
    assert_eq!(
        results[1].warnings,
        vec![OcrWarning::NoFixtureText {
            region_id: "class_name".to_string()
        }]
    );
}

#[test]
fn static_fixture_backend_marks_low_confidence_results() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: "张三".to_string(),
        confidence: Confidence::new(0.5).expect("confidence"),
    }])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(results[0].status, OcrTextStatus::LowConfidence);
    assert_eq!(
        results[0].warnings,
        vec![OcrWarning::LowConfidence {
            region_id: "student_name".to_string(),
            confidence: Confidence::new(0.5).expect("confidence"),
            threshold: 0.85,
        }]
    );
}

#[test]
fn static_fixture_backend_treats_configured_empty_text_as_blank_before_confidence_review() {
    let backend = StaticFixtureOcrBackend::new(vec![StaticFixtureText {
        region_id: "student_name".to_string(),
        text: String::new(),
        confidence: Confidence::new(0.5).expect("confidence"),
    }])
    .expect("backend");

    let results = OcrRuntime::new()
        .recognize(&backend, request())
        .expect("fixture recognition");

    assert_eq!(results[0].text, "");
    assert_eq!(results[0].confidence.value(), 0.5);
    assert_eq!(results[0].status, OcrTextStatus::Blank);
    assert!(results[0].warnings.is_empty());
}

#[test]
fn static_fixture_backend_rejects_duplicate_fixture_region_ids() {
    let err = StaticFixtureOcrBackend::new(vec![
        StaticFixtureText {
            region_id: "student_name".to_string(),
            text: "张三".to_string(),
            confidence: Confidence::new(0.96).expect("confidence"),
        },
        StaticFixtureText {
            region_id: "student_name".to_string(),
            text: "李四".to_string(),
            confidence: Confidence::new(0.93).expect("confidence"),
        },
    ])
    .expect_err("duplicate fixture region id should fail");

    assert!(
        err.to_string()
            .contains("duplicate static OCR fixture region id: student_name"),
        "unexpected error: {err}"
    );
}

#[test]
fn warning_and_source_image_json_shape_is_stable() {
    let mut request = request();
    request.source_image = Some(ocr_runtime::OcrImageArtifact {
        artifact_ref: "source-page-1".to_string(),
        artifact_type: ocr_runtime::OcrImageArtifactType::Source,
    });

    let results = OcrRuntime::new()
        .recognize(&NoopOcrBackend, request)
        .expect("noop recognition");

    let json = serde_json::to_value(&results[0]).expect("json");

    assert_eq!(
        json,
        serde_json::json!({
            "region_id": "student_name",
            "text": "",
            "confidence": 0.0,
            "backend": "noop",
            "evidence": {
                "region": {
                    "x": 10.0,
                    "y": 10.0,
                    "width": 30.0,
                    "height": 12.0
                },
                "source_image": {
                    "artifact_ref": "source-page-1",
                    "artifact_type": "source"
                }
            },
            "warnings": [{
                "no_backend_configured": {
                    "region_id": "student_name"
                }
            }],
            "status": "backend_unavailable"
        })
    );
}
