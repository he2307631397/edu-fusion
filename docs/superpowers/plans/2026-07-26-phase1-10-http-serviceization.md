# Phase 1.10 HTTP Serviceization Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a minimal local-file-only HTTP service package exposing health and answer-sheet recognition over the existing public v1 recognition path.

**Architecture:** Add a new `vision-service` HTTP service package that owns axum routing, route-specific request/response wrappers, and transport errors. Handlers convert HTTP wrappers into stable `fusion-api` DTOs and delegate recognition to `AnswerSheetApiService::local_files()`.

**Tech Stack:** Rust 2021, axum, tokio, tower test utilities, serde, serde_json, fusion-api service feature.

---

## Scope boundaries

Implement only:

- `GET /healthz`
- `POST /v1/answer-sheets:recognize`, using `fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH`
- local template/image file path inputs
- JSON request/response tests
- CLI listen flag: `--listen 127.0.0.1:3000`

Do not implement:

- uploads
- auth
- DB persistence
- async queue
- remote URL ingestion
- Tencent COS/object-storage
- model download
- mutation of `FOCR_*` env vars

## File structure

Create:

- `services/vision-service/Cargo.toml`
  - Owns HTTP service package metadata and dependencies.
- `services/vision-service/src/lib.rs`
  - Exports `config`, `error`, and `server`.
- `services/vision-service/src/main.rs`
  - Thin tokio entry point that parses `--listen` and runs the server.
- `services/vision-service/src/config.rs`
  - Defines `HttpConfig` and CLI parsing helper.
- `services/vision-service/src/error.rs`
  - Defines `HttpError`, JSON error body, and axum response mapping.
- `services/vision-service/src/server/mod.rs`
  - Builds the router and runs the TCP listener.
- `services/vision-service/src/server/handlers.rs`
  - Defines `healthz` and recognition route handlers.
- `services/vision-service/src/server/reqsp.rs`
  - Defines route-specific HTTP request/response wrapper types and conversion into `fusion-api` DTOs.
- `services/vision-service/tests/http_routes.rs`
  - Route-level tests using `tower::ServiceExt`.

Modify:

- `Cargo.toml`
  - Add `services/vision-service` to workspace members.
  - Add workspace dependencies for `axum`, `tokio`, and `tower`.
- `docs/40-services/vision-service/README.md`
  - Documents the service deployment boundary and file layout.
- `docs/README.md`
  - Already linked before this plan. Keep link valid.

## Task 1: Add `vision-service` service scaffold and health route test

**Files:**

- Modify: `Cargo.toml`
- Create: `services/vision-service/Cargo.toml`
- Create: `services/vision-service/src/lib.rs`
- Create: `services/vision-service/src/config.rs`
- Create: `services/vision-service/src/error.rs`
- Create: `services/vision-service/src/server/mod.rs`
- Create: `services/vision-service/src/server/handlers.rs`
- Create: `services/vision-service/src/server/reqsp.rs`
- Create: `services/vision-service/tests/http_routes.rs`

- [ ] **Step 1: Write the failing health route test**

Create `services/vision-service/tests/http_routes.rs` with:

```rust
use axum::body::Body;
use axum::http::{Request, StatusCode};
use vision_service::server::build_router;
use serde_json::Value;
use tower::ServiceExt;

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
```

- [ ] **Step 2: Run test to verify it fails**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes healthz_returns_ok_json --locked
```

Expected: FAIL because package `vision-service` does not exist.

- [ ] **Step 3: Add workspace member and dependencies**

Modify root `Cargo.toml`:

```toml
[workspace]
resolver = "2"
members = [
    "crates/fusion-core",
    "crates/omr-engine",
    "crates/answer-sheet-engine",
    "crates/ocr-runtime",
    "crates/exam-runtime",
    "crates/fusion-api",
    "crates/fusion-sdk",
    "services/vision-service",
    "crates/template-tools",
]

