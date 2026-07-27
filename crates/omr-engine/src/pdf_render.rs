use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, ImageSize};
use pdfium_bundled::pdfium_render::prelude::*;
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PdfRenderOptions {
    pub page_number: u16,
    pub dpi: u16,
}

impl Default for PdfRenderOptions {
    fn default() -> Self {
        Self {
            page_number: 1,
            dpi: 200,
        }
    }
}

impl PdfRenderOptions {
    pub fn validate(self) -> FusionResult<Self> {
        if self.page_number == 0 {
            return Err(FusionError::invalid_input(
                "PDF page_number must be 1-based and greater than zero",
            ));
        }
        if self.dpi == 0 {
            return Err(FusionError::invalid_input(
                "PDF render dpi must be greater than zero",
            ));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PdfRenderMetadata {
    pub page_number: u16,
    pub page_count: u16,
    pub dpi: u16,
    pub rendered_size: ImageSize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PdfRenderedPage {
    pub image: GrayImageBuffer,
    pub metadata: PdfRenderMetadata,
}

pub fn render_pdf_page_file(
    path: impl AsRef<Path>,
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    let options = options.validate()?;
    let path = path.as_ref();
    let bytes = std::fs::read(path).map_err(|error| {
        FusionError::invalid_input(format!(
            "PDF file {} could not be read: {error}",
            path.display()
        ))
    })?;

    render_pdf_page_bytes(&bytes, options)
}

pub fn render_pdf_page_bytes(
    bytes: &[u8],
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    let options = options.validate()?;
    if !bytes.starts_with(b"%PDF-") {
        return Err(FusionError::image_decode(
            "PDF bytes could not be loaded: missing PDF header",
        ));
    }

    let pdfium = pdfium()?;

    let document = pdfium
        .load_pdf_from_byte_slice(bytes, None)
        .map_err(|error| {
            FusionError::image_decode(format!("PDF bytes could not be loaded: {error}"))
        })?;
    let page_count = document.pages().len();
    let page_count_metadata = u16::try_from(page_count).map_err(|_| {
        FusionError::image_decode(format!(
            "PDF page count {page_count} exceeds supported metadata range"
        ))
    })?;
    let page_index = i32::from(options.page_number) - 1;
    if page_index >= page_count {
        return Err(FusionError::invalid_input(format!(
            "PDF page_number {} is out of range for document with {} pages",
            options.page_number, page_count
        )));
    }

    let page = document.pages().get(page_index).map_err(|error| {
        FusionError::image_decode(format!(
            "PDF page {} could not be loaded: {error}",
            options.page_number
        ))
    })?;
    let target_width = points_to_pixels(page.width().value, options.dpi)?;
    let target_height = points_to_pixels(page.height().value, options.dpi)?;
    let render_config = PdfRenderConfig::new()
        .set_target_width(target_width)
        .set_target_height(target_height);
    let dynamic = page
        .render_with_config(&render_config)
        .map_err(|error| {
            FusionError::image_decode(format!(
                "PDF page {} could not be rendered: {error}",
                options.page_number
            ))
        })?
        .as_image()
        .map_err(|error| {
            FusionError::image_decode(format!(
                "PDF page {} bitmap could not be converted to image: {error}",
                options.page_number
            ))
        })?;
    let gray = dynamic.to_luma8();
    let size = ImageSize::new(gray.width(), gray.height())?;
    let image = GrayImageBuffer::new(size, gray.into_raw())?;

    Ok(PdfRenderedPage {
        image,
        metadata: PdfRenderMetadata {
            page_number: options.page_number,
            page_count: page_count_metadata,
            dpi: options.dpi,
            rendered_size: size,
        },
    })
}

fn pdfium() -> FusionResult<Pdfium> {
    static PDFIUM_INIT: OnceLock<Result<(), String>> = OnceLock::new();

    match PDFIUM_INIT.get_or_init(|| match pdfium_bundled::bind_pdfium_silent() {
        Ok(_) => Ok(()),
        Err(pdfium_bundled::Error::Bind { reason, .. })
            if reason.contains("PdfiumLibraryBindingsAlreadyInitialized") =>
        {
            Ok(())
        }
        Err(error) => Err(error.to_string()),
    }) {
        Ok(()) => Ok(Pdfium::default()),
        Err(error) => Err(FusionError::unsupported(format!(
            "PDFium backend could not be initialized: {error}"
        ))),
    }
}

fn points_to_pixels(points: f32, dpi: u16) -> FusionResult<i32> {
    if !points.is_finite() || points <= 0.0 {
        return Err(FusionError::image_decode(
            "PDF page dimensions must be finite and greater than zero",
        ));
    }
    let pixels = (points * dpi as f32 / 72.0).round();
    if pixels < 1.0 || pixels > i32::MAX as f32 {
        return Err(FusionError::image_decode(
            "PDF page dimensions produced an invalid pixel size",
        ));
    }
    Ok(pixels as i32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use fusion_core::FusionErrorKind;

    #[test]
    fn render_options_reject_zero_page_number() {
        let error = PdfRenderOptions {
            page_number: 0,
            dpi: 200,
        }
        .validate()
        .expect_err("zero page is invalid");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error.message().contains("page_number"));
    }

    #[test]
    fn render_options_reject_zero_dpi() {
        let error = PdfRenderOptions {
            page_number: 1,
            dpi: 0,
        }
        .validate()
        .expect_err("zero dpi is invalid");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error.message().contains("dpi"));
    }

    #[test]
    fn render_pdf_page_file_reports_unreadable_file() {
        let mut path = std::env::temp_dir();
        path.push(format!(
            "edufusion-missing-pdf-{}-{}.pdf",
            std::process::id(),
            "phase16"
        ));

        let error = render_pdf_page_file(&path, PdfRenderOptions::default())
            .expect_err("missing PDF must fail");

        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
        assert!(error.message().contains("could not be read"));
    }

    #[test]
    fn render_pdf_page_bytes_rejects_invalid_pdf_bytes() {
        let error = render_pdf_page_bytes(b"not a pdf", PdfRenderOptions::default())
            .expect_err("invalid PDF bytes must fail");

        assert_eq!(error.kind(), &FusionErrorKind::ImageDecode);
        assert!(error.message().contains("PDF bytes could not be loaded"));
    }

    #[test]
    fn render_pdf_page_bytes_rejects_empty_pdf_bytes() {
        let error = render_pdf_page_bytes(b"", PdfRenderOptions::default())
            .expect_err("empty PDF bytes must fail");

        assert_eq!(error.kind(), &FusionErrorKind::ImageDecode);
        assert!(error.message().contains("PDF bytes could not be loaded"));
    }

    #[test]
    fn pdfium_handle_can_be_reused_after_initialization() {
        if !pdfium_bundled::is_pdfium_cached() {
            return;
        }

        pdfium().expect("first PDFium handle");
        pdfium().expect("second PDFium handle reuses initialized bindings");
    }

    #[test]
    fn points_to_pixels_converts_pdf_points_to_dpi_pixels() {
        assert_eq!(points_to_pixels(72.0, 200).expect("pixels"), 200);
        assert_eq!(points_to_pixels(36.0, 200).expect("pixels"), 100);
    }

    #[test]
    fn points_to_pixels_rejects_non_positive_dimensions() {
        let error = points_to_pixels(0.0, 200).expect_err("zero points invalid");

        assert_eq!(error.kind(), &FusionErrorKind::ImageDecode);
        assert!(error.message().contains("dimensions"));
    }
}
