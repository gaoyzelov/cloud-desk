use crate::db::{Database, TransferHistoryEntry, now_seconds};
use crate::transfer::manager::TaskRecorder;
use crate::transfer::task::{TaskKind, TaskStatus, TransferTask};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

/// How often the history table is trimmed; trimming on every terminal event
/// would run a DELETE far more often than the table actually grows.
const TRIM_EVERY: u32 = 50;

pub struct SqliteRecorder {
    db: Arc<Database>,
    recorded: AtomicU32,
}

impl SqliteRecorder {
    pub fn new(db: Arc<Database>) -> Self {
        Self {
            db,
            recorded: AtomicU32::new(0),
        }
    }
}

impl TaskRecorder for SqliteRecorder {
    fn record(&self, task: &TransferTask) {
        let entry = TransferHistoryEntry {
            task_id: task.id.clone(),
            attempt: task.attempt as i64,
            connection_id: task.connection_id.clone(),
            kind: kind_label(task.kind).to_string(),
            file_name: task.file_name.clone(),
            source: task.source.clone(),
            destination: task.destination.clone(),
            status: status_label(task.status).to_string(),
            bytes: task.transferred_bytes as i64,
            error_code: task.error_code.clone(),
            finished_at: now_seconds(),
        };
        if let Err(error) = self.db.record_task(&entry) {
            tracing::warn!(code = %error.code, "failed to archive transfer history");
            return;
        }

        let count = self.recorded.fetch_add(1, Ordering::Relaxed) + 1;
        if count.is_multiple_of(TRIM_EVERY)
            && let Err(error) = self.db.trim_history(crate::db::history_keep_limit())
        {
            tracing::warn!(code = %error.code, "failed to trim transfer history");
        }
    }
}

fn kind_label(kind: TaskKind) -> &'static str {
    match kind {
        TaskKind::Upload => "upload",
        TaskKind::Download => "download",
    }
}

fn status_label(status: TaskStatus) -> &'static str {
    match status {
        TaskStatus::Queued => "queued",
        TaskStatus::Running => "running",
        TaskStatus::Succeeded => "succeeded",
        TaskStatus::Failed => "failed",
        TaskStatus::Cancelled => "cancelled",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn labels_match_the_serde_representation() {
        assert_eq!(
            serde_json::to_string(&TaskKind::Upload).unwrap(),
            format!("\"{}\"", kind_label(TaskKind::Upload))
        );
        for status in [
            TaskStatus::Queued,
            TaskStatus::Running,
            TaskStatus::Succeeded,
            TaskStatus::Failed,
            TaskStatus::Cancelled,
        ] {
            assert_eq!(
                serde_json::to_string(&status).unwrap(),
                format!("\"{}\"", status_label(status))
            );
        }
    }
}