[workspace.dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
image = { version = "0.25", default-features = false, features = ["png", "jpeg"] }
opencv = { version = "0.92", default-features = false, features = ["imgcodecs", "imgproc"] }
thiserror = "1"
pdfium-bundled = { version = "0.1.1+pdfium-7881", default-features = false }
axum = "0.7"
tokio = { version = "1", features = ["macros", "net", "rt-multi-thread", "signal"] }
tower = "0.5"
```

Keep all existing non-shown package metadata and patches unchanged.

- [ ] **Step 4: Create crate manifest**

Create `services/vision-service/Cargo.toml`:

```toml
[package]
name = "vision-service"
version = "0.1.0"
edition.workspace = true
license.workspace = true
repository.workspace = true

[dependencies]
axum = { workspace = true }
fusion-api = { path = "../../crates/fusion-api", default-features = true }
serde = { workspace = true }
serde_json = { workspace = true }
thiserror = { workspace = true }
tokio = { workspace = true }

[dev-dependencies]
tower = { workspace = true, features = ["util"] }

[lints]
workspace = true
```

- [ ] **Step 5: Add minimal library modules**

Create `services/vision-service/src/lib.rs`:

```rust
//! HTTP service deployment shell for EduFusion vision capabilities.

pub mod config;
pub mod error;
pub mod server;
```

Create `services/vision-service/src/config.rs`:

```rust
use std::net::SocketAddr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpConfig {
    pub listen: SocketAddr,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:3000".parse().expect("default listen address"),
        }
    }
}
```

Create `services/vision-service/src/error.rs`:

```rust
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("{message}")]
    BadRequest { message: String },
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HttpErrorResponse {
    pub error: HttpErrorBody,
}

#[derive(Debug, Serialize)]
#[serde(deny_unknown_fields)]
pub struct HttpErrorBody {
    pub code: &'static str,
    pub message: String,
}

impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        match self {
            HttpError::BadRequest { message } => (
                StatusCode::BAD_REQUEST,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "bad_request",
                        message,
                    },
                }),
            )
                .into_response(),
        }
    }
}
```

Create `services/vision-service/src/server/mod.rs`:

```rust
pub mod handlers;
pub mod reqsp;

use axum::routing::get;
use axum::Router;

pub fn build_router() -> Router {
    Router::new().route("/healthz", get(handlers::healthz))
}
```

Create `services/vision-service/src/server/handlers.rs`:

```rust
use axum::Json;

use crate::server::reqsp::HealthResponse;

pub async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service: "vision-service".to_string(),
    })
}
```

Create `services/vision-service/src/server/reqsp.rs`:

```rust
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}
```

- [ ] **Step 6: Run test to verify it passes**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes healthz_returns_ok_json --locked
```

Expected: PASS with `1 passed`.

- [ ] **Step 7: Commit scaffold**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add Cargo.toml Cargo.lock services/vision-service
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: add fusion HTTP service scaffold"
```

Expected: commit succeeds.

## Task 2: Add recognition request wrapper conversion tests

**Files:**

- Modify: `services/vision-service/src/server/reqsp.rs`
- Modify: `services/vision-service/tests/http_routes.rs`

- [ ] **Step 1: Write failing reqsp conversion tests**

Append to `services/vision-service/tests/http_routes.rs`:

```rust
use fusion_api::answer_sheet::{
    RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetOcrApiMode,
};
use fusion_api::version::ApiVersion;
use vision_service::server::reqsp::RecognizeAnswerSheetHttpRequest;

#[test]
fn http_request_wrapper_sets_v1_from_route_path() {
    let wrapper = RecognizeAnswerSheetHttpRequest {
        request_id: "req-http-001".to_string(),
        template_ref: "fixtures/template.json".to_string(),
        image_ref: "fixtures/sheet.png".to_string(),
        options: RecognizeAnswerSheetApiOptions::default(),
    };

    let api_request = wrapper.into_api_request();

    assert_eq!(api_request.api_version, ApiVersion::V1);
    assert_eq!(api_request.request_id, "req-http-001");
    assert_eq!(api_request.template_ref, "fixtures/template.json");
    assert_eq!(api_request.image_ref, "fixtures/sheet.png");
    assert_eq!(api_request.options.ocr.mode, RecognizeAnswerSheetOcrApiMode::Disabled);
}

