use omr_engine::template_detect::{detect_template_candidates, load_detection_hints};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1).map(PathBuf::from);
    let image_path = args.next().ok_or_else(|| usage_error())?;
    let hints_path = args.next().ok_or_else(|| usage_error())?;
    let report_path = args.next().ok_or_else(|| usage_error())?;
    if args.next().is_some() {
        return Err(usage_error());
    }

    let hints = load_detection_hints(&hints_path)?;
    let report = detect_template_candidates(&image_path, &hints)?;
    let json = serde_json::to_string_pretty(&report)?;
    std::fs::write(&report_path, json)?;

    println!(
        "detected {} candidates for {}x{} image; rejected {} contours; wrote {}",
        report.accepted_count,
        report.image_width,
        report.image_height,
        report.rejected_count,
        report_path.display()
    );
    Ok(())
}

fn usage_error() -> Box<dyn std::error::Error> {
    "usage: detect_answer_sheet_template <image.png> <hints.json> <report.json>".into()
}
