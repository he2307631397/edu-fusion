use omr_engine::template_detect::{
    detect_template_candidates, load_detection_hints, write_detection_overlay,
};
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
    let overlay_path = args.next();
    if args.next().is_some() {
        return Err(usage_error());
    }

    let hints = load_detection_hints(&hints_path)?;
    let report = detect_template_candidates(&image_path, &hints)?;
    let json = serde_json::to_string_pretty(&report)?;
    std::fs::write(&report_path, json)?;

    if let Some(overlay_path) = &overlay_path {
        write_detection_overlay(&image_path, &report.candidates, overlay_path)?;
    }

    println!(
        "detected {} candidates for {}x{} image; rejected {} contours; wrote {}{}",
        report.accepted_count,
        report.image_width,
        report.image_height,
        report.rejected_count,
        report_path.display(),
        overlay_path
            .as_ref()
            .map(|path| format!(" and {}", path.display()))
            .unwrap_or_default()
    );
    Ok(())
}

fn usage_error() -> Box<dyn std::error::Error> {
    "usage: detect_answer_sheet_template <image.png> <hints.json> <report.json> [overlay.png]"
        .into()
}
