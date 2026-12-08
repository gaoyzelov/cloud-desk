use crate::error::{AppError, error_code};
use std::path::{Path, PathBuf};
use uuid::Uuid;

pub fn part_path_for(target: &Path) -> PathBuf {
    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    parent.join(format!(".clouddesk-{}.part", Uuid::new_v4()))
}

pub fn safe_replace(part: &Path, target: &Path, overwrite: bool) -> Result<(), AppError> {
    if !target.exists() {
        return std::fs::rename(part, target).map_err(map_replace_error);
    }
    if !target.is_file() {
        return Err(AppError::new(
            error_code::INVALID_CONFIG,
            "下载目标不是普通文件",
            false,
        ));
    }
    if !overwrite {
        return Err(AppError::new(
            error_code::OBJECT_CONFLICT,
            "目标文件已存在",
            false,
        ));
    }

    let parent = target
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let backup = parent.join(format!(".clouddesk-{}.bak", Uuid::new_v4()));

    std::fs::rename(target, &backup).map_err(map_replace_error)?;
    match std::fs::rename(part, target) {
        Ok(()) => {
            let _ = std::fs::remove_file(&backup);
            Ok(())
        }
        Err(error) => {
            let _ = std::fs::rename(&backup, target);
            Err(map_replace_error(error))
        }
    }
}

fn map_replace_error(error: std::io::Error) -> AppError {
    let code = if error.kind() == std::io::ErrorKind::PermissionDenied {
        error_code::LOCAL_PERMISSION_DENIED
    } else {
        error_code::TRANSFER_FAILED
    };
    AppError::new(code, "无法保存下载文件", false).with_detail(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::error_code;
    use std::path::Path;

    #[tokio::test]
    async fn safe_replace_preserves_target_when_commit_fails() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("report.pdf");
        std::fs::write(&target, b"original").unwrap();
        let missing_part = dir.path().join(".clouddesk-missing.part");

        let error = safe_replace(&missing_part, &target, true).unwrap_err();

        assert_eq!(error.code, error_code::TRANSFER_FAILED);
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        assert!(!dir.path().join(".clouddesk-missing.part").exists());
    }

    #[test]
    fn part_path_is_in_same_directory_and_hidden_prefix() {
        let path = part_path_for(Path::new("C:/Users/me/Downloads/a.pdf"));
        assert_eq!(path.parent(), Some(Path::new("C:/Users/me/Downloads")));
        assert!(
            path.file_name()
                .unwrap()
                .to_string_lossy()
                .starts_with(".clouddesk-")
        );
    }

    #[test]
    fn refuses_to_overwrite_without_confirmation() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("report.pdf");
        let part = dir.path().join(".clouddesk-new.part");
        std::fs::write(&target, b"original").unwrap();
        std::fs::write(&part, b"new").unwrap();

        let error = safe_replace(&part, &target, false).unwrap_err();

        assert_eq!(error.code, error_code::OBJECT_CONFLICT);
        assert_eq!(std::fs::read(&target).unwrap(), b"original");
        assert!(part.exists());
    }

    #[test]
    fn replaces_existing_target_and_removes_backup() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("report.pdf");
        let part = part_path_for(&target);
        std::fs::write(&target, b"original").unwrap();
        std::fs::write(&part, b"new").unwrap();

        safe_replace(&part, &target, true).unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert!(!part.exists());
        let leftovers: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.file_name().to_string_lossy().to_string())
            .filter(|name| name.contains(".bak"))
            .collect();
        assert!(leftovers.is_empty());
    }

    #[test]
    fn moves_part_when_target_does_not_exist() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("report.pdf");
        let part = part_path_for(&target);
        std::fs::write(&part, b"new").unwrap();

        safe_replace(&part, &target, false).unwrap();

        assert_eq!(std::fs::read(&target).unwrap(), b"new");
        assert!(!part.exists());
    }
}
