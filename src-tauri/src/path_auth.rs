use crate::error::{AppError, error_code};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub struct PathAuthorizer {
    approved: HashSet<PathBuf>,
}

impl PathAuthorizer {
    pub fn approve(&mut self, path: &Path) -> Result<PathBuf, AppError> {
        let canonical = std::fs::canonicalize(path).map_err(|error| {
            AppError::new(
                error_code::LOCAL_PERMISSION_DENIED,
                "无法访问所选文件",
                false,
            )
            .with_detail(error.to_string())
        })?;
        if !canonical.is_file() {
            return Err(AppError::new(
                error_code::LOCAL_PATH_INVALID,
                "只能选择普通文件",
                false,
            ));
        }
        self.approved.insert(canonical.clone());
        Ok(canonical)
    }

    pub fn authorized_path(&self, path: &Path) -> Option<PathBuf> {
        let canonical = std::fs::canonicalize(path).ok()?;
        self.approved.contains(&canonical).then_some(canonical)
    }

    pub fn approve_target(&mut self, path: &Path) -> Result<PathBuf, AppError> {
        let parent = path.parent().ok_or_else(|| {
            AppError::new(
                error_code::LOCAL_PERMISSION_DENIED,
                "下载目标路径无效",
                false,
            )
        })?;
        let canonical_parent = std::fs::canonicalize(parent).map_err(|error| {
            AppError::new(error_code::LOCAL_PERMISSION_DENIED, "下载目录不存在", false)
                .with_detail(error.to_string())
        })?;
        let file_name = path.file_name().ok_or_else(|| {
            AppError::new(error_code::INVALID_CONFIG, "下载目标文件名无效", false)
        })?;
        let target = canonical_parent.join(file_name);
        if target.exists() && !target.is_file() {
            return Err(AppError::new(
                error_code::INVALID_CONFIG,
                "下载目标不是普通文件",
                false,
            ));
        }
        self.approved.insert(target.clone());
        Ok(target)
    }

    pub fn authorized_target(&self, path: &Path) -> Option<PathBuf> {
        let parent = std::fs::canonicalize(path.parent()?).ok()?;
        let target = parent.join(path.file_name()?);
        self.approved.contains(&target).then_some(target)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approves_existing_files_only() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("report.txt");
        std::fs::write(&file, b"hello").unwrap();

        let mut authorizer = PathAuthorizer::default();
        let approved = authorizer.approve(&file).unwrap();
        assert!(authorizer.authorized_path(&file).is_some());
        assert_eq!(approved, std::fs::canonicalize(&file).unwrap());

        assert!(authorizer.approve(dir.path()).is_err());
        assert!(
            authorizer
                .authorized_path(&dir.path().join("other.txt"))
                .is_none()
        );
    }

    #[test]
    fn dots_are_normalized_before_comparison() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("sub")).unwrap();
        let file = dir.path().join("report.txt");
        std::fs::write(&file, b"hello").unwrap();

        let mut authorizer = PathAuthorizer::default();
        authorizer.approve(&file).unwrap();

        let indirect = dir.path().join("sub").join("..").join("report.txt");
        assert_eq!(
            authorizer.authorized_path(&indirect),
            Some(std::fs::canonicalize(&file).unwrap())
        );
    }

    #[test]
    fn download_targets_are_normalized_before_comparison() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("download.pdf");
        let mut authorizer = PathAuthorizer::default();
        authorizer.approve_target(&target).unwrap();

        let indirect = dir.path().join(".").join("download.pdf");
        assert!(authorizer.authorized_target(&indirect).is_some());
    }

    #[test]
    fn approves_download_targets_that_do_not_exist_yet() {
        let dir = tempfile::tempdir().unwrap();
        let target = dir.path().join("download.pdf");
        let mut authorizer = PathAuthorizer::default();

        let approved = authorizer.approve_target(&target).unwrap();

        assert!(!approved.exists());
        assert_eq!(authorizer.authorized_target(&target), Some(approved));
        assert!(
            authorizer
                .authorized_target(&dir.path().join("other.pdf"))
                .is_none()
        );
    }
}
