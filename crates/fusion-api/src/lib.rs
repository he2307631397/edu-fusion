//! API model boundary for EduFusion services.

pub mod answer_sheet;

/// Stable public API versions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

/// Minimal task status shared by API responses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    NeedsReview,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn api_version_starts_at_v1() {
        assert_eq!(ApiVersion::V1.as_str(), "v1");
    }
}
