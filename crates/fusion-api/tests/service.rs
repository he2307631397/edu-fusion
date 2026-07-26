#![cfg(feature = "service")]

use fusion_api::answer_sheet::{RecognizeAnswerSheetApiOptions, RecognizeAnswerSheetApiRequest};
use fusion_api::error::ApiErrorCode;
use fusion_api::service::AnswerSheetApiService;
use fusion_api::version::ApiVersion;
use fusion_api::TaskStatus;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

static TEMP_COUNTER: AtomicUsize = AtomicUsize::new(0);

fn temp_path(name: &str) -> PathBuf {
    let mut path = std::env::temp_dir();
    path.push(format!(
        "edufusion-phase19-{}-{}-{}",
        std::process::id(),
        TEMP_COUNTER.fetch_add(1, Ordering::Relaxed),
        name
    ));
    path
}

fn write_template() -> PathBuf {
    let path = temp_path("template.json");
    fs::write(
        &path,
        r#"{
          "template_id": "simple-choice-v1",
          "version": "1.0.0",
          "page": { "width": 40, "height": 20 },
          "defaults": { "bubble_width": 10.0, "bubble_height": 10.0, "empty_value": "" },
          "field_blocks": [{
            "block_id": "choice_block_1",
            "field_type": "single_choice",
            "field_labels": ["q1"],
            "bubble_values": ["A", "B"],
            "origin": { "x": 5.0, "y": 5.0 },
            "bubble_gap": { "x": 15.0, "y": 0.0 },
            "label_gap": { "x": 0.0, "y": 20.0 },
            "direction": "horizontal",
            "bubble_size": null
          }],
          "output_columns": ["q1"]
        }"#,
    )
    .unwrap();
    path
}

fn write_png() -> PathBuf {
    let path = temp_path("sheet.png");
    let image = image::ImageBuffer::<image::Luma<u8>, Vec<u8>>::from_fn(40, 20, |x, y| {
        if (5..15).contains(&x) && (5..15).contains(&y) {
            image::Luma([60])
        } else {
            image::Luma([220])
        }
    });
    image.save(&path).unwrap();
    path
}

fn request(template_path: &PathBuf, image_path: &PathBuf) -> RecognizeAnswerSheetApiRequest {
    RecognizeAnswerSheetApiRequest {
        api_version: ApiVersion::V1,
        request_id: "req-service".to_string(),
        template_ref: template_path.display().to_string(),
        image_ref: image_path.display().to_string(),
        options: RecognizeAnswerSheetApiOptions::default(),
    }
}

fn invalid_request_error(request: RecognizeAnswerSheetApiRequest) -> fusion_api::error::ApiError {
    let envelope = AnswerSheetApiService::local_files().recognize_answer_sheet(request);

    assert_eq!(envelope.status, TaskStatus::Failed);
    assert!(envelope.result.is_none());
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::InvalidRequest);
    error
}

#[test]
fn file_service_recognizes_template_and_png() {
    let template_path = write_template();
    let image_path = write_png();

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_path, &image_path));

    fs::remove_file(template_path).unwrap();
    fs::remove_file(image_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Succeeded);
    assert!(envelope.error.is_none());
    let result = envelope.result.expect("result");
    assert_eq!(result.template_id, "simple-choice-v1");
    assert_eq!(result.answers[0].field_label, "q1");
    assert_eq!(result.answers[0].selected, vec!["A"]);
}

#[test]
fn file_service_maps_missing_template_to_template_not_found() {
    let image_path = write_png();
    let missing_template = temp_path("missing-template.json");

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&missing_template, &image_path));

    fs::remove_file(image_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::TemplateNotFound);
}

#[test]
fn file_service_maps_missing_image_to_image_not_found() {
    let template_path = write_template();
    let missing_image = temp_path("missing-image.png");

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_path, &missing_image));

    fs::remove_file(template_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::ImageNotFound);
}

#[test]
fn file_service_does_not_map_unreadable_template_directory_to_not_found() {
    let template_dir = temp_path("template-dir");
    let image_path = write_png();
    fs::create_dir(&template_dir).unwrap();

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_dir, &image_path));

    fs::remove_dir(template_dir).unwrap();
    fs::remove_file(image_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::InvalidRequest);
}

#[test]
fn file_service_does_not_map_unreadable_image_directory_to_not_found() {
    let template_path = write_template();
    let image_dir = temp_path("image-dir");
    fs::create_dir(&image_dir).unwrap();

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_path, &image_dir));

    fs::remove_file(template_path).unwrap();
    fs::remove_dir(image_dir).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::InvalidRequest);
}

#[test]
fn file_service_does_not_map_existing_template_directory_with_not_found_in_path() {
    let template_dir = temp_path("not found template-dir");
    let image_path = write_png();
    fs::create_dir(&template_dir).unwrap();

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_dir, &image_path));

    fs::remove_dir(template_dir).unwrap();
    fs::remove_file(image_path).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::InvalidRequest);
}

#[test]
fn file_service_does_not_map_existing_image_directory_with_not_found_in_path() {
    let template_path = write_template();
    let image_dir = temp_path("not found image-dir");
    fs::create_dir(&image_dir).unwrap();

    let envelope = AnswerSheetApiService::local_files()
        .recognize_answer_sheet(request(&template_path, &image_dir));

    fs::remove_file(template_path).unwrap();
    fs::remove_dir(image_dir).unwrap();

    assert_eq!(envelope.status, TaskStatus::Failed);
    let error = envelope.error.expect("error");
    assert_eq!(error.code, ApiErrorCode::InvalidRequest);
}

#[test]
fn file_service_rejects_blank_request_id_before_runtime_dispatch() {
    let template_path = temp_path("unused-template.json");
    let image_path = temp_path("unused-image.png");
    let mut request = request(&template_path, &image_path);
    request.request_id = "  ".to_string();

    let error = invalid_request_error(request);

    assert_eq!(error.message, "request_id must not be empty");
    assert_eq!(error.details[0].path, "$.request_id");
}

#[test]
fn file_service_rejects_blank_template_ref_before_runtime_dispatch() {
    let image_path = temp_path("unused-image.png");
    let request = request(&PathBuf::from(" "), &image_path);

    let error = invalid_request_error(request);

    assert_eq!(error.message, "template_ref must not be empty");
    assert_eq!(error.details[0].path, "$.template_ref");
}

#[test]
fn file_service_rejects_blank_image_ref_before_runtime_dispatch() {
    let template_path = temp_path("unused-template.json");
    let request = request(&template_path, &PathBuf::from("\t"));

    let error = invalid_request_error(request);

    assert_eq!(error.message, "image_ref must not be empty");
    assert_eq!(error.details[0].path, "$.image_ref");
}

#[test]
fn file_service_rejects_review_threshold_outside_unit_interval() {
    let template_path = temp_path("unused-template.json");
    let image_path = temp_path("unused-image.png");
    let mut request = request(&template_path, &image_path);
    request.options.review_confidence_threshold = 1.01;

    let error = invalid_request_error(request);

    assert_eq!(
        error.message,
        "review_confidence_threshold must be between 0.0 and 1.0"
    );
    assert_eq!(
        error.details[0].path,
        "$.options.review_confidence_threshold"
    );
}
