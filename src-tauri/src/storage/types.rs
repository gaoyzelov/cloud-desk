use serde::Serialize;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    Directory,
    File,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileEntry {
    pub key: String,
    pub name: String,
    pub kind: EntryKind,
    pub size_bytes: Option<u64>,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListResult {
    pub prefix: String,
    pub entries: Vec<FileEntry>,
    pub next_continuation_token: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct HeadInfo {
    pub size_bytes: u64,
    pub last_modified: Option<String>,
    pub etag: Option<String>,
    pub content_type: Option<String>,
}

pub type ProgressFn = Arc<dyn Fn(u64) + Send + Sync>;
