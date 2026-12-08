use crate::connection::join_key;
use crate::storage::{EntryKind, FileEntry};
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub struct ObjectMeta {
    pub key: String,
    pub size_bytes: u64,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
}

impl ObjectMeta {
    pub fn file(
        key: impl Into<String>,
        size_bytes: u64,
        last_modified: impl Into<String>,
        etag: Option<impl Into<String>>,
    ) -> Self {
        Self {
            key: key.into(),
            size_bytes,
            last_modified: Some(last_modified.into()),
            etag: etag.map(Into::into),
        }
    }

    pub fn empty(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            size_bytes: 0,
            last_modified: None,
            etag: None,
        }
    }
}

pub fn entries_from_listing(
    prefix: &str,
    common: &[String],
    objects: &[ObjectMeta],
) -> Vec<FileEntry> {
    let mut entries = Vec::new();
    let mut seen = HashSet::new();

    for common_prefix in common {
        if !common_prefix.starts_with(prefix) {
            continue;
        }
        let name = common_prefix[prefix.len()..].trim_end_matches('/');
        if name.is_empty() || !seen.insert(common_prefix.clone()) {
            continue;
        }
        entries.push(FileEntry {
            key: common_prefix.clone(),
            name: name.to_string(),
            kind: EntryKind::Directory,
            size_bytes: None,
            last_modified: None,
            etag: None,
        });
    }

    let common_lookup: HashSet<&str> = common.iter().map(String::as_str).collect();
    for object in objects {
        let key = object.key.as_str();
        if key == prefix
            || key.ends_with('/')
            || common_lookup.contains(key)
            || !key.starts_with(prefix)
        {
            continue;
        }
        let name = &key[prefix.len()..];
        if name.is_empty() || name.contains('/') || !seen.insert(key.to_string()) {
            continue;
        }
        entries.push(FileEntry {
            key: key.to_string(),
            name: name.to_string(),
            kind: EntryKind::File,
            size_bytes: Some(object.size_bytes),
            last_modified: object.last_modified.clone(),
            etag: object.etag.clone(),
        });
    }

    entries
}

pub fn build_directory_key(prefix: &str, name: &str) -> String {
    format!("{}/", join_key(prefix, name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storage::EntryKind;

    #[test]
    fn merges_common_prefixes_and_objects() {
        let common = vec!["docs/2026/".to_string(), "docs/空目录/".to_string()];
        let objects = vec![
            ObjectMeta::file(
                "docs/readme.txt",
                2048,
                "2026-11-08T10:10:00Z",
                Some("etag1"),
            ),
            ObjectMeta::empty("docs/空目录/"),
            ObjectMeta::empty("docs/"),
        ];

        let entries = entries_from_listing("docs/", &common, &objects);

        assert_eq!(entries.len(), 3);
        assert_eq!(entries[0].name, "2026");
        assert_eq!(entries[0].kind, EntryKind::Directory);
        assert_eq!(entries[1].name, "空目录");
        assert_eq!(entries[2].name, "readme.txt");
        assert_eq!(entries[2].size_bytes, Some(2048));
    }

    #[test]
    fn directory_key_uses_zero_byte_placeholder() {
        assert_eq!(build_directory_key("docs/", "项目资料"), "docs/项目资料/");
        assert_eq!(build_directory_key("", "项目资料"), "项目资料/");
    }

    #[test]
    fn ignores_directory_placeholder_objects_at_current_level() {
        let objects = vec![ObjectMeta::empty("docs/")];
        assert!(entries_from_listing("docs/", &[], &objects).is_empty());
    }

    #[test]
    fn preserves_unicode_and_spaces_in_names() {
        let objects = vec![ObjectMeta::file(
            "docs/报告 2026.pdf",
            10,
            "2026-11-08T10:10:00Z",
            None::<String>,
        )];
        let entries = entries_from_listing("docs/", &[], &objects);
        assert_eq!(entries[0].name, "报告 2026.pdf");
        assert_eq!(entries[0].key, "docs/报告 2026.pdf");
    }
}
