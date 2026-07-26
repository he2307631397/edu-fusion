use std::path::Path;

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;
use serde_json::Value;
use tower::ServiceExt;
use vision_service::server::build_router;

#[tokio::test]
async fn healthz_returns_ok_json() {
    let response = build_router()
        .oneshot(
            Request::builder()
                .method("GET")
                .uri("/healthz")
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
    assert_eq!(json["status"], "ok");
    assert_eq!(json["service"], "vision-service");
}

#[tokio::test]
async fn recognize_answer_sheet_returns_api_envelope_for_missing_local_files() {
    let request_json = serde_json::json!({
        "request_id": "req-missing-files",
        "template_ref": "fixtures/does-not-exist/template.json",
        "image_ref": "fixtures/does-not-exist/sheet.png",
        "options": {
            "save_marked_image": true,
            "save_normalized_image": true,
            "include_debug": false,
            "review_confidence_threshold": 0.85,
            "ocr": {
                "mode": "disabled",
                "required": false,
                "regions": []
            }
        }
    });

    let response = build_router()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RECOGNIZE_ANSWER_SHEET_PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(request_json.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["request_id"], "req-missing-files");
    assert_eq!(json["status"], "failed");
    assert_eq!(json["result"], Value::Null);
    assert_eq!(json["error"]["code"], "template_not_found");
}

#[tokio::test]
async fn recognize_answer_sheet_rejects_malformed_json_as_transport_error() {
    let response = build_router()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RECOGNIZE_ANSWER_SHEET_PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from("{"))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"]
        .as_str()
        .unwrap()
        .contains("invalid JSON"));
}

#[tokio::test]
async fn recognize_answer_sheet_rejects_api_version_field_as_transport_error() {
    let request_json = serde_json::json!({
        "api_version": "v1",
        "request_id": "req-with-api-version",
        "template_ref": "fixtures/does-not-exist/template.json",
        "image_ref": "fixtures/does-not-exist/sheet.png",
        "options": {
            "save_marked_image": false,
            "save_normalized_image": false,
            "include_debug": false,
            "review_confidence_threshold": 0.85,
            "ocr": {
                "mode": "disabled",
                "required": false,
                "regions": []
            }
        }
    });

    let response = build_router()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RECOGNIZE_ANSWER_SHEET_PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(request_json.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"]
        .as_str()
        .unwrap()
        .contains("unknown field `api_version`"));
}

#[tokio::test]
async fn recognize_answer_sheet_returns_runtime_envelope_for_real_local_files() {
    let fixture_root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/answer-sheets/real-samples");
    let template_ref = fixture_root
        .join("templates/real-answer-sheet-template.json")
        .to_string_lossy()
        .into_owned();
    let image_ref = fixture_root
        .join("rendered/answer-sheet-filled-1-page1-200dpi.png")
        .to_string_lossy()
        .into_owned();
    let request_json = serde_json::json!({
        "request_id": "req-real-files",
        "template_ref": template_ref,
        "image_ref": image_ref,
        "options": {
            "save_marked_image": false,
            "save_normalized_image": false,
            "include_debug": false,
            "review_confidence_threshold": 0.85,
            "ocr": {
                "mode": "disabled",
                "required": false,
                "regions": []
            }
        }
    });

    let response = build_router()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RECOGNIZE_ANSWER_SHEET_PATH)
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(request_json.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["request_id"], "req-real-files");
    assert_eq!(json["status"], "needs_review");
    assert!(json["result"].is_object());
    assert_eq!(json["result"]["recognition_status"], "needs_review");
    assert!(json["result"]["answers"].as_array().unwrap().len() > 10);
    assert_eq!(json["error"], Value::Null);
}
