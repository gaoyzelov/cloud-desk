use crate::app_state::AppState;
use crate::connection::validate_folder_name;
use crate::error::{AppError, error_code};
use crate::storage::parse::build_directory_key;
use crate::storage::{EntryKind, FileEntry, ListResult, Storage};
use crate::transfer::upload::{UploadJob, UploadPolicy, resolve_upload_policy, upload_key};
use crate::transfer::{TaskKind, TaskStatus, TransferSpec};
use serde::Serialize;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectDetails {
    pub entry: FileEntry,
    pub bucket: String,
    pub content_type: Option<String>,
    pub etag: Option<String>,
    pub metadata_available: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalFileInfo {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PickUploadsResult {
    pub files: Vec<LocalFileInfo>,
    /// Picked entries that could not be read; the rest of the selection is
    /// still returned so one missing file cannot abort the whole batch.
    pub rejected: Vec<UploadFailure>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictInfo {
    pub name: String,
    pub exists: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueUploadsResult {
    pub task_ids: Vec<String>,
    pub skipped: Vec<String>,
    /// Files that could not be queued even though the batch succeeded.
    pub failed: Vec<UploadFailure>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadFailure {
    pub name: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteFailure {
    pub key: String,
    pub code: String,
    pub message: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeleteObjectsResult {
    pub deleted: Vec<String>,
    pub failed: Vec<DeleteFailure>,
}

pub(crate) async fn connected_storage(
    state: &State<'_, AppState>,
) -> Result<(Arc<dyn Storage>, String), AppError> {
    let connected = state.connected.read().await;
    let connected = connected
        .as_ref()
        .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "尚未连接存储空间", false))?;
    let storage = connected
        .storage
        .clone()
        .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "请先选择存储桶", false))?;
    let bucket = connected
        .summary
        .bucket
        .clone()
        .ok_or_else(|| AppError::new(error_code::INVALID_CONFIG, "请先选择存储桶", false))?;
    Ok((storage, bucket))
}

#[tauri::command]
pub async fn list_entries(
    prefix: String,
    token: Option<String>,
    limit: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ListResult, AppError> {
    let (storage, _) = connected_storage(&state).await?;
    storage.list(&prefix, token, limit.unwrap_or(100)).await
}

#[tauri::command]
pub async fn create_directory(
    parent_prefix: String,
    name: String,
    state: State<'_, AppState>,
) -> Result<(), AppError> {
    validate_folder_name(&name)?;
    let key = build_directory_key(&parent_prefix, &name);
    let (storage, _) = connected_storage(&state).await?;

    let exists = match storage.head(&key).await {
        Ok(_) => true,
        Err(error) if error.code == error_code::OBJECT_NOT_FOUND => {
            !storage.list(&key, None, 1).await?.entries.is_empty()
        }
        Err(error) => return Err(error),
    };
    if exists {
        return Err(AppError::new(
            error_code::OBJECT_CONFLICT,
            "当前目录已存在同名文件夹",
            false,
        ));
    }

    storage.put_empty(&key).await
}

#[tauri::command]
pub async fn get_object_details(
    key: String,
    state: State<'_, AppState>,
) -> Result<ObjectDetails, AppError> {
    let (storage, bucket) = connected_storage(&state).await?;
    let head = storage.head(&key).await?;
    let name = key.rsplit('/').next().unwrap_or(&key).to_string();
    let entry = FileEntry {
        key: key.clone(),
        name,
        kind: EntryKind::File,
        size_bytes: Some(head.size_bytes),
        last_modified: head.last_modified.clone(),
        etag: head.etag.clone(),
    };

    Ok(ObjectDetails {
        entry,
        bucket,
        content_type: head.content_type,
        etag: head.etag,
        metadata_available: true,
    })
}

#[tauri::command]
pub async fn delete_objects(
    keys: Vec<String>,
    state: State<'_, AppState>,
) -> Result<DeleteObjectsResult, AppError> {
    let (storage, _) = connected_storage(&state).await?;
    let mut deleted = Vec::new();
    let mut failed = Vec::new();

    for key in keys {
        if key.is_empty() {
            failed.push(DeleteFailure {
                key,
                code: error_code::INVALID_CONFIG.to_string(),
                message: "对象 Key 为空".to_string(),
            });
            continue;
        }
        if key.ends_with('/')
            && match directory_has_children(storage.as_ref(), &key).await {
                Ok(has_children) => has_children,
                Err(error) => {
                    failed.push(DeleteFailure {
                        key,
                        code: error.code,
                        message: error.message,
                    });
                    continue;
                }
            }
        {
            failed.push(DeleteFailure {
                key,
                code: error_code::DIRECTORY_NOT_EMPTY.to_string(),
                message: "目录不为空，请先删除目录中的文件".to_string(),
            });
            continue;
        }
        match storage.delete_object(&key).await {
            Ok(()) => deleted.push(key),
            Err(error) => failed.push(DeleteFailure {
                key,
                code: error.code,
                message: error.message,
            }),
        }
    }

    Ok(DeleteObjectsResult { deleted, failed })
}

/// Listings already drop the directory placeholder itself, so any returned
/// entry means the directory still contains data.
async fn directory_has_children(storage: &dyn Storage, prefix: &str) -> Result<bool, AppError> {
    let mut token = None;
    loop {
        let page = storage.list(prefix, token, 100).await?;
        if page_has_children(&page.entries) {
            return Ok(true);
        }
        match page.next_continuation_token {
            Some(next) => token = Some(next),
            None => return Ok(false),
        }
    }
}

fn page_has_children(entries: &[FileEntry]) -> bool {
    !entries.is_empty()
}

#[tauri::command]
pub async fn pick_upload_files(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PickUploadsResult, AppError> {
    let picked =
        tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_files())
            .await
            .map_err(|error| {
                AppError::new(error_code::INTERNAL_ERROR, "打开文件选择器失败", false)
                    .with_detail(error.to_string())
            })?;

    let Some(paths) = picked else {
        return Ok(PickUploadsResult {
            files: Vec::new(),
            rejected: Vec::new(),
        });
    };

    let mut files = Vec::new();
    let mut rejected = Vec::new();
    let mut authorizer = state.paths.lock().await;
    for file_path in paths {
        let path = match file_path.into_path() {
            Ok(path) => path,
            Err(error) => {
                rejected.push(upload_failure(
                    "未知路径",
                    &AppError::new(error_code::LOCAL_PATH_INVALID, "文件路径无效", false)
                        .with_detail(error.to_string()),
                ));
                continue;
            }
        };
        let canonical = match authorizer.approve(&path) {
            Ok(canonical) => canonical,
            Err(error) => {
                rejected.push(upload_failure(display_name(&path), &error));
                continue;
            }
        };
        let metadata = match tokio::fs::metadata(&canonical).await {
            Ok(metadata) => metadata,
            Err(error) => {
                rejected.push(upload_failure(
                    display_name(&canonical),
                    &AppError::new(
                        error_code::LOCAL_PERMISSION_DENIED,
                        "无法读取所选文件",
                        false,
                    )
                    .with_detail(error.to_string()),
                ));
                continue;
            }
        };
        let name = canonical
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string);
        let Some(name) = name else {
            rejected.push(upload_failure(
                display_name(&canonical),
                &AppError::new(error_code::LOCAL_PATH_INVALID, "文件名无法识别", false),
            ));
            continue;
        };
        files.push(LocalFileInfo {
            path: canonical.to_string_lossy().to_string(),
            name,
            size_bytes: metadata.len(),
        });
    }
    Ok(PickUploadsResult { files, rejected })
}

#[tauri::command]
pub async fn check_upload_conflicts(
    target_prefix: String,
    names: Vec<String>,
    state: State<'_, AppState>,
) -> Result<Vec<ConflictInfo>, AppError> {
    let (storage, _) = connected_storage(&state).await?;
    let mut conflicts = Vec::with_capacity(names.len());

    for name in names {
        let key = upload_key(&target_prefix, &name);
        match storage.head(&key).await {
            Ok(_) => conflicts.push(ConflictInfo { name, exists: true }),
            Err(error) if error.code == error_code::OBJECT_NOT_FOUND => {
                conflicts.push(ConflictInfo {
                    name,
                    exists: false,
                });
            }
            Err(error) => return Err(error),
        }
    }
    Ok(conflicts)
}

#[tauri::command]
pub async fn enqueue_uploads(
    paths: Vec<String>,
    target_prefix: String,
    overwrite_names: Vec<String>,
    state: State<'_, AppState>,
) -> Result<EnqueueUploadsResult, AppError> {
    let (storage, bucket) = connected_storage(&state).await?;
    let connection_id = state
        .connected
        .read()
        .await
        .as_ref()
        .map(|connected| connected.summary.id.clone());
    let active = state.transfers.snapshot();
    let mut scheduled = HashSet::new();
    let mut task_ids = Vec::new();
    let mut skipped = Vec::new();
    let mut failed = Vec::new();

    for path in paths {
        let path = PathBuf::from(path);
        let authorized = {
            let authorizer = state.paths.lock().await;
            authorizer.authorized_path(&path)
        };
        let Some(canonical) = authorized else {
            failed.push(upload_failure(
                path.to_string_lossy().to_string(),
                &AppError::new(
                    error_code::LOCAL_PERMISSION_DENIED,
                    "文件路径未经过授权选择",
                    false,
                ),
            ));
            continue;
        };

        let metadata = match tokio::fs::metadata(&canonical).await {
            Ok(metadata) => metadata,
            Err(error) => {
                failed.push(upload_failure(
                    canonical.to_string_lossy().to_string(),
                    &AppError::new(
                        error_code::LOCAL_PERMISSION_DENIED,
                        "无法读取本地文件",
                        false,
                    )
                    .with_detail(error.to_string()),
                ));
                continue;
            }
        };
        if !metadata.is_file() {
            skipped.push(canonical.to_string_lossy().to_string());
            continue;
        }

        let name = canonical
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_string);
        let Some(name) = name else {
            failed.push(upload_failure(
                display_name(&canonical),
                &AppError::new(error_code::LOCAL_PATH_INVALID, "文件名无法识别", false),
            ));
            continue;
        };
        let key = upload_key(&target_prefix, &name);
        let policy = resolve_upload_policy(&name, &overwrite_names);

        if policy == UploadPolicy::Skip {
            match storage.head(&key).await {
                Ok(_) => {
                    skipped.push(name);
                    continue;
                }
                Err(error) if error.code == error_code::OBJECT_NOT_FOUND => {}
                Err(error) => {
                    failed.push(upload_failure(name, &error));
                    continue;
                }
            }
        }

        let destination = format!("s3://{bucket}/{key}");
        let already_active = active.iter().any(|task| {
            task.kind == TaskKind::Upload
                && task.destination == destination
                && matches!(task.status, TaskStatus::Queued | TaskStatus::Running)
        });
        if already_active || !scheduled.insert(destination.clone()) {
            skipped.push(name);
            continue;
        }

        let job = Arc::new(UploadJob::new(
            storage.clone(),
            canonical.clone(),
            key.clone(),
            policy == UploadPolicy::Overwrite,
        ));
        let spec = TransferSpec {
            kind: TaskKind::Upload,
            file_name: name,
            source: canonical.to_string_lossy().to_string(),
            destination,
            total_bytes: Some(metadata.len()),
            connection_id: connection_id.clone(),
            job,
        };
        task_ids.push(state.transfers.enqueue(spec));
    }

    Ok(EnqueueUploadsResult {
        task_ids,
        skipped,
        failed,
    })
}

fn upload_failure(name: impl Into<String>, error: &AppError) -> UploadFailure {
    UploadFailure {
        name: name.into(),
        code: error.code.clone(),
        message: error.message.clone(),
    }
}

/// Short, user-facing name for a local path: the file name when available,
/// otherwise the full path. Keeps rejection toasts consistent across branches.
fn display_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{HeadInfo, ProgressFn};
    use std::path::Path;
    use std::sync::Mutex;
    use tokio_util::sync::CancellationToken;

    #[test]
    fn upload_failures_keep_code_and_message() {
        let error = AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "无法读取本地文件",
            false,
        );
        let failure = upload_failure("gone.txt", &error);

        assert_eq!(failure.name, "gone.txt");
        assert_eq!(failure.code, error_code::LOCAL_PERMISSION_DENIED);
        assert_eq!(failure.message, "无法读取本地文件");
    }

    #[test]
    fn enqueue_result_reports_partial_failures() {
        let result = EnqueueUploadsResult {
            task_ids: vec!["task-1".into()],
            skipped: vec!["dup.txt".into()],
            failed: vec![upload_failure(
                "gone.txt",
                &AppError::new(
                    error_code::LOCAL_PERMISSION_DENIED,
                    "无法读取本地文件",
                    false,
                ),
            )],
        };

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["taskIds"][0], "task-1");
        assert_eq!(json["failed"][0]["name"], "gone.txt");
        assert_eq!(json["failed"][0]["code"], "LOCAL_PERMISSION_DENIED");
    }

    #[test]
    fn display_name_prefers_the_file_name() {
        assert_eq!(display_name(Path::new("C:\\tmp\\报告.txt")), "报告.txt");
        assert_eq!(display_name(Path::new("C:\\")), "C:\\");
    }

    #[test]
    fn pick_result_reports_rejected_files() {
        let result = PickUploadsResult {
            files: vec![LocalFileInfo {
                path: "C:\\tmp\\ok.txt".into(),
                name: "ok.txt".into(),
                size_bytes: 3,
            }],
            rejected: vec![upload_failure(
                "gone.txt",
                &AppError::new(
                    error_code::LOCAL_PERMISSION_DENIED,
                    "无法读取所选文件",
                    false,
                ),
            )],
        };

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["files"][0]["name"], "ok.txt");
        assert_eq!(json["rejected"][0]["name"], "gone.txt");
        assert_eq!(json["rejected"][0]["code"], "LOCAL_PERMISSION_DENIED");
    }

    fn entry(key: &str) -> FileEntry {
        FileEntry {
            key: key.into(),
            name: key.into(),
            kind: EntryKind::File,
            size_bytes: Some(0),
            last_modified: None,
            etag: None,
        }
    }

    #[test]
    fn an_empty_listing_means_no_children() {
        assert!(!page_has_children(&[]));
    }

    #[test]
    fn any_listed_entry_counts_as_a_child() {
        assert!(page_has_children(&[entry("docs/a.txt")]));

        let mut subdirectory = entry("docs/sub/");
        subdirectory.kind = EntryKind::Directory;
        subdirectory.size_bytes = None;
        assert!(page_has_children(&[subdirectory]));
    }

    /// Serves preset pages; the continuation token is the next page index.
    struct PagedStorage {
        pages: Mutex<Vec<Vec<FileEntry>>>,
    }

    impl PagedStorage {
        fn new(pages: Vec<Vec<FileEntry>>) -> Self {
            Self {
                pages: Mutex::new(pages),
            }
        }
    }

    #[async_trait::async_trait]
    impl Storage for PagedStorage {
        async fn test(&self) -> Result<(), AppError> {
            unimplemented!()
        }

        async fn list(
            &self,
            prefix: &str,
            token: Option<String>,
            _limit: u32,
        ) -> Result<ListResult, AppError> {
            let pages = self.pages.lock().unwrap();
            let index = token
                .and_then(|value| value.parse::<usize>().ok())
                .unwrap_or(0);
            let entries = pages.get(index).cloned().unwrap_or_default();
            let next_continuation_token = if index + 1 < pages.len() {
                Some((index + 1).to_string())
            } else {
                None
            };
            Ok(ListResult {
                prefix: prefix.to_string(),
                entries,
                next_continuation_token,
            })
        }

        async fn head(&self, _key: &str) -> Result<HeadInfo, AppError> {
            unimplemented!()
        }

        async fn put_empty(&self, _key: &str) -> Result<(), AppError> {
            unimplemented!()
        }

        async fn delete_object(&self, _key: &str) -> Result<(), AppError> {
            unimplemented!()
        }

        async fn upload_file(
            &self,
            _local: &Path,
            _key: &str,
            _cancel: CancellationToken,
            _progress: ProgressFn,
        ) -> Result<(), AppError> {
            unimplemented!()
        }

        async fn download_object(
            &self,
            _key: &str,
            _dest: &Path,
            _max_bytes: Option<u64>,
            _cancel: CancellationToken,
            _progress: ProgressFn,
        ) -> Result<u64, AppError> {
            unimplemented!()
        }
    }

    #[tokio::test]
    async fn children_are_found_across_pages() {
        let storage = PagedStorage::new(vec![vec![], vec![entry("docs/a.txt")]]);

        assert!(directory_has_children(&storage, "docs/").await.unwrap());
    }

    #[tokio::test]
    async fn empty_pages_mean_no_children() {
        let storage = PagedStorage::new(vec![vec![], vec![]]);

        assert!(!directory_has_children(&storage, "docs/").await.unwrap());
    }
}
