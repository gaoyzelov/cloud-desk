pub mod archive;
pub mod cache;
pub mod classify;

pub use archive::{ensure_archive_within_limit, ensure_office_within_limit};
pub use cache::PreviewCache;
pub use classify::{
    ARCHIVE_MAX_BYTES, ARCHIVE_MAX_UNCOMPRESSED_BYTES, EMAIL_MAX_BYTES, IMAGE_MAX_BYTES,
    MEDIA_MAX_BYTES, OFFICE_MAX_BYTES, PDF_MAX_BYTES, PreviewKind, TEXT_MAX_BYTES,
    classify_preview, detect_image_extension, max_bytes,
};
