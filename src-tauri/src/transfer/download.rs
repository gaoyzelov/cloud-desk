use crate::error::{AppError, error_code};
use crate::storage::{ProgressFn, Storage};
use crate::transfer::safe_replace::{part_path_for, safe_replace};
use crate::transfer::task::{TransferJob, TransferReporter};
use async_trait::async_trait;
use std::path::PathBuf;
use std::sync::Arc;
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

pub struct DownloadJob {
    pub storage: Arc<dyn Storage>,
    pub key: String,
    pub target_path: PathBuf,
    pub overwrite: bool,
}

impl DownloadJob {
    pub fn new(
        storage: Arc<dyn Storage>,
        key: String,
        target_path: PathBuf,
        overwrite: bool,
    ) -> Self {
        Self {
            storage,
            key,
            target_path,
            overwrite,
        }
    }
}

#[async_trait]
impl TransferJob for DownloadJob {
    async fn preflight(&self) -> Result<(), AppError> {
        let parent = self.target_path.parent().ok_or_else(|| {
            AppError::new(
                error_code::LOCAL_PERMISSION_DENIED,
                "下载目标路径无效",
                false,
            )
        })?;
        if !parent.is_dir() {
            return Err(AppError::new(
                error_code::LOCAL_PERMISSION_DENIED,
                "下载目录不存在",
                false,
            ));
        }

        let probe = parent.join(format!(".clouddesk-probe-{}", Uuid::new_v4()));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&probe)
        {
            Ok(_) => {
                let _ = std::fs::remove_file(&probe);
            }
            Err(error) => {
                return Err(AppError::new(
                    error_code::LOCAL_PERMISSION_DENIED,
                    "下载目录不可写",
                    false,
                )
                .with_detail(error.to_string()));
            }
        }

        if self.target_path.exists() && !self.overwrite {
            return Err(AppError::new(
                error_code::OBJECT_CONFLICT,
                "目标文件已存在",
                false,
            ));
        }
        Ok(())
    }

    async fn run(
        &self,
        cancel: CancellationToken,
        reporter: Arc<dyn TransferReporter>,
    ) -> Result<(), AppError> {
        let head = self.storage.head(&self.key).await?;
        reporter.set_total(head.size_bytes);

        let part = part_path_for(&self.target_path);
        let progress: ProgressFn = Arc::new(move |transferred| reporter.progress(transferred));
        let result = self
            .storage
            .download_object(&self.key, &part, None, cancel.clone(), progress)
            .await;

        let written = match result {
            Ok(written) => written,
            Err(error) => {
                let _ = tokio::fs::remove_file(&part).await;
                return Err(error);
            }
        };

        if written != head.size_bytes {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(AppError::new(
                error_code::TRANSFER_FAILED,
                "下载文件长度校验失败",
                true,
            ));
        }

        if let Err(error) = safe_replace(&part, &self.target_path, self.overwrite) {
            let _ = tokio::fs::remove_file(&part).await;
            return Err(error);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::{HeadInfo, ListResult};
    use std::path::Path;
    use std::sync::Mutex;

    struct FakeStorage {
        data: Vec<u8>,
        cancelled: bool,
    }

    #[async_trait]
    impl Storage for FakeStorage {
        async fn test(&self) -> Result<(), AppError> {
            Ok(())
        }

        async fn list(
            &self,
            _prefix: &str,
            _token: Option<String>,
            _limit: u32,
        ) -> Result<ListResult, AppError> {
            Err(AppError::new(error_code::INTERNAL_ERROR, "unused", false))
        }

        async fn head(&self, _key: &str) -> Result<HeadInfo, AppError> {
            Ok(HeadInfo {
                size_bytes: self.data.len() as u64,
                ..HeadInfo::default()
            })
        }

        async fn put_empty(&self, _key: &str) -> Result<(), AppError> {
            Ok(())
        }

        async fn delete_object(&self, _key: &str) -> Result<(), AppError> {
            Ok(())
        }

        async fn upload_file(
            &self,
            _local: &Path,
            _key: &str,
            _cancel: CancellationToken,
            _progress: ProgressFn,
        ) -> Result<(), AppError> {
            Err(AppError::new(error_code::INTERNAL_ERROR, "unused", false))
        }

        async fn download_object(
            &self,
            _key: &str,
            dest: &Path,
            _max_bytes: Option<u64>,
            _cancel: CancellationToken,
            progress: ProgressFn,
        ) -> Result<u64, AppError> {
            tokio::fs::write(dest, &self.data).await.map_err(|error| {
                AppError::new(error_code::TRANSFER_FAILED, "write failed", false)
                    .with_detail(error.to_string())
            })?;
            progress(self.data.len() as u64);
            if self.cancelled {
                return Err(AppError::new(error_code::CANCELLED, "cancelled", false));
            }
            Ok(self.data.len() as u64)
        }
    }

    #[derive(Default)]
    struct RecordingReporter {
        total: Mutex<Option<u64>>,
        transferred: Mutex<u64>,
    }

    impl TransferReporter for RecordingReporter {
        fn set_total(&self, total: u64) {
            *self.total.lock().unwrap() = Some(total);
        }

        fn progress(&self, transferred: u64) {
            *self.transferred.lock().unwrap() = transferred;
        }
    }

    fn job(dir: &Path, data: &[u8], cancelled: bool) -> DownloadJob {
        DownloadJob::new(
            Arc::new(FakeStorage {
                data: data.to_vec(),
                cancelled,
            }),
            "docs/report.txt".into(),
            dir.join("report.txt"),
            false,
        )
    }

    fn part_files(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".part") || name.contains(".bak"))
            .collect()
    }

    #[tokio::test]
    async fn downloads_to_target_and_leaves_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let job = job(dir.path(), b"hello", false);
        let reporter = Arc::new(RecordingReporter::default());

        job.run(CancellationToken::new(), reporter.clone())
            .await
            .unwrap();

        assert_eq!(
            std::fs::read(dir.path().join("report.txt")).unwrap(),
            b"hello"
        );
        assert!(part_files(dir.path()).is_empty());
        assert_eq!(*reporter.total.lock().unwrap(), Some(5));
        assert_eq!(*reporter.transferred.lock().unwrap(), 5);
    }

    #[tokio::test]
    async fn cancelled_download_leaves_no_target_or_part() {
        let dir = tempfile::tempdir().unwrap();
        let job = job(dir.path(), b"hello", true);
        let reporter = Arc::new(RecordingReporter::default());

        let error = job
            .run(CancellationToken::new(), reporter)
            .await
            .unwrap_err();

        assert_eq!(error.code, error_code::CANCELLED);
        assert!(!dir.path().join("report.txt").exists());
        assert!(part_files(dir.path()).is_empty());
    }

    #[tokio::test]
    async fn preflight_rejects_existing_target_without_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("report.txt"), b"original").unwrap();
        let job = job(dir.path(), b"new", false);

        let error = job.preflight().await.unwrap_err();

        assert_eq!(error.code, error_code::OBJECT_CONFLICT);
        assert_eq!(
            std::fs::read(dir.path().join("report.txt")).unwrap(),
            b"original"
        );
    }

    #[tokio::test]
    async fn overwrite_replaces_existing_target() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("report.txt"), b"original").unwrap();
        let mut job = job(dir.path(), b"new", false);
        job.overwrite = true;
        let reporter = Arc::new(RecordingReporter::default());

        job.run(CancellationToken::new(), reporter).await.unwrap();

        assert_eq!(
            std::fs::read(dir.path().join("report.txt")).unwrap(),
            b"new"
        );
        assert!(part_files(dir.path()).is_empty());
    }
}
