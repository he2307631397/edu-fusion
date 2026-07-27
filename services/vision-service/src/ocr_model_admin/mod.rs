pub mod dto;
pub mod handlers;

mod downloader;
mod error;
mod service;

pub use dto::{
    OcrModelAdminStatusResponse, OcrModelDownloadJob, OcrModelDownloadJobStatus,
    OcrModelDownloadProgressResponse, StartOcrModelDownloadRequest,
};
pub use error::OcrModelAdminError;
pub use service::OcrModelAdminState;

pub const ADMIN_OCR_MODEL_PATH: &str = "/admin/ocr-model";
pub const ADMIN_OCR_MODEL_DOWNLOAD_PATH: &str = "/admin/ocr-model:download";
pub const ADMIN_OCR_MODEL_DOWNLOAD_JOB_PATH: &str = "/admin/ocr-model/jobs/:job_id";
