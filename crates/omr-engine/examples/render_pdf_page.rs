use fusion_core::{FusionError, FusionResult};
use omr_engine::image_io::encode_gray_png_file;
use omr_engine::pdf_render::{render_pdf_page_file, PdfRenderOptions};
use std::path::PathBuf;

fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn run() -> FusionResult<()> {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 5 || args[1] == "--help" || args[1] == "-h" {
        print_help(&args[0]);
        if args.len() == 2 {
            return Ok(());
        }
        return Err(FusionError::invalid_input("expected exactly 4 arguments"));
    }

    let pdf_path = PathBuf::from(&args[1]);
    let page_number = parse_u16("page_number", &args[2])?;
    let dpi = parse_u16("dpi", &args[3])?;
    let output_png = PathBuf::from(&args[4]);

    let rendered = render_pdf_page_file(&pdf_path, PdfRenderOptions { page_number, dpi })?;
    encode_gray_png_file(&rendered.image, &output_png)?;
    eprintln!(
        "rendered page {} of {} at {} dpi to {} ({}x{})",
        rendered.metadata.page_number,
        rendered.metadata.page_count,
        rendered.metadata.dpi,
        output_png.display(),
        rendered.metadata.rendered_size.width,
        rendered.metadata.rendered_size.height
    );
    Ok(())
}

fn parse_u16(name: &str, value: &str) -> FusionResult<u16> {
    value
        .parse::<u16>()
        .map_err(|error| FusionError::invalid_input(format!("{name} must be a u16: {error}")))
}

fn print_help(program: &str) {
    eprintln!("Usage: {program} <input.pdf> <page_number> <dpi> <output.png>");
    eprintln!("Example: {program} docs/answersheet/答题卡模版.pdf 1 200 fixtures/answer-sheets/real-samples/rendered/answer-sheet-template-page1-200dpi.png");
}
