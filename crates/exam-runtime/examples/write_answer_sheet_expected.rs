use exam_runtime::answer_sheet::{
    recognize_answer_sheet_files, stable_answer_sheet_recognition_json,
    RecognizeAnswerSheetFilesRequest,
};
use fusion_core::{FusionError, FusionResult};
use omr_engine::OmrOptions;
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> FusionResult<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() == 2 && matches!(args[1].as_str(), "--help" | "-h") {
        print_help(&args[0]);
        return Ok(());
    }
    if args.len() != 4 {
        print_help(&args[0]);
        return Err(FusionError::invalid_input("expected exactly 3 arguments"));
    }

    let template_path = PathBuf::from(&args[1]);
    let image_path = PathBuf::from(&args[2]);
    let output_path = PathBuf::from(&args[3]);
    let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
        template_path,
        image_path,
        options: OmrOptions::default(),
    })?;
    let stable = stable_answer_sheet_recognition_json(result);
    let json = serde_json::to_string_pretty(&stable).map_err(|error| {
        FusionError::recognition_failed(format!("expected JSON could not be serialized: {error}"))
    })?;
    std::fs::write(&output_path, format!("{json}\n")).map_err(|error| {
        FusionError::invalid_input(format!(
            "expected JSON file {} could not be written: {error}",
            output_path.display()
        ))
    })?;
    eprintln!("wrote {}", output_path.display());
    Ok(())
}

fn print_help(program: &str) {
    eprintln!("Usage: {program} <template.json> <sheet.png> <expected.json>");
}
