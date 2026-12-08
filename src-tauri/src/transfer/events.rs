use super::task::TransferTask;
use tauri::{AppHandle, Emitter};

pub trait TransferEventSink: Send + Sync {
    fn task_changed(&self, task: &TransferTask);
}

pub struct TauriEventSink {
    app: AppHandle,
}

impl TauriEventSink {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl TransferEventSink for TauriEventSink {
    fn task_changed(&self, task: &TransferTask) {
        if let Err(error) = self.app.emit("transfer:changed", task) {
            tracing::error!(%error, task_id = %task.id, "failed to emit transfer event");
        }
    }
}
