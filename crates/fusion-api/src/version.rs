use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ApiVersion {
    V1,
}

impl ApiVersion {
    /// Returns the path segment used by HTTP APIs.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::V1 => "v1",
        }
    }
}

pub const RECOGNIZE_ANSWER_SHEET_PATH: &str = "/v1/answer-sheets:recognize";
