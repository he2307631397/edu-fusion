//! SDK entrypoint for EduFusion clients.

pub mod answer_sheet;

/// Minimal SDK client configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EduFusionClient {
    endpoint: String,
}

impl EduFusionClient {
    /// Creates a client pointing at an EduFusion API endpoint.
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
        }
    }

    /// Returns the configured API endpoint.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sdk_client_keeps_endpoint() {
        let client = EduFusionClient::new("http://localhost:8080");
        assert_eq!(client.endpoint(), "http://localhost:8080");
    }
}
