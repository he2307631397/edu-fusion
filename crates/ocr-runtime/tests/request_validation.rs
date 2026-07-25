use fusion_core::{FusionErrorKind, ImageSize, Region};
use ocr_runtime::{OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest, OcrRuntime};
use std::collections::BTreeMap;

fn image() -> OcrImage {
    OcrImage {
        image_id: "normalized-page-1".to_string(),
        size: ImageSize::new(100, 80).expect("size"),
        pixels: vec![240; 100 * 80],
    }
}

fn region(region_id: &str, rect: Region) -> OcrRegion {
    OcrRegion {
        region_id: region_id.to_string(),
        label: region_id.to_string(),
        kind: OcrRegionKind::StudentName,
        rect,
        expected_language: Some("zh-Hans".to_string()),
        metadata: BTreeMap::new(),
    }
}

fn request() -> OcrRequest {
    OcrRequest {
        image: image(),
        regions: vec![region(
            "student_name",
            Region::new(1.0, 1.0, 20.0, 10.0).expect("region"),
        )],
        options: OcrOptions::default(),
        source_image: None,
    }
}

#[test]
fn accepts_non_empty_image_data_with_matching_size_and_valid_region() {
    OcrRuntime::validate_request(&request()).expect("valid request");
}

#[test]
fn validates_non_empty_image_id() {
    let mut request = request();
    request.image.image_id.clear();

    let error = OcrRuntime::validate_request(&request).expect_err("empty image id is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR image id must not be empty"));
}

#[test]
fn validates_non_empty_image_data() {
    let mut request = request();
    request.image.pixels.clear();

    let error = OcrRuntime::validate_request(&request).expect_err("empty image is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error
        .message()
        .contains("OCR image pixels must not be empty"));
}

#[test]
fn validates_pixel_count_matches_image_size() {
    let mut request = request();
    request.image.pixels.pop();

    let error = OcrRuntime::validate_request(&request).expect_err("wrong pixel count is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error
        .message()
        .contains("OCR image pixel count must be 8000, got 7999"));
}

#[test]
fn validates_region_bounds() {
    let mut request = request();
    request.regions = vec![region(
        "student_name",
        Region::new(95.0, 70.0, 10.0, 8.0).expect("region"),
    )];

    let error = OcrRuntime::validate_request(&request).expect_err("region is out of bounds");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error
        .message()
        .contains("OCR region student_name is outside image bounds"));
}

#[test]
fn validates_empty_region_ids() {
    let mut request = request();
    request.regions = vec![region(
        "",
        Region::new(1.0, 1.0, 20.0, 10.0).expect("region"),
    )];

    let error = OcrRuntime::validate_request(&request).expect_err("empty region id is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error.message().contains("OCR region id must not be empty"));
}

#[test]
fn validates_duplicate_region_ids() {
    let mut request = request();
    request.regions = vec![
        region(
            "student_name",
            Region::new(1.0, 1.0, 20.0, 10.0).expect("region"),
        ),
        region(
            "student_name",
            Region::new(1.0, 20.0, 20.0, 10.0).expect("region"),
        ),
    ];

    let error = OcrRuntime::validate_request(&request).expect_err("duplicate id is invalid");

    assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    assert!(error
        .message()
        .contains("duplicate OCR region id: student_name"));
}

#[test]
fn validates_low_confidence_threshold() {
    for threshold in [f32::NAN, f32::INFINITY, -0.01, 1.01] {
        let mut request = request();
        request.options.low_confidence_threshold = threshold;

        let error = OcrRuntime::validate_request(&request).expect_err("threshold is invalid");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error
            .message()
            .contains("OCR low confidence threshold must be finite and between 0.0 and 1.0"));
    }
}
