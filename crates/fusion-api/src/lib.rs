//! API model boundary for EduFusion services.

pub mod answer_sheet;
pub mod error;
#[cfg(feature = "service")]
pub mod service;
pub mod version;

pub use version::ApiVersion;

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    NeedsReview,
}
