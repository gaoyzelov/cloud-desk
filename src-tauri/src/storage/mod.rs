pub mod error_map;
pub mod parse;
pub mod s3;
pub mod types;

pub use s3::S3Storage;
pub use types::{EntryKind, FileEntry, HeadInfo, ListResult, ProgressFn};

use crate::error::AppError;
use async_trait::async_trait;
use std::path::Path;
use tokio_util::sync::CancellationToken;

pub const MULTIPART_THRESHOLD: u64 = 16 * 1024 * 1024;
pub const PART_SIZE: u64 = 8 * 1024 * 1024;

#[async_trait]
pub trait Storage: Send + Sync {
    async fn test(&self) -> Result<(), AppError>;
    async fn list(
        &self,
        prefix: &str,
        token: Option<String>,
        limit: u32,
    ) -> Result<ListResult, AppError>;
    async fn head(&self, key: &str) -> Result<HeadInfo, AppError>;
    async fn put_empty(&self, key: &str) -> Result<(), AppError>;
    async fn delete_object(&self, key: &str) -> Result<(), AppError>;
    async fn upload_file(
        &self,
        local: &Path,
        key: &str,
        cancel: CancellationToken,
        progress: ProgressFn,
    ) -> Result<(), AppError>;
    async fn download_object(
        &self,
        key: &str,
        dest: &Path,
        max_bytes: Option<u64>,
        cancel: CancellationToken,
        progress: ProgressFn,
    ) -> Result<u64, AppError>;
}
