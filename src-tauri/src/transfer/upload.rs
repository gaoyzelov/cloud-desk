use crate::connection::join_key;
use crate::error::{AppError, error_code};
use crate::storage::{MULTIPART_THRESHOLD, PART_SIZE, ProgressFn, Storage};
use crate::transfer::task::{TransferJob, TransferReporter};
use async_trait::async_trait;
use std::path::PathBuf;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UploadPolicy {
    Skip,
    Overwrite,
}

pub fn upload_key(prefix: &str, file_name: &str) -> String {
    join_key(prefix, file_name)
}

pub fn should_multipart(total_bytes: u64) -> bool {
    total_bytes > MULTIPART_THRESHOLD
}

pub fn part_size_for(_total_bytes: u64) -> u64 {
    PART_SIZE
}

pub fn resolve_upload_policy(name: &str, overwrite_names: &[String]) -> UploadPolicy {
    if overwrite_names.iter().any(|overwrite| overwrite == name) {
        UploadPolicy::Overwrite
    } else {
        UploadPolicy::Skip
    }
}

pub struct UploadJob {
    pub storage: Arc<dyn Storage>,
    pub local_path: PathBuf,
    pub key: String,
    pub overwrite: bool,
}

impl UploadJob {
    pub fn new(
        storage: Arc<dyn Storage>,
        local_path: PathBuf,
        key: String,
        overwrite: bool,
    ) -> Self {
        Self {
            storage,
            local_path,
            key,
            overwrite,
        }
    }
}

#[async_trait]
impl TransferJob for UploadJob {
    async fn preflight(&self) -> Result<(), AppError> {
        match self.storage.head(&self.key).await {
            Ok(_) if !self.overwrite => Err(AppError::new(
                error_code::OBJECT_CONFLICT,
                "同名文件已存在",
                false,
            )),
            Ok(_) => Ok(()),
            Err(error) if error.code == error_code::OBJECT_NOT_FOUND => Ok(()),
            Err(error) => Err(error),
        }
    }

    async fn run(
        &self,
        cancel: CancellationToken,
        reporter: Arc<dyn TransferReporter>,
    ) -> Result<(), AppError> {
        let metadata = tokio::fs::metadata(&self.local_path)
            .await
            .map_err(map_local_io_error)?;
        if !metadata.is_file() {
            return Err(AppError::new(
                error_code::INVALID_CONFIG,
                "只能上传普通文件",
                false,
            ));
        }

        let total = metadata.len();
        reporter.set_total(total);
        let progress: ProgressFn = Arc::new(move |transferred| reporter.progress(transferred));
        self.storage
            .upload_file(&self.local_path, &self.key, cancel, progress)
            .await
    }
}

fn map_local_io_error(error: std::io::Error) -> AppError {
    match error.kind() {
        std::io::ErrorKind::PermissionDenied => AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "没有权限读取本地文件",
            false,
        ),
        std::io::ErrorKind::NotFound => {
            AppError::new(error_code::OBJECT_NOT_FOUND, "本地文件不存在", false)
        }
        _ => {
            let message = error.to_string();
            if message.to_lowercase().contains("no space") {
                AppError::new(error_code::LOCAL_DISK_FULL, "本地磁盘空间不足", false)
                    .with_detail(message)
            } else {
                AppError::new(error_code::TRANSFER_FAILED, "本地文件读取失败", true)
                    .with_detail(message)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn upload_key_preserves_unicode_and_spaces() {
        assert_eq!(upload_key("docs/", "报告 1.pdf"), "docs/报告 1.pdf");
    }

    #[test]
    fn multipart_threshold_is_sixteen_mib_with_eight_mib_parts() {
        assert!(!should_multipart(16 * 1024 * 1024));
        assert!(should_multipart(16 * 1024 * 1024 + 1));
        assert_eq!(part_size_for(100 * 1024 * 1024), 8 * 1024 * 1024);
    }

    #[test]
    fn existing_name_defaults_to_skip() {
        assert_eq!(resolve_upload_policy("a.txt", &[]), UploadPolicy::Skip);
        assert_eq!(
            resolve_upload_policy("a.txt", &["a.txt".into()]),
            UploadPolicy::Overwrite
        );
    }
}
