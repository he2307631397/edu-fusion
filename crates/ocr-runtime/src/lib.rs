//! Lightweight OCR runtime boundary.

pub mod backend;
#[cfg(feature = "franken-ocr")]
pub mod models;
pub mod types;

#[cfg(feature = "franken-ocr")]
pub use backend::{FrankenModelSource, FrankenOcrBackend, FrankenOcrConfig};
pub use backend::{NoopOcrBackend, OcrBackend, StaticFixtureOcrBackend, StaticFixtureText};
use fusion_core::{FusionError, FusionResult};
#[cfg(feature = "franken-ocr")]
pub use models::{
    pull_franken_model_to_dir, FrankenModelDeploymentConfig, FrankenModelDownloadProgress,
    FrankenModelDownloadSpec, FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig,
    FrankenModelStatus, FrankenModelVerification,
};
use std::collections::BTreeSet;
pub use types::{
    OcrError, OcrEvidence, OcrImage, OcrImageArtifact, OcrImageArtifactType, OcrOptions, OcrRegion,
    OcrRegionKind, OcrRequest, OcrTextResult, OcrTextStatus, OcrWarning,
};

#[derive(Debug, Default, Clone, Copy)]
pub struct OcrRuntime;

impl OcrRuntime {
    pub fn new() -> Self {
        Self
    }

    pub fn capability(&self) -> &'static str {
        "text-region-ocr"
    }

    pub fn validate_request(request: &OcrRequest) -> FusionResult<()> {
        if request.image.image_id.trim().is_empty() {
            return Err(FusionError::invalid_input("OCR image id must not be empty"));
        }

        if request.image.pixels.is_empty() {
            return Err(FusionError::invalid_input(
                "OCR image pixels must not be empty",
            ));
        }

        let expected = request.image.size.width as usize * request.image.size.height as usize;
        let actual = request.image.pixels.len();
        if actual != expected {
            return Err(FusionError::invalid_input(format!(
                "OCR image pixel count must be {expected}, got {actual}"
            )));
        }

        if !request.options.low_confidence_threshold.is_finite()
            || !(0.0..=1.0).contains(&request.options.low_confidence_threshold)
        {
            return Err(FusionError::invalid_input(
                "OCR low confidence threshold must be finite and between 0.0 and 1.0",
            ));
        }

        let mut region_ids = BTreeSet::new();
        for region in &request.regions {
            if region.region_id.trim().is_empty() {
                return Err(FusionError::invalid_input(
                    "OCR region id must not be empty",
                ));
            }

            if !region_ids.insert(region.region_id.as_str()) {
                return Err(FusionError::invalid_input(format!(
                    "duplicate OCR region id: {}",
                    region.region_id
                )));
            }

            if !region.rect.x.is_finite()
                || !region.rect.y.is_finite()
                || !region.rect.width.is_finite()
                || !region.rect.height.is_finite()
                || region.rect.width <= 0.0
                || region.rect.height <= 0.0
            {
                return Err(FusionError::invalid_input(format!(
                    "OCR region {} coordinates must be finite with positive width and height",
                    region.region_id
                )));
            }

            if !region.rect.fits_in(request.image.size) {
                return Err(FusionError::invalid_input(format!(
                    "OCR region {} is outside image bounds",
                    region.region_id
                )));
            }
        }

        Ok(())
    }

    pub fn recognize<B: OcrBackend>(
        &self,
        backend: &B,
        request: OcrRequest,
    ) -> FusionResult<Vec<OcrTextResult>> {
        Self::validate_request(&request)?;
        backend.recognize_text(&request)
    }
}
