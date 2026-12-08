use crate::app_state::AppState;
use crate::commands::files::connected_storage;
use crate::error::{AppError, error_code};
use crate::preview::{
    PreviewKind, classify_preview, detect_image_extension, ensure_archive_within_limit,
    ensure_office_within_limit, max_bytes,
};
use crate::storage::ProgressFn;
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;
use tauri::State;
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PreviewResource {
    pub preview_id: String,
    pub kind: PreviewKind,
    pub content_type: String,
    pub file_path: String,
    pub size_bytes: u64,
}

#[tauri::command]
pub async fn prepare_preview(
    key: String,
    state: State<'_, AppState>,
) -> Result<PreviewResource, AppError> {
    let (storage, _) = connected_storage(&state).await?;
    let head = storage.head(&key).await?;
    let mut extension = extension_of(&key);
    let content_type = head.content_type.clone().unwrap_or_default();
    let kind = classify_preview(&extension, &content_type, b"", head.size_bytes)?;
    let no_progress: ProgressFn = Arc::new(|_| {});

    let (preview_id, mut path) = state.previews.allocate(&extension);
    let downloaded = storage
        .download_object(
            &key,
            &path,
            Some(max_bytes(kind)),
            CancellationToken::new(),
            no_progress,
        )
        .await;
    if let Err(error) = downloaded {
        let _ = tokio::fs::remove_file(&path).await;
        return Err(error);
    }

    let magic = match read_magic(&path).await {
        Ok(magic) => magic,
        Err(error) => {
            let _ = tokio::fs::remove_file(&path).await;
            return Err(error);
        }
    };
    // An image whose bytes are a different known image format than its
    // extension claims (e.g. WebP stored as .png). Rename the cache file to
    // the real format so nothing downstream trusts the wrong extension; the
    // bytes still have to be a known image header to get here.
    if let Some(actual) = detect_image_extension(&extension, &magic) {
        let renamed = path.with_extension(actual);
        if tokio::fs::rename(&path, &renamed).await.is_ok() {
            path = renamed;
            extension = actual.to_string();
        }
    }
    if let Err(error) = classify_preview(&extension, &content_type, &magic, head.size_bytes) {
        let _ = tokio::fs::remove_file(&path).await;
        return Err(error);
    }
    if matches!(kind, PreviewKind::Archive | PreviewKind::Office) {
        let check_path = path.clone();
        let check_extension = extension.clone();
        let checked = tokio::task::spawn_blocking(move || match kind {
            PreviewKind::Office => ensure_office_within_limit(&check_path),
            _ => ensure_archive_within_limit(&check_path, &check_extension),
        })
        .await;
        let checked = match checked {
            Ok(result) => result,
            Err(error) => {
                let _ = tokio::fs::remove_file(&path).await;
                return Err(
                    AppError::new(error_code::INTERNAL_ERROR, "预览校验失败", false)
                        .with_detail(error.to_string()),
                );
            }
        };
        if let Err(error) = checked {
            let _ = tokio::fs::remove_file(&path).await;
            return Err(error);
        }
    }

    state.previews.insert(preview_id.clone(), path.clone());
    Ok(PreviewResource {
        preview_id,
        kind,
        content_type,
        file_path: path.to_string_lossy().to_string(),
        size_bytes: head.size_bytes,
    })
}

#[tauri::command]
pub fn release_preview(preview_id: String, state: State<'_, AppState>) -> Result<(), AppError> {
    state.previews.remove(&preview_id);
    Ok(())
}

fn extension_of(key: &str) -> String {
    key.rsplit('/')
        .next()
        .unwrap_or_default()
        .rsplit_once('.')
        .map(|(_, extension)| extension.to_ascii_lowercase())
        .unwrap_or_default()
}

async fn read_magic(path: &Path) -> Result<Vec<u8>, AppError> {
    let mut file = tokio::fs::File::open(path).await.map_err(|error| {
        AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "无法读取预览缓存",
            false,
        )
        .with_detail(error.to_string())
    })?;
    let mut buffer = [0u8; 512];
    let read = file.read(&mut buffer).await.map_err(|error| {
        AppError::new(error_code::TRANSFER_FAILED, "读取预览文件失败", true)
            .with_detail(error.to_string())
    })?;
    Ok(buffer[..read].to_vec())
}
