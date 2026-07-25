use crate::{OcrRequest, OcrTextResult};
use fusion_core::FusionResult;

pub trait OcrBackend {
    fn backend_id(&self) -> &'static str;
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
    fn backend_id(&self) -> &'static str {
        "noop"
    }

    fn recognize_text(&self, _request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(Vec::new())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StaticFixtureText {
    pub region_id: String,
    pub text: String,
}

#[derive(Debug, Default, Clone)]
pub struct StaticFixtureOcrBackend {
    fixtures: Vec<StaticFixtureText>,
}

impl StaticFixtureOcrBackend {
    pub fn new(fixtures: Vec<StaticFixtureText>) -> Self {
        Self { fixtures }
    }

    pub fn fixtures(&self) -> &[StaticFixtureText] {
        &self.fixtures
    }
}

impl OcrBackend for StaticFixtureOcrBackend {
    fn backend_id(&self) -> &'static str {
        "static-fixture"
    }

    fn recognize_text(&self, _request: &OcrRequest) -> FusionResult<Vec<OcrTextResult>> {
        Ok(Vec::new())
    }
}
