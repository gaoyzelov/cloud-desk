use crate::error::{AppError, error_code};
use crate::storage::error_map::map_sdk_error;
use crate::storage::parse::{ObjectMeta, entries_from_listing};
use crate::storage::{HeadInfo, ListResult, MULTIPART_THRESHOLD, PART_SIZE, ProgressFn, Storage};
use async_trait::async_trait;
use aws_sdk_s3::Client;
use aws_sdk_s3::primitives::ByteStream;
use aws_sdk_s3::types::{CompletedMultipartUpload, CompletedPart};
use aws_smithy_types::DateTime;
use aws_smithy_types::body::SdkBody;
use aws_smithy_types::byte_stream::Length;
use futures_util::StreamExt;
use http_body::Frame;
use http_body_util::StreamBody;
use std::io::ErrorKind;
use std::path::Path;
use tokio::io::AsyncWriteExt;
use tokio_util::io::ReaderStream;
use tokio_util::sync::CancellationToken;

pub struct S3Storage {
    client: Client,
    bucket: String,
}

impl S3Storage {
    pub fn new(client: Client, bucket: impl Into<String>) -> Self {
        Self {
            client,
            bucket: bucket.into(),
        }
    }

    pub fn client(&self) -> &Client {
        &self.client
    }

    pub fn bucket(&self) -> &str {
        &self.bucket
    }
}

#[async_trait]
impl Storage for S3Storage {
    async fn test(&self) -> Result<(), AppError> {
        match self.client.head_bucket().bucket(&self.bucket).send().await {
            Ok(_) => Ok(()),
            Err(error) => {
                let mapped = map_bucket_probe_error(map_sdk_error(error));
                if mapped.code == error_code::ACCESS_DENIED {
                    match self
                        .client
                        .list_objects_v2()
                        .bucket(&self.bucket)
                        .max_keys(1)
                        .send()
                        .await
                    {
                        Ok(_) => return Ok(()),
                        Err(list_error) => return Err(map_sdk_error(list_error)),
                    }
                }
                Err(mapped)
            }
        }
    }

    async fn list(
        &self,
        prefix: &str,
        token: Option<String>,
        limit: u32,
    ) -> Result<ListResult, AppError> {
        let max_keys = limit.clamp(1, 1000) as i32;
        let mut request = self
            .client
            .list_objects_v2()
            .bucket(&self.bucket)
            .prefix(prefix)
            .delimiter("/")
            .max_keys(max_keys);
        if let Some(token) = token
            && !token.is_empty()
        {
            request = request.continuation_token(token);
        }

        let output = request.send().await.map_err(map_sdk_error)?;
        let common: Vec<String> = output
            .common_prefixes()
            .iter()
            .filter_map(|prefix| prefix.prefix())
            .map(str::to_string)
            .collect();
        let objects: Vec<ObjectMeta> = output
            .contents()
            .iter()
            .map(|object| ObjectMeta {
                key: object.key().unwrap_or_default().to_string(),
                size_bytes: object.size().unwrap_or(0).max(0) as u64,
                last_modified: object.last_modified().map(format_datetime),
                etag: object.e_tag().map(normalize_etag),
            })
            .collect();

        Ok(ListResult {
            prefix: prefix.to_string(),
            entries: entries_from_listing(prefix, &common, &objects),
            next_continuation_token: output.next_continuation_token().map(str::to_string),
        })
    }

    async fn head(&self, key: &str) -> Result<HeadInfo, AppError> {
        let output = self
            .client
            .head_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(map_sdk_error)?;

        Ok(HeadInfo {
            size_bytes: output.content_length().unwrap_or(0).max(0) as u64,
            last_modified: output.last_modified().map(format_datetime),
            etag: output.e_tag().map(normalize_etag),
            content_type: output.content_type().map(str::to_string),
        })
    }