#[test]
fn http_request_wrapper_rejects_unknown_top_level_fields() {
    let json = r#"{
        "request_id": "req-http-001",
        "template_ref": "fixtures/template.json",
        "image_ref": "fixtures/sheet.png",
        "options": {
            "save_marked_image": true,
            "save_normalized_image": true,
            "include_debug": false,
            "review_confidence_threshold": 0.85,
            "ocr": { "mode": "disabled", "required": false, "regions": [] }
        },
        "api_version": "v1"
    }"#;

    let error = serde_json::from_str::<RecognizeAnswerSheetHttpRequest>(json)
        .expect_err("api_version is carried by the URL path, not the HTTP body");

    assert!(error.to_string().contains("unknown field `api_version`"));
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes http_request_wrapper --locked
```

Expected: FAIL because `RecognizeAnswerSheetHttpRequest` is not defined.

- [ ] **Step 3: Implement the request wrapper conversion**

Replace `services/vision-service/src/server/reqsp.rs` with:

```rust
use fusion_api::answer_sheet::{
    RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest,
};
use fusion_api::version::ApiVersion;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HealthResponse {
    pub status: String,
    pub service: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RecognizeAnswerSheetHttpRequest {
    pub request_id: String,
    pub template_ref: String,
    pub image_ref: String,
    pub options: RecognizeAnswerSheetApiOptions,
}

impl RecognizeAnswerSheetHttpRequest {
    pub fn into_api_request(self) -> RecognizeAnswerSheetApiRequest {
        RecognizeAnswerSheetApiRequest {
            api_version: ApiVersion::V1,
            request_id: self.request_id,
            template_ref: self.template_ref,
            image_ref: self.image_ref,
            options: self.options,
        }
    }
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes http_request_wrapper --locked
```

Expected: PASS with `2 passed`.

- [ ] **Step 5: Commit wrapper conversion**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/src/server/reqsp.rs services/vision-service/tests/http_routes.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: add HTTP recognition request wrapper"
```

Expected: commit succeeds.

## Task 3: Add recognition route success and API failure tests

**Files:**

- Modify: `services/vision-service/src/server/mod.rs`
- Modify: `services/vision-service/src/server/handlers.rs`
- Modify: `services/vision-service/tests/http_routes.rs`

- [ ] **Step 1: Write failing route tests**

Append to `services/vision-service/tests/http_routes.rs`:

```rust
use axum::http::header::CONTENT_TYPE;
use fusion_api::error::ApiErrorCode;
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;

fn recognition_json(template_ref: &str, image_ref: &str) -> String {
    serde_json::json!({
        "request_id": "req-http-recognize-001",
        "template_ref": template_ref,
        "image_ref": image_ref,
        "options": {
            "save_marked_image": true,
            "save_normalized_image": true,
            "include_debug": false,
            "review_confidence_threshold": 0.85,
            "ocr": { "mode": "disabled", "required": false, "regions": [] }
        }
    })
    .to_string()
}

async fn post_recognition(body: String) -> (StatusCode, Value) {
    let response = build_router()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(RECOGNIZE_ANSWER_SHEET_PATH)
                .header(CONTENT_TYPE, "application/json")
                .body(Body::from(body))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let json: Value = serde_json::from_slice(&body).unwrap();
    (status, json)
}

#[tokio::test]
async fn recognition_route_returns_success_envelope_for_valid_local_files() {
    let template_ref = "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json";
    let image_ref = "fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png";

    let (status, json) = post_recognition(recognition_json(template_ref, image_ref)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["request_id"], "req-http-recognize-001");
    assert!(matches!(json["status"].as_str(), Some("succeeded") | Some("needs_review")));
    assert!(json["error"].is_null());
    assert!(json["result"].is_object());
}

#[tokio::test]
async fn recognition_route_returns_api_failure_envelope_for_blank_request_id() {
    let template_ref = "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json";
    let image_ref = "fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png";
    let mut body: Value = serde_json::from_str(&recognition_json(template_ref, image_ref)).unwrap();
    body["request_id"] = Value::String("  ".to_string());

    let (status, json) = post_recognition(body.to_string()).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["api_version"], "v1");
    assert_eq!(json["status"], "failed");
    assert_eq!(json["error"]["code"], serde_json::to_value(ApiErrorCode::InvalidRequest).unwrap());
    assert!(json["result"].is_null());
}

#[tokio::test]
async fn recognition_route_returns_api_failure_envelope_for_missing_image_file() {
    let template_ref = "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json";
    let image_ref = "fixtures/answer-sheets/real-samples/rendered/missing-sheet.png";

    let (status, json) = post_recognition(recognition_json(template_ref, image_ref)).await;

    assert_eq!(status, StatusCode::OK);
    assert_eq!(json["status"], "failed");
    assert_eq!(json["error"]["code"], serde_json::to_value(ApiErrorCode::ImageNotFound).unwrap());
    assert!(json["result"].is_null());
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes recognition_route --locked
```

Expected: FAIL with `404 Not Found` or missing route handler.

- [ ] **Step 3: Implement recognition route**

Replace `services/vision-service/src/server/mod.rs` with:

```rust
pub mod handlers;
pub mod reqsp;

use axum::routing::{get, post};
use axum::Router;
use fusion_api::version::RECOGNIZE_ANSWER_SHEET_PATH;

pub fn build_router() -> Router {
    Router::new()
        .route("/healthz", get(handlers::healthz))
        .route(RECOGNIZE_ANSWER_SHEET_PATH, post(handlers::recognize_answer_sheet))
}
```

Replace `services/vision-service/src/server/handlers.rs` with:

```rust
use axum::Json;
use fusion_api::answer_sheet::RecognizeAnswerSheetApiEnvelope;
use fusion_api::service::AnswerSheetApiService;

use crate::server::reqsp::{HealthResponse, RecognizeAnswerSheetHttpRequest};

pub async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service: "vision-service".to_string(),
    })
}

pub async fn recognize_answer_sheet(
    Json(request): Json<RecognizeAnswerSheetHttpRequest>,
) -> Json<RecognizeAnswerSheetApiEnvelope> {
    let envelope = AnswerSheetApiService::local_files().recognize_answer_sheet(request.into_api_request());
    Json(envelope)
}
```

- [ ] **Step 4: Run recognition route tests**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes recognition_route --locked
```

Expected: PASS with `3 passed`.

- [ ] **Step 5: Commit recognition route**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/src/server/mod.rs services/vision-service/src/server/handlers.rs services/vision-service/tests/http_routes.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: expose answer sheet recognition over HTTP"
```

Expected: commit succeeds.

## Task 4: Add transport error mapping for malformed JSON and unknown fields

**Files:**

- Modify: `services/vision-service/src/error.rs`
- Modify: `services/vision-service/src/server/handlers.rs`
- Modify: `services/vision-service/tests/http_routes.rs`

- [ ] **Step 1: Write failing transport error tests**

Append to `services/vision-service/tests/http_routes.rs`:

```rust
#[tokio::test]
async fn recognition_route_returns_400_for_malformed_json() {
    let (status, json) = post_recognition("{not-json".to_string()).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"].as_str().unwrap().contains("JSON"));
}

#[tokio::test]
async fn recognition_route_returns_400_for_unknown_http_field() {
    let template_ref = "fixtures/answer-sheets/real-samples/templates/real-answer-sheet-template.json";
    let image_ref = "fixtures/answer-sheets/real-samples/rendered/answer-sheet-filled-1-page1-200dpi.png";
    let mut body: Value = serde_json::from_str(&recognition_json(template_ref, image_ref)).unwrap();
    body["unexpected_business_field"] = Value::Bool(true);

    let (status, json) = post_recognition(body.to_string()).await;

    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(json["error"]["code"], "bad_request");
    assert!(json["error"]["message"].as_str().unwrap().contains("unexpected_business_field"));
}
```

- [ ] **Step 2: Run tests to verify current axum extractor response shape fails expectations**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes 'recognition_route_returns_400' --locked
```

Expected: FAIL because the body is not the `vision-service` error response shape.

- [ ] **Step 3: Add custom JSON extractor wrapper**

Append to `services/vision-service/src/error.rs`:

```rust
use axum::extract::{FromRequest, Request};
use axum::Json;
use serde::de::DeserializeOwned;

#[derive(Debug, Clone)]
pub struct StrictJson<T>(pub T);

impl<S, T> FromRequest<S> for StrictJson<T>
where
    S: Send + Sync,
    T: DeserializeOwned,
{
    type Rejection = HttpError;

    async fn from_request(req: Request, state: &S) -> Result<Self, Self::Rejection> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(rejection) => Err(HttpError::BadRequest {
                message: format!("invalid JSON request body: {rejection}"),
            }),
        }
    }
}
```

Update `services/vision-service/src/server/handlers.rs` recognition extractor:

```rust
use axum::Json;
use fusion_api::answer_sheet::RecognizeAnswerSheetApiEnvelope;
use fusion_api::service::AnswerSheetApiService;

