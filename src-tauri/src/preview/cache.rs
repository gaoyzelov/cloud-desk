use crate::preview::classify::is_known_extension;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use uuid::Uuid;

pub struct PreviewCache {
    dir: PathBuf,
    active: Mutex<HashMap<String, PathBuf>>,
}

impl PreviewCache {
    pub fn new(dir: impl AsRef<Path>) -> Self {
        let dir = dir.as_ref().to_path_buf();
        let _ = std::fs::create_dir_all(&dir);
        let cache = Self {
            dir,
            active: Mutex::new(HashMap::new()),
        };
        cache.cleanup_stale();
        cache
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    pub fn allocate(&self, extension: &str) -> (String, PathBuf) {
        let id = Uuid::new_v4().to_string();
        // The extension comes from a user-controlled object key. Only the
        // classifier's known set may reach the path: anything else could add
        // separators, drive letters, or dot segments and escape the cache dir.
        let extension = if is_known_extension(extension) {
            extension.trim_start_matches('.').to_ascii_lowercase()
        } else {
            "bin".to_string()
        };
        let path = self.dir.join(format!("{id}.{extension}"));
        (id, path)
    }

    pub fn insert(&self, id: String, path: PathBuf) {
        self.active.lock().unwrap().insert(id, path);
    }

    pub fn remove(&self, id: &str) -> Option<PathBuf> {
        let path = self.active.lock().unwrap().remove(id)?;
        let _ = std::fs::remove_file(&path);
        Some(path)
    }

    pub fn clear(&self) {
        let active: Vec<PathBuf> = self
            .active
            .lock()
            .unwrap()
            .drain()
            .map(|(_, path)| path)
            .collect();
        for path in active {
            let _ = std::fs::remove_file(path);
        }
        self.cleanup_stale();
    }

    pub fn cleanup_stale(&self) {
        let Ok(entries) = std::fs::read_dir(&self.dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn release_removes_cached_file() {
        let dir = tempfile::tempdir().unwrap();
        let cache = PreviewCache::new(dir.path());
        let (id, path) = cache.allocate("png");
        std::fs::write(&path, b"pixels").unwrap();
        cache.insert(id.clone(), path.clone());

        let removed = cache.remove(&id);

        assert_eq!(removed, Some(path.clone()));
        assert!(!path.exists());
    }

    #[test]
    fn clear_removes_registered_and_stale_files() {
        let dir = tempfile::tempdir().unwrap();
        let cache = PreviewCache::new(dir.path());
        let (id, path) = cache.allocate("pdf");
        std::fs::write(&path, b"pdf").unwrap();
        cache.insert(id, path.clone());
        let stale = dir.path().join("stale.png");
        std::fs::write(&stale, b"stale").unwrap();

        cache.clear();

        assert!(!path.exists());
        assert!(!stale.exists());
    }

    #[test]
    fn keeps_known_extensions_normalized() {
        let dir = tempfile::tempdir().unwrap();
        let cache = PreviewCache::new(dir.path());

        for (input, expected) in [("PNG", ".png"), (".pdf", ".pdf"), ("zip", ".zip")] {
            let (_, path) = cache.allocate(input);
            assert!(
                path.to_string_lossy().ends_with(expected),
                "{input} should keep {expected}"
            );
        }
    }

    #[test]
    fn replaces_unsafe_extensions_with_bin() {
        let dir = tempfile::tempdir().unwrap();
        let cache = PreviewCache::new(dir.path());

        for extension in ["../x", "b:c", "b\\c", "a/b", "", "exe"] {
            let (_, path) = cache.allocate(extension);
            assert_eq!(path.parent(), Some(dir.path()), "{extension} escaped");
            assert!(
                path.to_string_lossy().ends_with(".bin"),
                "{extension} should downgrade to .bin"
            );
        }
    }

    #[test]
    fn new_cache_cleans_previous_session_files() {
        let dir = tempfile::tempdir().unwrap();
        let stale = dir.path().join("old.png");
        std::fs::write(&stale, b"old").unwrap();

        let _cache = PreviewCache::new(dir.path());

        assert!(!stale.exists());
    }
}
