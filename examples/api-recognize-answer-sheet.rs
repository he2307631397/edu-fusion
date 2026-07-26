use fusion_api::service::AnswerSheetApiService;
use fusion_sdk::answer_sheet::RecognizeAnswerSheetBuilder;

fn main() {
    let request = RecognizeAnswerSheetBuilder::new(
        "req-example-001",
        "fixtures/answer-sheets/templates/simple-choice.json",
        "fixtures/answer-sheets/images/simple-choice.png",
    )
    .review_confidence_threshold(0.85)
    .build();

    let response = AnswerSheetApiService::local_files().recognize_answer_sheet(request);
    println!(
        "{}",
        serde_json::to_string_pretty(&response).expect("serialize API response")
    );
}
