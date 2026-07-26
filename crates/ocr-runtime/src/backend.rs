use crate::{OcrEvidence, OcrRequest, OcrTextResult, OcrTextStatus, OcrWarning};
use fusion_core::{Confidence, FusionError, FusionResult};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(feature = "franken-ocr")]
#[path = "backend/franken.rs"]
mod franken;

#[cfg(feature = "franken-ocr")]
pub use franken::{FrankenModelSource, FrankenOcrBackend, FrankenOcrConfig};

pub trait OcrBackend {
    fn backend_id(&self) -> &str;
    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct NoopOcrBackend;

impl NoopOcrBackend {
    pub fn new() -> Self {
        Self
    }
}

impl OcrBackend for NoopOcrBackend {
    fn backend_id(&self) -> &str {
        "noop"
    }

    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(request
            .regions
            .iter()
            .map(|region| OcrTextResult {
                region_id: region.region_id.clone(),
                text: String::new(),
                confidence: Confidence::clamp(0.0),
                backend: self.backend_id().to_string(),
                evidence: OcrEvidence {
                    region: region.rect,
                    source_image: request.source_image.clone(),
                },
                warnings: vec![OcrWarning::NoBackendConfigured {
                    region_id: region.region_id.clone(),
                }],
                status: OcrTextStatus::BackendUnavailable,
            })
            .collect())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticFixtureText {
    pub region_id: String,
    pub text: String,
    pub confidence: Confidence,
}

#[derive(Debug, Default, Clone)]
pub struct StaticFixtureOcrBackend {
    texts: BTreeMap<String, StaticFixtureText>,
}

impl StaticFixtureOcrBackend {
    pub fn new(texts: Vec<StaticFixtureText>) -> FusionResult<Self> {
        let mut seen = BTreeSet::new();
        let mut by_region = BTreeMap::new();

        for text in texts {
            if text.region_id.trim().is_empty() {
                return Err(FusionError::invalid_input(
                    "static OCR fixture region id must not be empty",
                ));
            }

            if !seen.insert(text.region_id.clone()) {
                return Err(FusionError::invalid_input(format!(
                    "duplicate static OCR fixture region id: {}",
                    text.region_id
                )));
            }

            by_region.insert(text.region_id.clone(), text);
        }

        Ok(Self { texts: by_region })
    }

    pub fn fixtures(&self) -> impl Iterator<Item = &StaticFixtureText> {
        self.texts.values()
    }
}

impl OcrBackend for StaticFixtureOcrBackend {
    fn backend_id(&self) -> &str {
        "static-fixture"
    }

    fn recognize_text(&self, request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(request
            .regions
            .iter()
            .map(|region| match self.texts.get(&region.region_id) {
                Some(text) => {
                    let mut warnings = Vec::new();
                    let status = if text.text.is_empty() {
                        OcrTextStatus::Blank
                    } else if text.confidence.value() < request.options.low_confidence_threshold {
                        warnings.push(OcrWarning::LowConfidence {
                            region_id: region.region_id.clone(),
                            confidence: text.confidence,
                            threshold: request.options.low_confidence_threshold,
                        });
                        OcrTextStatus::LowConfidence
                    } else {
                        OcrTextStatus::Recognized
                    };

                    OcrTextResult {
                        region_id: region.region_id.clone(),
                        text: text.text.clone(),
                        confidence: text.confidence,
                        backend: self.backend_id().to_string(),
                        evidence: OcrEvidence {
                            region: region.rect,
                            source_image: request.source_image.clone(),
                        },
                        warnings,
                        status,
                    }
                }
                None => OcrTextResult {
                    region_id: region.region_id.clone(),
                    text: String::new(),
                    confidence: Confidence::clamp(0.0),
                    backend: self.backend_id().to_string(),
                    evidence: OcrEvidence {
                        region: region.rect,
                        source_image: request.source_image.clone(),
                    },
                    warnings: vec![OcrWarning::NoFixtureText {
                        region_id: region.region_id.clone(),
                    }],
                    status: OcrTextStatus::Blank,
                },
            })
            .collect())
    }
}
