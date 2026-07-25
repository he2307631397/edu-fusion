use exam_runtime::answer_sheet::{recognize_answer_sheet_pdf, RecognizeAnswerSheetPdfRequest};
use omr_engine::OmrOptions;
use std::env;
use std::path::PathBuf;
use std::process;

fn main() {
    if let Err(error) = run() {
        eprintln!("recognize_answer_sheet_pdf failed: {}", error.message());
        process::exit(1);
    }
}

fn run() -> fusion_core::FusionResult<()> {
    let args = parse_args()?;
    let result = recognize_answer_sheet_pdf(RecognizeAnswerSheetPdfRequest {
        template_path: args.template_path,
        pdf_path: args.pdf_path,
        page_number: args.page_number,
        dpi: args.dpi,
        options: OmrOptions::default(),
    })?;
    let json = serde_json::to_string_pretty(&result).map_err(|error| {
        fusion_core::FusionError::recognition_failed(format!(
            "PDF recognition result could not be serialized: {error}"
        ))
    })?;
    println!("{json}");
    Ok(())
}

struct CliArgs {
    template_path: PathBuf,
    pdf_path: PathBuf,
    page_number: u16,
    dpi: u16,
}

fn parse_args() -> fusion_core::FusionResult<CliArgs> {
    let mut template_path = None;
    let mut pdf_path = None;
    let mut page_number = None;
    let mut dpi = Some(200);
    let mut args = env::args().skip(1);

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--template" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--template requires a path")
                })?;
                template_path = Some(PathBuf::from(value));
            }
            "--pdf" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--pdf requires a path")
                })?;
                pdf_path = Some(PathBuf::from(value));
            }
            "--page" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--page requires a 1-based page number")
                })?;
                let parsed = value.parse::<u16>().map_err(|error| {
                    fusion_core::FusionError::invalid_input(format!(
                        "--page must be a 1-based integer: {error}"
                    ))
                })?;
                page_number = Some(parsed);
            }
            "--dpi" => {
                let value = args.next().ok_or_else(|| {
                    fusion_core::FusionError::invalid_input("--dpi requires a positive integer")
                })?;
                let parsed = value.parse::<u16>().map_err(|error| {
                    fusion_core::FusionError::invalid_input(format!(
                        "--dpi must be a positive integer: {error}"
                    ))
                })?;
                dpi = Some(parsed);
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

    Ok(CliArgs {
        template_path: template_path.ok_or_else(|| {
            fusion_core::FusionError::invalid_input("missing required --template TEMPLATE_JSON")
        })?,
        pdf_path: pdf_path.ok_or_else(|| {
            fusion_core::FusionError::invalid_input("missing required --pdf SHEET_PDF")
        })?,
        page_number: page_number.ok_or_else(|| {
            fusion_core::FusionError::invalid_input("missing required --page PAGE_NUMBER")
        })?,
        dpi: dpi.expect("default dpi is set"),
    })
}

fn print_usage() {
    eprintln!(
        "Usage: cargo run -p exam-runtime --features pdf --example recognize_answer_sheet_pdf -- --template TEMPLATE_JSON --pdf SHEET_PDF --page PAGE_NUMBER [--dpi DPI]"
    );
}
