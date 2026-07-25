use answer_sheet_engine::layout::expand_template_bubbles;
use answer_sheet_engine::template_io::load_template_json_file;
use fusion_core::{FusionError, FusionResult, Region};
use image::{Rgb, RgbImage};
use serde::Deserialize;
use std::path::{Path, PathBuf};

const TEMPLATE_COLOR: Rgb<u8> = Rgb([0, 180, 255]);
const REGION_COLOR: Rgb<u8> = Rgb([255, 80, 0]);

fn main() {
    if let Err(error) = run() {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}

fn run() -> FusionResult<()> {
    let fixture_dir = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("fixtures/answer-sheets/real-samples"));
    let image_path = fixture_dir.join("rendered/answer-sheet-template-page1-200dpi.png");
    let template_path = fixture_dir.join("templates/real-answer-sheet-template.json");
    let regions_path = fixture_dir.join("templates/real-answer-sheet-regions.json");
    let overlay_dir = fixture_dir.join("overlays");
    std::fs::create_dir_all(&overlay_dir).map_err(|error| {
        FusionError::invalid_input(format!(
            "overlay directory {} could not be created: {error}",
            overlay_dir.display()
        ))
    })?;

    write_template_overlay(
        &image_path,
        &template_path,
        &overlay_dir.join("real-answer-sheet-template-confirmed-overlay.png"),
    )?;
    write_regions_overlay(
        &image_path,
        &regions_path,
        &overlay_dir.join("real-answer-sheet-regions-overlay.png"),
    )?;
    Ok(())
}

fn write_template_overlay(
    image_path: &Path,
    template_path: &Path,
    output_path: &Path,
) -> FusionResult<()> {
    let mut image = load_rgb_image(image_path)?;
    let template = load_template_json_file(template_path)?;
    let bubbles = expand_template_bubbles(&template)?;
    if bubbles.len() != 186 {
        return Err(FusionError::template_invalid(format!(
            "confirmed real template should expand to 186 bubbles, got {}",
            bubbles.len()
        )));
    }
    for bubble in &bubbles {
        draw_rect(&mut image, bubble.region, TEMPLATE_COLOR, 2);
    }
    image.save(output_path).map_err(|error| {
        FusionError::invalid_input(format!(
            "template overlay {} could not be written: {error}",
            output_path.display()
        ))
    })?;
    println!("wrote {} confirmed bubble boxes", bubbles.len());
    Ok(())
}

fn write_regions_overlay(
    image_path: &Path,
    regions_path: &Path,
    output_path: &Path,
) -> FusionResult<()> {
    let mut image = load_rgb_image(image_path)?;
    let fixture: RegionFixture =
        serde_json::from_str(&std::fs::read_to_string(regions_path).map_err(|error| {
            FusionError::invalid_input(format!(
                "regions fixture {} could not be read: {error}",
                regions_path.display()
            ))
        })?)
        .map_err(|error| {
            FusionError::template_invalid(format!("regions fixture is invalid: {error}"))
        })?;
    if fixture.regions.len() != 6 {
        return Err(FusionError::template_invalid(format!(
            "real region fixture should contain six app annotated regions, got {}",
            fixture.regions.len()
        )));
    }
    for region in &fixture.regions {
        draw_rect(&mut image, region.rect, REGION_COLOR, 4);
    }
    image.save(output_path).map_err(|error| {
        FusionError::invalid_input(format!(
            "regions overlay {} could not be written: {error}",
            output_path.display()
        ))
    })?;
    println!("wrote {} annotated region boxes", fixture.regions.len());
    Ok(())
}

fn load_rgb_image(path: &Path) -> FusionResult<RgbImage> {
    image::open(path)
        .map_err(|error| {
            FusionError::image_decode(format!(
                "image {} could not be loaded: {error}",
                path.display()
            ))
        })
        .map(|image| image.to_rgb8())
}

fn draw_rect(image: &mut RgbImage, region: Region, color: Rgb<u8>, thickness: u32) {
    let width = image.width();
    let height = image.height();
    let left = region.x.round().max(0.0) as u32;
    let top = region.y.round().max(0.0) as u32;
    let right = (region.x + region.width)
        .round()
        .clamp(0.0, width.saturating_sub(1) as f32) as u32;
    let bottom = (region.y + region.height)
        .round()
        .clamp(0.0, height.saturating_sub(1) as f32) as u32;

    for offset in 0..thickness {
        let x0 = left.saturating_add(offset).min(width.saturating_sub(1));
        let y0 = top.saturating_add(offset).min(height.saturating_sub(1));
        let x1 = right.saturating_sub(offset);
        let y1 = bottom.saturating_sub(offset);
        for x in x0..=x1 {
            image.put_pixel(x, y0, color);
            image.put_pixel(x, y1, color);
        }
        for y in y0..=y1 {
            image.put_pixel(x0, y, color);
            image.put_pixel(x1, y, color);
        }
    }
}

#[derive(Debug, Deserialize)]
struct RegionFixture {
    regions: Vec<AnnotatedRegion>,
}

#[derive(Debug, Deserialize)]
struct AnnotatedRegion {
    rect: Region,
}