    async fn put_empty(&self, key: &str) -> Result<(), AppError> {
        self.client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(ByteStream::from_static(b""))
            .send()
            .await
            .map_err(map_sdk_error)?;
        Ok(())
    }

    async fn delete_object(&self, key: &str) -> Result<(), AppError> {
        self.client
            .delete_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(map_sdk_error)?;
        Ok(())
    }

    async fn upload_file(
        &self,
        local: &Path,
        key: &str,
        cancel: CancellationToken,
        progress: ProgressFn,
    ) -> Result<(), AppError> {
        let metadata = tokio::fs::metadata(local)
            .await
            .map_err(map_upload_io_error)?;
        if !metadata.is_file() {
            return Err(AppError::new(
                error_code::INVALID_CONFIG,
                "只能上传普通文件",
                false,
            ));
        }

        let total = metadata.len();
        if total == 0 {
            self.client
                .put_object()
                .bucket(&self.bucket)
                .key(key)
                .body(ByteStream::from_static(b""))
                .content_length(0)
                .send()
                .await
                .map_err(map_sdk_error)?;
            progress(0);
            return Ok(());
        }

        if total > MULTIPART_THRESHOLD {
            self.upload_multipart(local, key, total, &cancel, &progress)
                .await
        } else {
            self.upload_single(local, key, total, &cancel, &progress)
                .await
        }
    }

    async fn download_object(
        &self,
        key: &str,
        dest: &Path,
        max_bytes: Option<u64>,
        cancel: CancellationToken,
        progress: ProgressFn,
    ) -> Result<u64, AppError> {
        let output = self
            .client
            .get_object()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(map_sdk_error)?;
        let expected = output.content_length().map(|length| length.max(0) as u64);

        if let (Some(max), Some(total)) = (max_bytes, expected)
            && total > max
        {
            return Err(AppError::new(
                error_code::PREVIEW_TOO_LARGE,
                "文件较大，暂不支持在线预览",
                false,
            ));
        }

        let mut body = output.body;
        let mut file = tokio::fs::File::create(dest)
            .await
            .map_err(map_download_io_error)?;
        let mut written = 0u64;

        let result: Result<(), AppError> = async {
            loop {
                if cancel.is_cancelled() {
                    return Err(cancelled_error());
                }
                let next = tokio::select! {
                    next = body.try_next() => next.map_err(map_stream_error)?,
                    _ = cancel.cancelled() => return Err(cancelled_error()),
                };
                let Some(bytes) = next else {
                    break;
                };
                file.write_all(&bytes)
                    .await
                    .map_err(map_download_io_error)?;
                written += bytes.len() as u64;
                if let Some(max) = max_bytes
                    && written > max
                {
                    return Err(AppError::new(
                        error_code::PREVIEW_TOO_LARGE,
                        "文件较大，暂不支持在线预览",
                        false,
                    ));
                }
                progress(written);
            }

            file.flush().await.map_err(map_download_io_error)?;
            file.sync_all().await.map_err(map_download_io_error)?;
            Ok(())
        }
        .await;

        if let Err(error) = result {
            drop(file);
            let _ = tokio::fs::remove_file(dest).await;
            return Err(error);
        }

        if let Some(expected) = expected
            && written != expected
        {
            drop(file);
            let _ = tokio::fs::remove_file(dest).await;
            return Err(AppError::new(
                error_code::TRANSFER_FAILED,
                "下载文件长度校验失败",
                true,
            ));
        }

        Ok(written)
    }
}

