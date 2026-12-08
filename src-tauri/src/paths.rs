use crate::error::{AppError, error_code};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

pub fn config_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path().app_config_dir().map_err(|error| {
        AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "无法获取应用配置目录",
            false,
        )
        .with_detail(error.to_string())
    })
}

pub fn cache_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    app.path().app_cache_dir().map_err(|error| {
        AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "无法获取应用缓存目录",
            false,
        )
        .with_detail(error.to_string())
    })
}

pub fn preview_dir(app: &AppHandle) -> Result<PathBuf, AppError> {
    let dir = cache_dir(app)?.join("previews");
    std::fs::create_dir_all(&dir).map_err(|error| {
        AppError::new(
            error_code::LOCAL_PERMISSION_DENIED,
            "无法创建预览缓存目录",
            false,
        )
        .with_detail(error.to_string())
    })?;
    Ok(dir)
}
