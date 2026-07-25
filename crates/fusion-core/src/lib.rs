//! Shared primitives for EduFusion crates.

use std::fmt;

/// A confidence score normalized to the inclusive range `[0.0, 1.0]`.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Confidence(f32);

impl Confidence {
    /// Creates a confidence score when `value` is between 0.0 and 1.0.
    pub fn new(value: f32) -> FusionResult<Self> {
        if (0.0..=1.0).contains(&value) {
            Ok(Self(value))
        } else {
            Err(FusionError::invalid_input(
                "confidence must be between 0.0 and 1.0",
            ))
        }
    }

    /// Returns the normalized score.
    pub fn value(self) -> f32 {
        self.0
    }
}

/// Rectangle region in source image or rendered page coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

impl Region {
    /// Creates a non-empty rectangular region.
    pub fn new(x: u32, y: u32, width: u32, height: u32) -> FusionResult<Self> {
        if width == 0 || height == 0 {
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
}

/// Evidence that links a recognition result back to its source.
#[derive(Debug, Clone, PartialEq)]
pub struct Evidence {
    pub page: u32,
    pub region: Region,
    pub confidence: Confidence,
    pub evidence_type: EvidenceType,
}

/// Kind of source evidence attached to a result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvidenceType {
    RegionOfInterest,
    Text,
    ImageCrop,
    ModelReason,
}

/// Shared EduFusion error.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FusionError {
    kind: FusionErrorKind,
    message: String,
}

impl FusionError {
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self {
            kind: FusionErrorKind::InvalidInput,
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
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FusionErrorKind {
    InvalidInput,
    TemplateMismatch,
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
        let error = Region::new(0, 0, 0, 10).expect_err("zero width is invalid");
        assert_eq!(error.kind(), &FusionErrorKind::InvalidInput);
    }
}
