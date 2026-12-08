use serde::Serialize;
use std::fmt;

pub mod error_code {
    pub const INVALID_CONFIG: &str = "INVALID_CONFIG";
    pub const NETWORK_UNREACHABLE: &str = "NETWORK_UNREACHABLE";
    pub const TLS_ERROR: &str = "TLS_ERROR";
    pub const AUTH_FAILED: &str = "AUTH_FAILED";
    pub const CLOCK_SKEW: &str = "CLOCK_SKEW";
    pub const ACCESS_DENIED: &str = "ACCESS_DENIED";
    pub const BUCKET_NOT_FOUND_OR_HIDDEN: &str = "BUCKET_NOT_FOUND_OR_HIDDEN";
    pub const BUCKET_ALREADY_EXISTS: &str = "BUCKET_ALREADY_EXISTS";
    pub const BUCKET_NOT_EMPTY: &str = "BUCKET_NOT_EMPTY";
    pub const DIRECTORY_NOT_EMPTY: &str = "DIRECTORY_NOT_EMPTY";
    pub const OBJECT_NOT_FOUND: &str = "OBJECT_NOT_FOUND";
    pub const OBJECT_ARCHIVED: &str = "OBJECT_ARCHIVED";
    pub const OBJECT_CONFLICT: &str = "OBJECT_CONFLICT";
    pub const LOCAL_PERMISSION_DENIED: &str = "LOCAL_PERMISSION_DENIED";
    pub const LOCAL_PATH_INVALID: &str = "LOCAL_PATH_INVALID";
    pub const LOCAL_DISK_FULL: &str = "LOCAL_DISK_FULL";
    pub const CANCELLED: &str = "CANCELLED";
    pub const TRANSFER_FAILED: &str = "TRANSFER_FAILED";
    pub const PREVIEW_UNSUPPORTED: &str = "PREVIEW_UNSUPPORTED";
    pub const PREVIEW_TOO_LARGE: &str = "PREVIEW_TOO_LARGE";
    pub const INTERNAL_ERROR: &str = "INTERNAL_ERROR";
    pub const CONFIG_DB_ERROR: &str = "CONFIG_DB_ERROR";
    pub const LIST_BUCKETS_UNSUPPORTED: &str = "LIST_BUCKETS_UNSUPPORTED";
    pub const TASKS_ACTIVE: &str = "TASKS_ACTIVE";
}

/// Error shape shared with the webview: `{ code, message, retryable, detail? }`.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppError {
    pub code: String,
    pub message: String,
    pub retryable: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>, retryable: bool) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
            retryable,
            detail: None,
        }
    }

    pub fn with_detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.message)
    }
}

impl std::error::Error for AppError {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_camel_case_and_omits_missing_detail() {
        let error = AppError::new(error_code::INVALID_CONFIG, "配置无效", false);
        let json = serde_json::to_value(error).unwrap();

        assert_eq!(json["code"], "INVALID_CONFIG");
        assert_eq!(json["message"], "配置无效");
        assert_eq!(json["retryable"], false);
        assert!(json.get("detail").is_none());
    }

    #[test]
    fn includes_detail_when_present() {
        let error = AppError::new(error_code::NETWORK_UNREACHABLE, "无法连接", true)
            .with_detail("dns lookup failed");
        let json = serde_json::to_value(error).unwrap();

        assert_eq!(json["detail"], "dns lookup failed");
    }
}