use crate::error::StrictJson;
use crate::server::reqsp::{HealthResponse, RecognizeAnswerSheetHttpRequest};

pub async fn healthz() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        service: "vision-service".to_string(),
    })
}

pub async fn recognize_answer_sheet(
    StrictJson(request): StrictJson<RecognizeAnswerSheetHttpRequest>,
) -> Json<RecognizeAnswerSheetApiEnvelope> {
    let envelope = AnswerSheetApiService::local_files().recognize_answer_sheet(request.into_api_request());
    Json(envelope)
}
```

- [ ] **Step 4: Run transport error tests**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test http_routes 'recognition_route_returns_400' --locked
```

Expected: PASS with `2 passed`.

- [ ] **Step 5: Commit transport errors**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/src/error.rs services/vision-service/src/server/handlers.rs services/vision-service/tests/http_routes.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: map HTTP JSON errors"
```

Expected: commit succeeds.

## Task 5: Add server runner and CLI listen flag

**Files:**

- Modify: `services/vision-service/src/config.rs`
- Modify: `services/vision-service/src/error.rs`
- Modify: `services/vision-service/src/server/mod.rs`
- Create: `services/vision-service/src/main.rs`
- Create: `services/vision-service/tests/config_cli.rs`

- [ ] **Step 1: Write failing config parse tests**

Create `services/vision-service/tests/config_cli.rs`:

```rust
use vision_service::config::HttpConfig;

