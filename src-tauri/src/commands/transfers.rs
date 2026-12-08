use crate::app_state::AppState;
use crate::commands::files::connected_storage;
use crate::db::{HistoryCursor, TransferHistoryPage, TransferHistoryStats};
use crate::error::{AppError, error_code};
use crate::transfer::download::DownloadJob;
use crate::transfer::{TaskKind, TransferSpec, TransferTask};
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadTarget {
    pub path: String,
    pub target_exists: bool,
}

#[tauri::command]
pub fn list_transfer_tasks(state: State<'_, AppState>) -> Result<Vec<TransferTask>, AppError> {
    Ok(state.transfers.snapshot())
}

#[tauri::command]
pub fn list_transfer_history(
    limit: Option<u32>,
    cursor: Option<HistoryCursor>,
    state: State<'_, AppState>,
) -> Result<TransferHistoryPage, AppError> {
    state.db.list_history(limit.unwrap_or(100), cursor)
}

#[tauri::command]
pub fn clear_transfer_history(state: State<'_, AppState>) -> Result<(), AppError> {
    state.db.clear_history()
}

#[tauri::command]
pub fn transfer_history_stats(
    state: State<'_, AppState>,
) -> Result<TransferHistoryStats, AppError> {
    state.db.history_stats()
}

#[tauri::command]
pub fn cancel_transfer_task(task_id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.transfers.cancel(&task_id)
}

#[tauri::command]
pub fn retry_transfer_task(
    task_id: String,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    state.transfers.retry(&task_id)
}

#[tauri::command]
pub async fn pick_download_path(
    default_name: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<DownloadTarget>, AppError> {
    let default_dir = {
        let settings = state.settings.read().await;
        settings.default_download_dir.clone()
    };

    let mut builder = app.dialog().file().set_file_name(&default_name);
    if let Some(default_dir) = default_dir {
        builder = builder.set_directory(default_dir);
    }

    let picked = tauri::async_runtime::spawn_blocking(move || builder.blocking_save_file())
        .await
        .map_err(|error| {
            AppError::new(error_code::INTERNAL_ERROR, "打开保存对话框失败", false)
                .with_detail(error.to_string())
        })?;

    let Some(file_path) = picked else {
        return Ok(None);
    };
    let path = file_path.into_path().map_err(|error| {
        AppError::new(error_code::INVALID_CONFIG, "下载路径无效", false)
            .with_detail(error.to_string())
    })?;
    let target = state.paths.lock().await.approve_target(&path)?;
    let target_exists = target.is_file();

    Ok(Some(DownloadTarget {
        path: target.to_string_lossy().to_string(),
        target_exists,
    }))
}

#[tauri::command]
pub async fn enqueue_download(
    key: String,
    target_path: String,
    overwrite: bool,
    state: State<'_, AppState>,
) -> Result<String, AppError> {
    let (storage, bucket) = connected_storage(&state).await?;
    let connection_id = state
        .connected
        .read()
        .await
        .as_ref()
        .map(|connected| connected.summary.id.clone());
    let requested = PathBuf::from(target_path);
    let canonical = {
        let authorizer = state.paths.lock().await;
        authorizer.authorized_target(&requested)
    }
    .ok_or_else(|| {
        AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "下载路径未经过授权选择",
            false,
        )
    })?;

    if canonical.is_file() != overwrite {
        return Err(AppError::new(
            error_code::INVALID_CONFIG,
            "覆盖标志与目标文件状态不一致",
            false,
        ));
    }

    let head = storage.head(&key).await?;
    let file_name = key.rsplit('/').next().unwrap_or(&key).to_string();
    let job = Arc::new(DownloadJob::new(
        storage,
        key.clone(),
        canonical.clone(),
        overwrite,
    ));
    let spec = TransferSpec {
        kind: TaskKind::Download,
        file_name,
        source: format!("s3://{bucket}/{key}"),
        destination: canonical.to_string_lossy().to_string(),
        total_bytes: Some(head.size_bytes),
        connection_id,
        job,
    };

    Ok(state.transfers.enqueue(spec))
}
