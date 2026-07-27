use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use crate::config::OcrModelDownloadConfig;

use super::downloader::pull_franken_model;
use super::dto::{
    OcrModelAdminStatusResponse, OcrModelDownloadJob, OcrModelDownloadJobStatus,
    OcrModelDownloadProgressResponse, StartOcrModelDownloadRequest,
};
use super::error::OcrModelAdminError;

#[derive(Debug, Clone)]
pub struct OcrModelAdminState {
    inner: Arc<Mutex<OcrModelAdminInner>>,
}

#[derive(Debug)]
struct OcrModelAdminInner {
    config: OcrModelDownloadConfig,
    active_job: Option<OcrModelDownloadJob>,
    restart_required: bool,
}

impl OcrModelAdminState {
    pub fn new(config: OcrModelDownloadConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(OcrModelAdminInner {
                config,
                active_job: None,
                restart_required: false,
            })),
        }
    }

    pub fn status(&self) -> OcrModelAdminStatusResponse {
        let inner = self.inner.lock().expect("ocr model admin lock poisoned");
        OcrModelAdminStatusResponse {
            enabled: inner.config.enabled,
            active_job: inner.active_job.clone(),
            restart_required: inner.restart_required,
        }
    }

    pub fn start_download(
        &self,
        request: StartOcrModelDownloadRequest,
    ) -> Result<OcrModelDownloadJob, OcrModelAdminError> {
        let (job, model, quant, store_dir) = self.begin_download(request)?;

        tracing::info!(
            job_id = %job.job_id,
            model = %model,
            quant = %quant,
            "starting OCR model download job"
        );
        self.spawn_download(job.job_id.clone(), model, quant, store_dir);
        Ok(job)
    }

    fn begin_download(
        &self,
        request: StartOcrModelDownloadRequest,
    ) -> Result<(OcrModelDownloadJob, String, String, PathBuf), OcrModelAdminError> {
        let mut inner = self.inner.lock().expect("ocr model admin lock poisoned");
        if !inner.config.enabled {
            return Err(OcrModelAdminError::Disabled);
        }
        let store_dir = inner
            .config
            .store_dir
            .clone()
            .ok_or(OcrModelAdminError::MissingStoreDir)?;
        if inner
            .active_job
            .as_ref()
            .is_some_and(|job| job.status == OcrModelDownloadJobStatus::Running)
        {
            return Err(OcrModelAdminError::Conflict);
        }
        let model = request.model.unwrap_or_else(|| "unlimited-ocr".to_string());
        let quant = request.quant.unwrap_or_else(|| "int8".to_string());
        let job = OcrModelDownloadJob {
            job_id: next_job_id(),
            model: model.clone(),
            quant: quant.clone(),
            status: OcrModelDownloadJobStatus::Running,
            progress: Some(OcrModelDownloadProgressResponse {
                phase: "queued".to_string(),
                message: "download queued".to_string(),
                downloaded_bytes: Some(0),
                total_bytes: None,
                percent: None,
            }),
            error: None,
            restart_required: false,
        };
        inner.active_job = Some(job.clone());
        Ok((job, model, quant, store_dir))
    }

    pub fn job(&self, job_id: &str) -> Result<OcrModelDownloadJob, OcrModelAdminError> {
        let inner = self.inner.lock().expect("ocr model admin lock poisoned");
        inner
            .active_job
            .as_ref()
            .filter(|job| job.job_id == job_id)
            .cloned()
            .ok_or(OcrModelAdminError::NotFound)
    }

    fn spawn_download(&self, job_id: String, model: String, quant: String, store_dir: PathBuf) {
        let state = self.clone();
        tokio::task::spawn_blocking(move || {
            let result = pull_franken_model(&model, &quant, store_dir, |progress| {
                state.update_progress(&job_id, progress);
            });
            state.finish_job(&job_id, result.map_err(|error| error.to_string()));
        });
    }

    fn update_progress(&self, job_id: &str, progress: OcrModelDownloadProgressResponse) {
        tracing::info!(
            job_id = %job_id,
            phase = %progress.phase,
            downloaded_bytes = progress.downloaded_bytes,
            total_bytes = progress.total_bytes,
            percent = progress.percent,
            message = %progress.message,
            "OCR model download progress"
        );
        let mut inner = self.inner.lock().expect("ocr model admin lock poisoned");
        if let Some(job) = inner.active_job.as_mut().filter(|job| job.job_id == job_id) {
            job.progress = Some(progress);
        }
    }

    fn finish_job(&self, job_id: &str, result: Result<(), String>) {
        let mut inner = self.inner.lock().expect("ocr model admin lock poisoned");
        if let Some(job) = inner.active_job.as_mut().filter(|job| job.job_id == job_id) {
            match result {
                Ok(()) => {
                    job.status = OcrModelDownloadJobStatus::Succeeded;
                    job.restart_required = true;
                    inner.restart_required = true;
                    tracing::info!(
                        job_id = %job_id,
                        "OCR model download job succeeded, restart required"
                    );
                }
                Err(error) => {
                    tracing::warn!(
                        job_id = %job_id,
                        error = %error,
                        "OCR model download job failed"
                    );
                    job.status = OcrModelDownloadJobStatus::Failed;
                    job.error = Some(error);
                }
            }
        }
    }

    #[cfg(test)]
    fn start_download_for_test(
        &self,
        request: StartOcrModelDownloadRequest,
        result: Result<(), String>,
    ) -> Result<OcrModelDownloadJob, OcrModelAdminError> {
        let (job, _model, _quant, _store_dir) = self.begin_download(request)?;
        self.finish_job(&job.job_id, result);
        self.job(&job.job_id)
    }
}

fn next_job_id() -> String {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    format!(
        "ocr-model-download-{}",
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_is_disabled_by_default() {
        let state = OcrModelAdminState::new(OcrModelDownloadConfig::default());

        assert_eq!(
            state.status(),
            OcrModelAdminStatusResponse {
                enabled: false,
                active_job: None,
                restart_required: false,
            }
        );
    }

    #[test]
    fn successful_download_marks_job_and_status_restart_required() {
        let state = OcrModelAdminState::new(OcrModelDownloadConfig {
            enabled: true,
            store_dir: Some(PathBuf::from("models")),
        });
        let request = StartOcrModelDownloadRequest {
            model: Some("unlimited-ocr".to_string()),
            quant: Some("int8".to_string()),
        };

        let job = state.start_download_for_test(request, Ok(())).unwrap();

        let stored_job = state.job(&job.job_id).unwrap();
        assert_eq!(stored_job.status, OcrModelDownloadJobStatus::Succeeded);
        assert!(stored_job.restart_required);
        assert!(state.status().restart_required);
    }
}
