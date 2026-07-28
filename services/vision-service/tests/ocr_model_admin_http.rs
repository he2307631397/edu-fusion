use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::Value;
use tower::ServiceExt;
use vision_service::config::ServiceConfig;
use vision_service::server::build_router_from_config;

fn admin_test_config() -> ServiceConfig {
    let mut config = ServiceConfig::default();
    config.region_recognition.enabled = false;
    config
}

#[tokio::test]
async fn admin_model_status_reports_disabled_by_default() {
    let response = build_router_from_config(admin_test_config())
        .expect("router")
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/admin/ocr-model")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["enabled"], false);
    assert_eq!(json["active_job"], Value::Null);
    assert_eq!(json["restart_required"], false);
}

#[tokio::test]
async fn admin_model_download_is_service_unavailable_when_disabled() {
    let response = build_router_from_config(admin_test_config())
        .expect("router")
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/ocr-model:download")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"model":"unlimited-ocr","quant":"int8"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::SERVICE_UNAVAILABLE);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["code"], "service_unavailable");
}

#[tokio::test]
async fn admin_model_download_tracks_failed_job_by_id() {
    let root = tempfile::tempdir().expect("model store");
    let mut config = admin_test_config();
    config.models.ocr.download_enabled = true;
    config.models.ocr.dirs = vec![root.path().to_path_buf()];
    let router = build_router_from_config(config).expect("router");

    let response = router
        .clone()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/admin/ocr-model:download")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"model":"unknown-model","quant":"int8"}"#))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::ACCEPTED);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "running");
    let job_id = json["job_id"].as_str().unwrap();

    let mut last = Value::Null;
    for _ in 0..25 {
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method("GET")
                    .uri(format!("/admin/ocr-model/jobs/{job_id}"))
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        last = serde_json::from_slice(&body).unwrap();
        if last["status"] == "failed" {
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(20)).await;
    }

    assert_eq!(last["status"], "failed");
    let error = last["error"].as_str().unwrap();
    #[cfg(feature = "franken-ocr")]
    assert!(error.contains("manifest has no model"), "{error}");
    #[cfg(not(feature = "franken-ocr"))]
    assert!(error.contains("franken-ocr feature is disabled"), "{error}");
    assert_eq!(last["restart_required"], false);
}