impl S3Storage {
    async fn upload_single(
        &self,
        local: &Path,
        key: &str,
        total: u64,
        cancel: &CancellationToken,
        progress: &ProgressFn,
    ) -> Result<(), AppError> {
        let file = tokio::fs::File::open(local)
            .await
            .map_err(map_upload_io_error)?;
        let cancel_stream = cancel.clone();
        let progress_stream = progress.clone();
        let mut transferred = 0u64;

        let stream = ReaderStream::new(file).map(move |item| match item {
            Ok(bytes) => {
                if cancel_stream.is_cancelled() {
                    return Err(std::io::Error::new(
                        ErrorKind::Interrupted,
                        "upload cancelled",
                    ));
                }
                transferred += bytes.len() as u64;
                progress_stream(transferred);
                Ok(Frame::data(bytes))
            }
            Err(error) => Err(error),
        });

        let body = ByteStream::new(SdkBody::from_body_1_x(StreamBody::new(stream)));
        let send = self
            .client
            .put_object()
            .bucket(&self.bucket)
            .key(key)
            .body(body)
            .content_length(total as i64)
            .send();

        let result = tokio::select! {
            result = send => result,
            _ = cancel.cancelled() => return Err(cancelled_error()),
        };

        match result {
            Ok(_) => Ok(()),
            Err(error) => {
                if cancel.is_cancelled() {
                    Err(cancelled_error())
                } else {
                    Err(map_sdk_error(error))
                }
            }
        }
    }

    async fn upload_multipart(
        &self,
        local: &Path,
        key: &str,
        total: u64,
        cancel: &CancellationToken,
        progress: &ProgressFn,
    ) -> Result<(), AppError> {
        let created = self
            .client
            .create_multipart_upload()
            .bucket(&self.bucket)
            .key(key)
            .send()
            .await
            .map_err(map_sdk_error)?;
        let upload_id = created
            .upload_id()
            .ok_or_else(|| {
                AppError::new(
                    error_code::INTERNAL_ERROR,
                    "Multipart Upload 响应缺少 upload id",
                    false,
                )
            })?
            .to_string();

        let result = self
            .upload_parts(local, key, &upload_id, total, cancel, progress)
            .await;
        let parts = match result {
            Ok(parts) => parts,
            Err(error) => {
                self.abort_multipart(key, &upload_id).await;
                return Err(error);
            }
        };

        let multipart = CompletedMultipartUpload::builder()
            .set_parts(Some(parts))
            .build();
        match self
            .client
            .complete_multipart_upload()
            .bucket(&self.bucket)
            .key(key)
            .upload_id(&upload_id)
            .multipart_upload(multipart)
            .send()
            .await
        {
            Ok(_) => Ok(()),
            Err(error) => {
                self.abort_multipart(key, &upload_id).await;
                if cancel.is_cancelled() {
                    Err(cancelled_error())
                } else {
                    Err(map_sdk_error(error))
                }
            }
        }
    }

    async fn upload_parts(
        &self,
        local: &Path,
        key: &str,
        upload_id: &str,
        total: u64,
        cancel: &CancellationToken,
        progress: &ProgressFn,
    ) -> Result<Vec<CompletedPart>, AppError> {
        let mut parts = Vec::new();
        let mut offset = 0u64;
        let mut part_number = 1i32;
        let mut uploaded = 0u64;

        while offset < total {
            if cancel.is_cancelled() {
                return Err(cancelled_error());
            }

            let length = std::cmp::min(PART_SIZE, total - offset);
            let file = tokio::fs::File::open(local)
                .await
                .map_err(map_upload_io_error)?;
            let body = ByteStream::read_from()
                .file(file)
                .offset(offset)
                .length(Length::Exact(length))
                .build()
                .await
                .map_err(|error| {
                    AppError::new(error_code::TRANSFER_FAILED, "读取本地文件失败", true)
                        .with_detail(error.to_string())
                })?;

            let send = self
                .client
                .upload_part()
                .bucket(&self.bucket)
                .key(key)
                .upload_id(upload_id)
                .part_number(part_number)
                .body(body)
                .send();

            let output = match tokio::select! {
                result = send => result,
                _ = cancel.cancelled() => return Err(cancelled_error()),
            } {
                Ok(output) => output,
                Err(error) => {
                    if cancel.is_cancelled() {
                        return Err(cancelled_error());
                    }
                    return Err(map_sdk_error(error));
                }
            };

            let etag = output
                .e_tag()
                .ok_or_else(|| {
                    AppError::new(
                        error_code::INTERNAL_ERROR,
                        "Multipart Upload 响应缺少 ETag",
                        false,
                    )
                })?
                .to_string();
            parts.push(
                CompletedPart::builder()
                    .part_number(part_number)
                    .e_tag(etag)
                    .build(),
            );

            uploaded += length;
            progress(uploaded);
            offset += length;
            part_number += 1;
        }

        Ok(parts)
    }

