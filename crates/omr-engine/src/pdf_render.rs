use crate::image_buffer::GrayImageBuffer;
use fusion_core::{FusionError, FusionResult, ImageSize};
use serde::{Deserialize, Serialize};
use std::path::Path;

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
    _bytes: &[u8],
    options: PdfRenderOptions,
) -> FusionResult<PdfRenderedPage> {
    options.validate()?;
    Err(FusionError::unsupported(
        "PDF rendering is not implemented yet",
    ))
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
}
