//! Shared primitives for EduFusion crates.

use serde::{Deserialize, Serialize};
use std::fmt;

/// A confidence score normalized to the inclusive range `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Confidence(f32);

impl Confidence {
    /// Creates a confidence score when `value` is finite and between 0.0 and 1.0.
    pub fn new(value: f32) -> FusionResult<Self> {
        if value.is_finite() && (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(FusionError::invalid_input(
                "confidence must be finite and between 0.0 and 1.0",
            ))
        }
    }

    /// Clamps any numeric confidence-like score into the valid range.
    pub fn clamp(value: f32) -> Self {
        Self(value.clamp(0.0, 1.0))
    }

    /// Returns the normalized score.
    pub fn value(self) -> f32 {
        self.0
    }
}

/// Pixel dimensions for an image or rendered answer-sheet page.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ImageSize {
    pub width: u32,
    pub height: u32,
}

impl ImageSize {
    pub fn new(width: u32, height: u32) -> FusionResult<Self> {
        if width == 0 || height == 0 {
            return Err(FusionError::invalid_input(
                "image width and height must be greater than zero",
            ));
        }
        Ok(Self { width, height })
    }
}

/// Floating-point coordinate used for template and transformed image geometry.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn new(x: f32, y: f32) -> FusionResult<Self> {
        if !x.is_finite() || !y.is_finite() {
            return Err(FusionError::invalid_input(
                "point coordinates must be finite",
            ));
        }
        Ok(Self { x, y })
    }
}

/// Rectangle region in source image or rendered page coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Region {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Region {
    /// Creates a non-empty rectangular region.
    pub fn new(x: f32, y: f32, width: f32, height: f32) -> FusionResult<Self> {
        if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
            return Err(FusionError::invalid_input(
                "region coordinates must be finite",
            ));
        }
        if width <= 0.0 || height <= 0.0 {
            return Err(FusionError::invalid_input(
                "region width and height must be greater than zero",
            ));
        }

        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    pub fn fits_in(self, size: ImageSize) -> bool {
        self.x >= 0.0
            && self.y >= 0.0
            && self.right() <= size.width as f32
            && self.bottom() <= size.height as f32
    }
}

/// Reference to an image-like artifact managed by an upper layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImageArtifact {
    pub artifact_ref: String,
    pub artifact_type: ImageArtifactType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ImageArtifactType {
    Source,
    Normalized,
    MarkedReview,
    Debug,
}

/// Evidence that links a recognition result back to its source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Evidence {
    pub page: u32,
    pub region: Region,
    pub confidence: Confidence,
    pub evidence_type: EvidenceType,
    pub metrics: Vec<EvidenceMetric>,
}

/// Kind of source evidence attached to a result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EvidenceType {
    BubbleRoi,
    MarkerMatch,
    PageContour,
    ReviewImage,
    RegionOfInterest,
    Text,
    ImageCrop,
    ModelReason,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvidenceMetric {
    pub name: String,
    pub value: f32,
}

/// Shared EduFusion error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FusionError {
    kind: FusionErrorKind,
    message: String,
}

impl FusionError {
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::InvalidInput, message)
    }

    pub fn template_invalid(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::TemplateInvalid, message)
    }

    pub fn template_mismatch(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::TemplateMismatch, message)
    }

    pub fn image_decode(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::ImageDecode, message)
    }

    pub fn marker_not_found(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::MarkerNotFound, message)
    }

    pub fn recognition_failed(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::RecognitionFailed, message)
    }

    pub fn unsupported(message: impl Into<String>) -> Self {
        Self::new(FusionErrorKind::Unsupported, message)
    }

    fn new(kind: FusionErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    pub fn kind(&self) -> &FusionErrorKind {
        &self.kind
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

impl fmt::Display for FusionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:?}: {}", self.kind, self.message)
    }
}

impl std::error::Error for FusionError {}

/// High-level error categories shared by all crates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FusionErrorKind {
    InvalidInput,
    TemplateInvalid,
    TemplateMismatch,
    ImageDecode,
    MarkerNotFound,
    RecognitionFailed,
    Unsupported,
    BackendFailure,
    LowConfidence,
}

/// Result alias used across EduFusion crates.
pub type FusionResult<T> = Result<T, FusionError>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confidence_accepts_values_between_zero_and_one() {
        let confidence = Confidence::new(0.95).expect("valid confidence");
        assert_eq!(confidence.value(), 0.95);
    }

    #[test]
    fn region_rejects_empty_dimensions() {
        let error = Region::new(0.0, 0.0, 0.0, 10.0).expect_err("zero width is invalid");
        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    }

    #[test]
    fn confidence_rejects_nan() {
        let error = Confidence::new(f32::NAN).expect_err("nan is invalid");
        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    }

    #[test]
    fn image_size_rejects_empty_dimensions() {
        let error = ImageSize::new(0, 100).expect_err("zero width is invalid");
        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    }

    #[test]
    fn floating_region_checks_image_bounds() {
        let region = Region::new(20.5, 10.0, 20.0, 30.0).expect("valid region");
        let size = ImageSize::new(40, 40).expect("valid size");
        assert!(!region.fits_in(size));
    }
}
