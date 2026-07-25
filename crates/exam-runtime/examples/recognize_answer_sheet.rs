use exam_runtime::answer_sheet::{recognize_answer_sheet_files, RecognizeAnswerSheetFilesRequest};
use omr_engine::OmrOptions;
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    if let Err(error) = run() {
        eprintln!("recognize_answer_sheet failed: {}", error.message());
        process::exit(1);
    }
}

fn run() -> fusion_core::FusionResult<()> {
    let args = parse_args()?;
    let result = recognize_answer_sheet_files(RecognizeAnswerSheetFilesRequest {
        template_path: args.template_path,
        image_path: args.image_path,
        options: OmrOptions::default(),
    })?;
    let json = serde_json::to_string_pretty(&result).map_err(|error| {
        fusion_core::FusionError::recognition_failed(format!(
            "recognition result could not be serialized: {error}"
        ))
    })?;
    println!("{json}");
    Ok(())
}

struct CliArgs {
    template_path: PathBuf,
    image_path: PathBuf,
}

fn parse_args() -> fusion_core::FusionResult<CliArgs> {
    let mut template_path = None;
    let mut image_path = None;
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--template" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--template requires a path")
                })?;
                template_path = Some(PathBuf::from(value));
            }
            "--image" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--image requires a path")
                })?;
                image_path = Some(PathBuf::from(value));
            }
            "--help" | "-h" => {
                print_usage();
                process::exit(0);
            }
            other => {
                return Err(fusion_core::FusionError::invalid_input(format!(
                    "unknown argument: {other}"
                )));
            }
        }
    }

    let template_path = template_path.ok_or_else(|| {
        fusion_core::FusionError::invalid_input("missing required --template <path>")
    })?;
    let image_path = image_path.ok_or_else(|| {
        fusion_core::FusionError::invalid_input("missing required --image <path>")
    })?;

    Ok(CliArgs {
        template_path,
        image_path,
    })
}

fn print_usage() {
    eprintln!(
        "Usage: cargo run -p exam-runtime --example recognize_answer_sheet -- --template <template.json> --image <sheet.png>"
    );
}
