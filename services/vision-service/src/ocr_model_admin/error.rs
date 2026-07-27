#[derive(Debug, thiserror::Error)]
pub enum OcrModelAdminError {
    #[error("OCR model download administration is disabled")]
    Disabled,
    #[error("OCR model download store_dir is not configured")]
    MissingStoreDir,
    #[error("an OCR model download job is already running")]
    Conflict,
    #[error("OCR model download job not found")]
    NotFound,
}
