use crate::{
    FrankenModelFile, FrankenModelRegistry, FrankenModelRegistryConfig, FrankenModelStatus,
    OcrEvidence, OcrImage, OcrRegion, OcrRequest, OcrTextResult, OcrTextStatus,
};
use fusion_core::{Confidence, FusionError, FusionResult};
use image::{codecs::png::PngEncoder, ColorType, ImageBuffer, ImageEncoder, Luma};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::OcrBackend;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrankenModelSource {
    ExplicitPath(PathBuf),
    Environment,
    RegistryModel { model_id: String, quant: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FrankenOcrConfig {
    pub model_source: FrankenModelSource,
    pub backend_id: String,
    pub registry: FrankenModelRegistryConfig,
}

impl FrankenOcrConfig {
    pub fn explicit_model(path: impl Into<PathBuf>) -> Self {
        Self {
            model_source: FrankenModelSource::ExplicitPath(path.into()),
            backend_id: "franken-ocr".to_string(),
            registry: FrankenModelRegistryConfig::default(),
        }
    }

    pub fn from_environment() -> FusionResult<Self> {
        let config = Self {
            model_source: FrankenModelSource::Environment,
            backend_id: "franken-ocr".to_string(),
            registry: FrankenModelRegistryConfig::default(),
        };
        config.resolve_model()?;
        Ok(config)
    }

    pub fn registry_default_model() -> Self {
        Self {
            model_source: FrankenModelSource::RegistryModel {
                model_id: "unlimited-ocr".to_string(),
                quant: "int8".to_string(),
            },
            backend_id: "franken-ocr".to_string(),
            registry: FrankenModelRegistryConfig::default(),
        }
    }

    fn environment_model_path() -> FusionResult<PathBuf> {
        std::env::var_os("FOCR_MODEL_PATH")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| FusionError::invalid_input("FOCR_MODEL_PATH is not set"))
    }

    fn resolve_model(&self) -> FusionResult<FrankenModelFile> {
        let registry = FrankenModelRegistry::new(self.registry.clone());
        match &self.model_source {
            FrankenModelSource::ExplicitPath(path) => registry.resolve_explicit_model(path),
            FrankenModelSource::Environment => {
                registry.resolve_explicit_model(Self::environment_model_path()?)
            }
            FrankenModelSource::RegistryModel { model_id, quant } => {
                resolve_model_status(registry.status(model_id, quant))
            }
        }
    }
}

fn resolve_model_status(status: FrankenModelStatus) -> FusionResult<FrankenModelFile> {
    match status {
        FrankenModelStatus::Ready(model_file) => Ok(model_file),
        FrankenModelStatus::Missing {
            model_id,
            quant,
            searched_roots,
        } => Err(FusionError::invalid_input(format!(
            "OCR model {model_id}/{quant} is missing from registry roots: {}",
            searched_roots
                .iter()
                .map(|root| root.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        ))),
        FrankenModelStatus::Invalid { path, reason } => Err(FusionError::invalid_input(format!(
            "OCR model file is invalid: {} ({reason})",
            path.display()
        ))),
    }
}

pub(crate) fn crop_region_to_png_bytes(
    image: &OcrImage,
    region: &OcrRegion,
) -> FusionResult<Vec<u8>> {
    let expected_pixels = image.size.width as usize * image.size.height as usize;
    if image.pixels.len() != expected_pixels {
        return Err(FusionError::invalid_input(format!(
            "OCR image pixel count must be {expected_pixels}, got {}",
            image.pixels.len()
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

    if region.rect.x < 0.0
        || region.rect.y < 0.0
        || region.rect.right() > image.size.width as f32
        || region.rect.bottom() > image.size.height as f32
    {
        return Err(FusionError::invalid_input(format!(
            "OCR region {} is outside image bounds",
            region.region_id
        )));
    }

    let left = region.rect.x.floor() as u32;
    let top = region.rect.y.floor() as u32;
    let right = region.rect.right().ceil() as u32;
    let bottom = region.rect.bottom().ceil() as u32;
    let width = right.saturating_sub(left);
    let height = bottom.saturating_sub(top);

    let mut cropped = Vec::with_capacity(width as usize * height as usize);
    let source_width = image.size.width as usize;
    for y in top..bottom {
        let row_start = y as usize * source_width;
        for x in left..right {
            let source_index = row_start + x as usize;
            let pixel = image.pixels.get(source_index).copied().ok_or_else(|| {
                FusionError::invalid_input(format!(
                    "OCR region {} is outside image pixel data",
                    region.region_id
                ))
            })?;
            cropped.push(pixel);
        }
    }

    let buffer: ImageBuffer<Luma<u8>, Vec<u8>> = ImageBuffer::from_vec(width, height, cropped)
        .ok_or_else(|| FusionError::invalid_input("failed to construct OCR region crop"))?;
    let mut png = Vec::new();
    PngEncoder::new(&mut png)
        .write_image(buffer.as_raw(), width, height, ColorType::L8.into())
        .map_err(|error| {
            FusionError::invalid_input(format!("failed to encode OCR crop PNG: {error}"))
        })?;
    Ok(png)
}

pub struct FrankenOcrBackend {
    config: FrankenOcrConfig,
    model_file: FrankenModelFile,
    engine: Mutex<franken_ocr::OcrEngine>,
}

impl fmt::Debug for FrankenOcrBackend {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("FrankenOcrBackend")
            .field("config", &self.config)
            .field("model_file", &self.model_file)
            .finish_non_exhaustive()
    }
}

impl FrankenOcrBackend {
    pub fn new(config: FrankenOcrConfig) -> FusionResult<Self> {
        let model_file = config.resolve_model()?;
        let engine = franken_ocr::OcrEngine::new().map_err(|error| {
            FusionError::invalid_input(format!("franken OCR engine construction failed: {error}"))
        })?;
        Ok(Self {
            config,
            model_file,
            engine: Mutex::new(engine),
        })
    }

    pub fn config(&self) -> &FrankenOcrConfig {
        &self.config
    }

    pub fn model_file(&self) -> &FrankenModelFile {
        &self.model_file
    }

    pub fn resolved_model_path(&self) -> &Path {
        &self.model_file.path
    }
}

impl OcrBackend for FrankenOcrBackend {
    fn backend_id(&self) -> &str {
        &self.config.backend_id
    }

    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        request
            .regions
            .iter()
            .map(|region| self.recognize_region(request, region))
            .collect()
    }
}

impl FrankenOcrBackend {
    fn recognize_region(
        &self,
        request: &OcrRequest,
        region: &OcrRegion,
    ) -> FusionResult<OcrTextResult> {
        let png = crop_region_to_png_bytes(&request.image, region)?;
        let dynamic_image = image::load_from_memory(&png).map_err(|error| {
            FusionError::invalid_input(format!(
                "failed to decode OCR region {} PNG: {error}",
                region.region_id
            ))
        })?;
        let text = self.recognize_dynamic(dynamic_image)?.trim().to_string();
        let status = if text.is_empty() {
            OcrTextStatus::Blank
        } else {
            OcrTextStatus::Recognized
        };
        let confidence = if text.is_empty() { 0.0 } else { 1.0 };

        Ok(OcrTextResult {
            region_id: region.region_id.clone(),
            text,
            confidence: Confidence::clamp(confidence),
            backend: self.backend_id().to_string(),
            evidence: OcrEvidence {
                region: region.rect,
                source_image: request.source_image.clone(),
            },
            warnings: Vec::new(),
            status,
        })
    }

    fn recognize_dynamic(&self, image: image::DynamicImage) -> FusionResult<String> {
        let engine = self
            .engine
            .lock()
            .map_err(|_| FusionError::recognition_failed("franken OCR engine mutex poisoned"))?;
        engine
            .recognize_dynamic_with_model(self.resolved_model_path(), image)
            .map_err(|error| {
                FusionError::recognition_failed(format!(
                    "franken OCR recognition failed for model {}: {error}",
                    self.resolved_model_path().display()
                ))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::crop_region_to_png_bytes;
    use crate::{OcrImage, OcrOptions, OcrRegion, OcrRegionKind, OcrRequest, OcrRuntime};
    use fusion_core::{ImageSize, Region};
    use std::collections::BTreeMap;

    fn image_4x3() -> OcrImage {
        OcrImage {
            image_id: "distinct-4x3".to_string(),
            size: ImageSize::new(4, 3).expect("image size"),
            pixels: vec![
                0, 1, 2, 3, // y=0
                10, 11, 12, 13, // y=1
                20, 21, 22, 23, // y=2
            ],
        }
    }

    fn region(rect: Region) -> OcrRegion {
        OcrRegion {
            region_id: "target".to_string(),
            label: "Target".to_string(),
            kind: OcrRegionKind::Other,
            rect,
            expected_language: None,
            metadata: BTreeMap::new(),
        }
    }

    fn decode_grayscale_png(bytes: &[u8]) -> (u32, u32, Vec<u8>) {
        let decoded = image::load_from_memory(bytes)
            .expect("adapter should emit a decodable PNG")
            .to_luma8();
        let (width, height) = decoded.dimensions();
        (width, height, decoded.into_raw())
    }

    #[test]
    fn crops_integral_region_to_grayscale_png_bytes() {
        let image = image_4x3();
        let region = region(Region::new(1.0, 1.0, 2.0, 1.0).expect("region"));

        let png = crop_region_to_png_bytes(&image, &region).expect("crop png");

        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"));
        assert_eq!(decode_grayscale_png(&png), (2, 1, vec![11, 12]));
    }

    #[test]
    fn rounds_fractional_region_outward_after_runtime_validation_accepts_it() {
        let image = image_4x3();
        let region = region(Region::new(0.25, 0.25, 2.5, 1.5).expect("region"));
        let request = OcrRequest {
            image: image.clone(),
            regions: vec![region.clone()],
            options: OcrOptions::default(),
            source_image: None,
        };
        OcrRuntime::validate_request(&request).expect("fractional region fits in source image");

        let png = crop_region_to_png_bytes(&image, &region).expect("crop png");

        assert_eq!(
            decode_grayscale_png(&png),
            (
                3,
                2,
                vec![
                    0, 1, 2, // y=0, x=0..=2
                    10, 11, 12, // y=1, x=0..=2
                ],
            )
        );
    }

    #[test]
    fn rejects_negative_region_coordinates_when_helper_is_called_directly() {
        let image = image_4x3();
        let region = region(Region {
            x: -0.25,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        });

        let error = crop_region_to_png_bytes(&image, &region)
            .expect_err("negative direct helper coordinates must fail closed");

        assert!(
            error.to_string().contains("outside image bounds"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_right_or_bottom_overflow_when_helper_is_called_directly() {
        let image = image_4x3();
        let region = region(Region {
            x: 3.5,
            y: 2.5,
            width: 1.0,
            height: 1.0,
        });

        let error = crop_region_to_png_bytes(&image, &region)
            .expect_err("overflowing direct helper coordinates must fail closed");

        assert!(
            error.to_string().contains("outside image bounds"),
            "unexpected error: {error}"
        );
    }

    #[test]
    fn rejects_mismatched_pixel_data_length_before_cropping() {
        let mut image = image_4x3();
        image.pixels.pop();
        let region = region(Region::new(1.0, 1.0, 1.0, 1.0).expect("region"));

        let error = crop_region_to_png_bytes(&image, &region)
            .expect_err("malformed image pixel data must fail closed");

        assert!(
            error.to_string().contains("pixel count"),
            "unexpected error: {error}"
        );
    }
}
