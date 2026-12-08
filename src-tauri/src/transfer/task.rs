use crate::error::AppError;
use async_trait::async_trait;
use serde::Serialize;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskKind {
    Upload,
    Download,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskStatus {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferTask {
    pub id: String,
    pub kind: TaskKind,
    pub file_name: String,
    pub source: String,
    pub destination: String,
    pub status: TaskStatus,
    pub transferred_bytes: u64,
    pub total_bytes: Option<u64>,
    pub attempt: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connection_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speed_bytes_per_sec: Option<u64>,
}

pub trait TransferReporter: Send + Sync {
    fn set_total(&self, total: u64);
    fn progress(&self, transferred: u64);
}

#[async_trait]
pub trait TransferJob: Send + Sync {
    async fn preflight(&self) -> Result<(), AppError>;
    async fn run(
        &self,
        cancel: CancellationToken,
        reporter: Arc<dyn TransferReporter>,
    ) -> Result<(), AppError>;
}

#[derive(Clone)]
pub struct TransferSpec {
    pub kind: TaskKind,
    pub file_name: String,
    pub source: String,
    pub destination: String,
    pub total_bytes: Option<u64>,
    pub connection_id: Option<String>,
    pub job: Arc<dyn TransferJob>,
}
