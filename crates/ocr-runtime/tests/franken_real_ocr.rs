#![cfg(feature = "franken-ocr")]

use fusion_core::{ImageSize, Region};
use ocr_runtime::{
    FrankenOcrBackend, FrankenOcrConfig, OcrBackend, OcrImage, OcrImageArtifact,
    OcrImageArtifactType, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest, OcrTextStatus,
};
use std::path::PathBuf;

#[test]
#[ignore = "requires EDUFUSION_FRANKEN_OCR_MODEL pointing at a real local franken_ocr .focrq model"]
fn recognizes_simple_name_fixture_with_real_franken_ocr_model() {
    let model_path = std::env::var_os("EDUFUSION_FRANKEN_OCR_MODEL")
        .map(PathBuf::from)
        .expect("set EDUFUSION_FRANKEN_OCR_MODEL to a local .focrq model for ignored smoke test");
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("fixtures/ocr/text-region/simple-name.png");
    let image = image::open(&fixture)
        .expect("fixture image opens")
        .to_luma8();
    let (width, height) = image.dimensions();
    let backend = FrankenOcrBackend::new(FrankenOcrConfig::explicit_model(model_path))
        .expect("construct franken OCR backend");
    let request = OcrRequest {
        image: OcrImage {
            image_id: "simple-name-fixture".to_string(),
            size: ImageSize::new(width, height).expect("fixture dimensions are non-zero"),
            pixels: image.into_raw(),
        },
        regions: vec![OcrRegion {
            region_id: "student_name".to_string(),
            label: "Student name".to_string(),
            kind: OcrRegionKind::StudentName,
            rect: Region::new(0.0, 0.0, width as f32, height as f32).expect("full image region"),
            expected_language: Some("en".to_string()),
            metadata: Default::default(),
        }],
        options: OcrOptions::default(),
        source_image: Some(OcrImageArtifact {
            artifact_ref: fixture.display().to_string(),
            artifact_type: OcrImageArtifactType::Source,
        }),
    };

    let results = backend
        .recognize_text(&request)
        .expect("real franken OCR recognition succeeds");

    assert_eq!(results.len(), 1);
    assert_eq!(results[0].region_id, "student_name");
    assert_eq!(results[0].status, OcrTextStatus::Recognized);
    assert!(
        results[0].text.to_ascii_uppercase().contains("NAME"),
        "unexpected OCR text: {:?}",
        results[0].text
    );
    assert_eq!(results[0].confidence.value(), 1.0);
    assert_eq!(results[0].evidence.region, request.regions[0].rect);
    assert_eq!(results[0].evidence.source_image, request.source_image);
}