#[test]
fn default_http_config_listens_on_localhost_3000() {
    assert_eq!(HttpConfig::default().listen.to_string(), "127.0.0.1:3000");
}

#[test]
fn parse_args_accepts_listen_flag() {
    let config = HttpConfig::from_args([
        "vision-service".to_string(),
        "--listen".to_string(),
        "127.0.0.1:3999".to_string(),
    ])
    .unwrap();

    assert_eq!(config.listen.to_string(), "127.0.0.1:3999");
}

#[test]
fn parse_args_rejects_unknown_flags() {
    let error = HttpConfig::from_args(["vision-service".to_string(), "--cos-bucket".to_string()])
        .expect_err("COS config is not part of Phase 1.10");

    assert!(error.contains("unknown argument: --cos-bucket"));
}
```

- [ ] **Step 2: Run config tests to verify they fail**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_cli --locked
```

Expected: FAIL because `HttpConfig::from_args` is not defined.

- [ ] **Step 3: Implement argument parsing**

Replace `services/vision-service/src/config.rs` with:

```rust
use std::net::SocketAddr;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpConfig {
    pub listen: SocketAddr,
}

impl Default for HttpConfig {
    fn default() -> Self {
        Self {
            listen: "127.0.0.1:3000".parse().expect("default listen address"),
        }
    }
}

impl HttpConfig {
    pub fn from_args<I>(args: I) -> Result<Self, String>
    where
        I: IntoIterator<Item = String>,
    {
        let mut config = Self::default();
        let mut args = args.into_iter();
        let _program = args.next();

        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--listen" => {
                    let value = args
                        .next()
                        .ok_or_else(|| "missing value for --listen".to_string())?;
                    config.listen = value
                        .parse()
                        .map_err(|error| format!("invalid --listen address: {error}"))?;
                }
                "--help" | "-h" => return Err(Self::usage()),
                unknown => return Err(format!("unknown argument: {unknown}\n{}", Self::usage())),
            }
        }

        Ok(config)
    }

    pub fn usage() -> String {
        "Usage: vision-service [--listen HOST:PORT]".to_string()
    }
}
```

