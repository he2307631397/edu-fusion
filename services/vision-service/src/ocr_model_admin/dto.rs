use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum OcrModelDownloadJobStatus {
    Running,
    Succeeded,
    Failed,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OcrModelDownloadProgressResponse {
    pub phase: String,
    pub message: String,
    pub downloaded_bytes: Option<u64>,
    pub total_bytes: Option<u64>,
    pub percent: Option<u8>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OcrModelDownloadJob {
    pub job_id: String,
    pub model: String,
    pub quant: String,
    pub status: OcrModelDownloadJobStatus,
    pub progress: Option<OcrModelDownloadProgressResponse>,
    pub error: Option<String>,
    pub restart_required: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct OcrModelAdminStatusResponse {
    pub enabled: bool,
    pub active_job: Option<OcrModelDownloadJob>,
    pub restart_required: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StartOcrModelDownloadRequest {
    pub model: Option<String>,
    pub quant: Option<String>,
}