    async fn abort_multipart(&self, key: &str, upload_id: &str) {
        if let Err(error) = self
            .client
            .abort_multipart_upload()
            .bucket(&self.bucket)
            .key(key)
            .upload_id(upload_id)
            .send()
            .await
        {
            tracing::warn!(
                error = %error,
                "failed to abort multipart upload; diagnostic only"
            );
        }
    }
}

fn map_bucket_probe_error(error: AppError) -> AppError {
    if error.code == error_code::OBJECT_NOT_FOUND {
        AppError::new(
            error_code::BUCKET_NOT_FOUND_OR_HIDDEN,
            "存储桶不存在或不可见",
            false,
        )
    } else {
        error
    }
}

fn cancelled_error() -> AppError {
    AppError::new(error_code::CANCELLED, "已取消传输", false)
}

fn map_stream_error(error: aws_smithy_types::byte_stream::error::Error) -> AppError {
    AppError::new(error_code::TRANSFER_FAILED, "读取下载数据失败", true)
        .with_detail(error.to_string())
}

fn map_download_io_error(error: std::io::Error) -> AppError {
    match error.kind() {
        ErrorKind::PermissionDenied => AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "没有权限写入下载文件",
            false,
        ),
        _ => {
            let message = error.to_string();
            let lower = message.to_lowercase();
            if error.kind() == ErrorKind::StorageFull
                || error.raw_os_error() == Some(112)
                || lower.contains("no space")
                || lower.contains("not enough space")
                || lower.contains("disk full")
            {
                AppError::new(error_code::LOCAL_DISK_FULL, "本地磁盘空间不足", false)
                    .with_detail(message)
            } else {
                AppError::new(error_code::TRANSFER_FAILED, "写入下载文件失败", true)
                    .with_detail(message)
            }
        }
    }
}

fn map_upload_io_error(error: std::io::Error) -> AppError {
    match error.kind() {
        ErrorKind::PermissionDenied => AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "没有权限读取本地文件",
            false,
        ),
        ErrorKind::NotFound => AppError::new(error_code::OBJECT_NOT_FOUND, "本地文件不存在", false),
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

fn format_datetime(value: &DateTime) -> String {
    chrono::DateTime::<chrono::Utc>::from_timestamp(value.secs(), value.subsec_nanos())
        .map(|datetime| datetime.to_rfc3339())
        .unwrap_or_default()
}

fn normalize_etag(value: &str) -> String {
    value.trim_matches('"').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::error_code;

    #[test]
    fn windows_disk_full_maps_to_local_disk_full() {
        let error = std::io::Error::from_raw_os_error(112);
        assert_eq!(
            map_download_io_error(error).code,
            error_code::LOCAL_DISK_FULL
        );
    }

    #[test]
    fn head_bucket_404_maps_to_bucket_not_found() {
        let mapped = map_bucket_probe_error(AppError::new(
            error_code::OBJECT_NOT_FOUND,
            "文件不存在",
            false,
        ));
        assert_eq!(mapped.code, error_code::BUCKET_NOT_FOUND_OR_HIDDEN);
    }

    #[test]
    fn permission_errors_map_to_local_permission_denied() {
        let error = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        assert_eq!(
            map_download_io_error(error).code,
            error_code::LOCAL_PERMISSION_DENIED
        );
    }
}