- [ ] **Step 4: Add server runner and main**

Append startup error variants to `services/vision-service/src/error.rs` enum and `IntoResponse` match stays for `BadRequest` only:

```rust
#[derive(Debug, thiserror::Error)]
pub enum HttpError {
    #[error("{message}")]
    BadRequest { message: String },
    #[error("failed to bind HTTP listener at {addr}: {source}")]
    Bind {
        addr: std::net::SocketAddr,
        source: std::io::Error,
    },
    #[error("HTTP server failed: {0}")]
    Serve(std::io::Error),
}
```

Use this complete `IntoResponse` implementation:

```rust
impl IntoResponse for HttpError {
    fn into_response(self) -> Response {
        match self {
            HttpError::BadRequest { message } => (
                StatusCode::BAD_REQUEST,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "bad_request",
                        message,
                    },
                }),
            )
                .into_response(),
            HttpError::Bind { .. } | HttpError::Serve(_) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(HttpErrorResponse {
                    error: HttpErrorBody {
                        code: "internal_error",
                        message: self.to_string(),
                    },
                }),
            )
                .into_response(),
        }
    }
}
```

Append to `services/vision-service/src/server/mod.rs`:

```rust
use crate::config::HttpConfig;
use crate::error::HttpError;

pub async fn run_server(config: HttpConfig) -> Result<(), HttpError> {
    let listener = tokio::net::TcpListener::bind(config.listen)
        .await
        .map_err(|source| HttpError::Bind {
            addr: config.listen,
            source,
        })?;

    axum::serve(listener, build_router())
        .await
        .map_err(HttpError::Serve)
}
```

Create `services/vision-service/src/main.rs`:

```rust
use vision_service::config::HttpConfig;
use vision_service::server::run_server;

#[tokio::main]
async fn main() {
    let config = match HttpConfig::from_args(std::env::args()) {
        Ok(config) => config,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };

    if let Err(error) = run_server(config).await {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
```

- [ ] **Step 5: Run config tests and binary check**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --test config_cli --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo check -p vision-service --bin vision-service --locked
```

Expected: config tests PASS with `3 passed`; binary check PASS.

- [ ] **Step 6: Commit CLI runner**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add services/vision-service/src/config.rs services/vision-service/src/error.rs services/vision-service/src/server/mod.rs services/vision-service/src/main.rs services/vision-service/tests/config_cli.rs
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "feat: add HTTP service runner"
```

Expected: commit succeeds.

## Task 6: Update documentation and final verification

**Files:**

- Modify: `docs/20-modules/vision-service/README.md`
- Modify: `docs/superpowers/specs/2026-07-26-phase1-10-http-serviceization-design.md`
- Modify: `docs/README.md` if links need adjustment

