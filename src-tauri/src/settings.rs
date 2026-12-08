use crate::error::{AppError, error_code};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub default_download_dir: Option<String>,
    pub close_to_tray: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            default_download_dir: None,
            close_to_tray: true,
        }
    }
}

/// Returns the download directory that must be re-checked on save. An
/// unchanged value is trusted so unrelated preferences stay editable after the
/// folder disappears.
pub fn download_dir_to_validate<'a>(
    next: Option<&'a str>,
    current: Option<&str>,
) -> Option<&'a str> {
    if next.is_some() && next != current {
        next
    } else {
        None
    }
}

pub fn validate_download_dir(dir: &str) -> Result<(), AppError> {
    let path = Path::new(dir);
    if !path.is_dir() {
        return Err(AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "默认下载目录不存在",
            false,
        ));
    }

    let probe = path.join(format!(".clouddesk-probe-{}", uuid::Uuid::new_v4()));
    match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
    {
        Ok(_) => {
            let _ = std::fs::remove_file(&probe);
            Ok(())
        }
        Err(error) => Err(AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "默认下载目录不可写",
            false,
        )
        .with_detail(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_no_longer_expose_concurrency() {
        let json = serde_json::to_value(AppSettings::default()).unwrap();
        assert!(json.get("concurrency").is_none());
        assert_eq!(json["closeToTray"], true);
    }

    #[test]
    fn unchanged_download_dir_skips_validation() {
        assert_eq!(
            download_dir_to_validate(Some("/missing/folder"), Some("/missing/folder")),
            None
        );
        assert_eq!(download_dir_to_validate(None, None), None);
        assert_eq!(download_dir_to_validate(None, Some("/old")), None);
        assert_eq!(
            download_dir_to_validate(Some("/new"), Some("/old")),
            Some("/new")
        );
        assert_eq!(download_dir_to_validate(Some("/new"), None), Some("/new"));
    }

    #[test]
    fn legacy_settings_json_still_loads() {
        // `concurrency` was removed from AppSettings; stale kv rows must keep
        // deserializing instead of failing the whole settings load.
        let loaded: AppSettings =
            serde_json::from_str(r#"{"defaultDownloadDir":null,"concurrency":3}"#).unwrap();
        assert!(loaded.close_to_tray);
    }

    #[test]
    fn download_dir_must_exist_and_be_writable() {
        let dir = tempfile::tempdir().unwrap();
        let valid = dir.path().to_string_lossy().to_string();

        assert!(validate_download_dir(&valid).is_ok());
        assert_eq!(
            validate_download_dir(&dir.path().join("missing").to_string_lossy())
                .unwrap_err()
                .code,
            error_code::LOCAL_PERMISSION_DENIED
        );
    }
}
