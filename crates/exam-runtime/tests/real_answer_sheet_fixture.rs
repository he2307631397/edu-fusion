use exam_runtime::answer_sheet::{
    recognize_answer_sheet_files, stable_answer_sheet_recognition_json,
    RecognizeAnswerSheetFilesRequest,
};
use omr_engine::OmrOptions;
use std::path::{Path, PathBuf};

#[test]
fn recognizes_real_answer_sheet_filled_sample_1_against_expected_json() {
    assert_real_fixture_matches(
        "answer-sheet-filled-1-page1-200dpi.png",
        "answer-sheet-filled-1.expected.json",
    );
}

#[test]
fn recognizes_real_answer_sheet_filled_sample_2_against_expected_json() {
    assert_real_fixture_matches(
        "answer-sheet-filled-2-page1-200dpi.png",
        "answer-sheet-filled-2.expected.json",
    );
}

fn assert_real_fixture_matches(image_name: &str, expected_name: &str) {
    let root = fixture_root();
    let template_path = root.join("templates/real-answer-sheet-template.json");
    let image_path = root.join("rendered").join(image_name);
    let expected_path = root.join("expected").join(expected_name);

    let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
        template_path,
        image_path,
        options: OmrOptions::default(),
    })
    .expect("real answer sheet recognizes");
    let actual = serde_json::to_string_pretty(&stable_answer_sheet_recognition_json(result))
        .expect("actual recognition serializes");
    let expected = std::fs::read_to_string(&expected_path).expect("expected JSON is readable");

    assert_eq!(actual.trim_end(), expected.trim_end());
}

fn fixture_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/answer-sheets/real-samples")
}