- [ ] **Step 1: Confirm docs mention the implemented path constant**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk grep '/v1/answer-sheets' docs/20-modules/vision-service docs/superpowers/specs/2026-07-26-phase1-10-http-serviceization-design.md services/vision-service/src
```

Expected: docs mention the colon-style v1 recognition path; implementation uses `RECOGNIZE_ANSWER_SHEET_PATH`; the superseded plural `recognitions` path does not appear.

- [ ] **Step 2: Run final verification**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo fmt --check
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test -p vision-service --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk cargo test --workspace --locked
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH python3 - <<'PY'
from pathlib import Path
import re
root = Path('docs')
missing = []
for path in root.rglob('*.md'):
    text = path.read_text()
    for target in re.findall(r'\]\(([^)#][^)]*)\)', text):
        if '://' in target or target.startswith('mailto:'):
            continue
        linked = (path.parent / target).resolve()
        if not linked.exists():
            missing.append((str(path), target))
if missing:
    for path, target in missing:
        print(f'missing link: {path} -> {target}')
    raise SystemExit(1)
print('markdown_links=ok')
PY
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH git diff --check
```

Expected:

- fmt check PASS
- `vision-service` tests PASS
- workspace tests PASS
- docs link checker prints `markdown_links=ok`
- `git diff --check` exits 0

- [ ] **Step 3: Check dependency boundaries**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH cargo tree -p vision-service --locked | grep -E 'axum|tokio|fusion-api'
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH cargo tree -p fusion-sdk --locked | grep -E 'exam-runtime|answer-sheet-engine|ocr-runtime|omr-engine' && exit 1 || echo 'sdk_runtime_boundary=ok'
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH cargo tree -p omr-engine --locked | grep -E 'fusion-api|fusion-sdk|answer-sheet-engine|ocr-runtime|exam-runtime' && exit 1 || echo 'omr_dependency_boundary=ok'
```

Expected:

- `vision-service` tree includes `axum`, `tokio`, and `fusion-api`.
- SDK boundary prints `sdk_runtime_boundary=ok`.
- OMR boundary prints `omr_dependency_boundary=ok`.

- [ ] **Step 4: Commit docs and any final fixes**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git status --short
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git add docs/20-modules/vision-service/README.md docs/superpowers/specs/2026-07-26-phase1-10-http-serviceization-design.md docs/README.md
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git commit -m "docs: document HTTP service module"
```

Expected: commit succeeds if docs changed after prior commits. If there are no staged docs changes because they were committed before implementation, skip this commit and record the existing commit SHA.

- [ ] **Step 5: Final clean status**

Run:

```bash
PATH=/opt/homebrew/bin:/Volumes/wdata/rust/.cargo/bin:$PATH rtk git status --short
```

Expected: no tracked-file changes. Pre-existing untracked `.codegraph/` may remain and must not be modified or deleted.

## Self-review checklist

Spec coverage:

- Minimal HTTP service: Tasks 1, 3, 5.
- Local file paths only: Tasks 2, 3, documentation scope.
- COS deferred: Scope boundaries and config tests rejecting `--cos-bucket`.
- No upload/auth/DB/queue/remote URL/model download: Scope boundaries and no files/tasks add those features.
- `fusion-api` stable DTO boundary: Task 2 conversion, module docs.
- `vision-service::server::reqsp` route-specific wrappers: Tasks 2 and 4.
- `/v1` version carried by path: Task 2 conversion sets `ApiVersion::V1`.
- Health endpoint: Task 1.
- Existing public recognition path: Task 3 uses `RECOGNIZE_ANSWER_SHEET_PATH`.

Placeholder scan targets:

- Run a placeholder scan against this plan before execution and require zero hits.
- The module documentation may describe future extension points, but this implementation plan must not add those features.

Type consistency:

- `RecognizeAnswerSheetHttpRequest` is defined in `vision_service::server::reqsp` before route usage.
- `into_api_request()` returns `fusion_api::answer_sheet::RecognizeAnswerSheetApiRequest`.
- `build_router()` returns `axum::Router` and is used directly in tests.
- `run_server(HttpConfig)` is called only by `main.rs`.
