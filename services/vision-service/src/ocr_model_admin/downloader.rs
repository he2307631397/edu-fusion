use std::path::PathBuf;

use super::dto::OcrModelDownloadProgressResponse;

#[cfg(feature = "franken-ocr")]
pub fn pull_franken_model(
    model: &str,
    quant: &str,
    store_dir: PathBuf,
    mut progress: impl FnMut(OcrModelDownloadProgressResponse),
) -> Result<(), String> {
    ocr_runtime::pull_franken_model_to_dir(
        ocr_runtime::FrankenModelDownloadSpec {
            model: Some(model.to_string()),
            quant: quant.to_string(),
            store_dir,
        },
        |event| progress(progress_from_franken(event)),
    )
    .map(|_| ())
    .map_err(|error| error.to_string())
}

#[cfg(not(feature = "franken-ocr"))]
pub fn pull_franken_model(
    _model: &str,
    _quant: &str,
    _store_dir: PathBuf,
    _progress: impl FnMut(OcrModelDownloadProgressResponse),
) -> Result<(), String> {
    Err("franken-ocr feature is disabled".to_string())
}

#[cfg(feature = "franken-ocr")]
fn progress_from_franken(
    event: ocr_runtime::FrankenModelDownloadProgress,
) -> OcrModelDownloadProgressResponse {
    let percent = match (event.downloaded_bytes, event.total_bytes) {
        (Some(done), Some(total)) if total > 0 => Some(((done.saturating_mul(100)) / total) as u8),
        _ => None,
    };
    OcrModelDownloadProgressResponse {
        phase: format!("{:?}", event.phase).to_ascii_lowercase(),
        message: event.message,
        downloaded_bytes: event.downloaded_bytes,
        total_bytes: event.total_bytes,
        percent,
    }
}
