use crate::error::{AppError, error_code};
use serde::Serialize;

pub const TEXT_MAX_BYTES: u64 = 10 * 1024 * 1024;
pub const IMAGE_MAX_BYTES: u64 = 20 * 1024 * 1024;
pub const PDF_MAX_BYTES: u64 = 30 * 1024 * 1024;
pub const OFFICE_MAX_BYTES: u64 = 50 * 1024 * 1024;
pub const MEDIA_MAX_BYTES: u64 = 100 * 1024 * 1024;
pub const ARCHIVE_MAX_BYTES: u64 = 20 * 1024 * 1024;
pub const EMAIL_MAX_BYTES: u64 = 30 * 1024 * 1024;
pub const ARCHIVE_MAX_UNCOMPRESSED_BYTES: u64 = 100 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum PreviewKind {
    Image,
    Text,
    Pdf,
    Office,
    Media,
    Archive,
    Email,
}

pub fn max_bytes(kind: PreviewKind) -> u64 {
    match kind {
        PreviewKind::Image => IMAGE_MAX_BYTES,
        PreviewKind::Text => TEXT_MAX_BYTES,
        PreviewKind::Pdf => PDF_MAX_BYTES,
        PreviewKind::Office => OFFICE_MAX_BYTES,
        PreviewKind::Media => MEDIA_MAX_BYTES,
        PreviewKind::Archive => ARCHIVE_MAX_BYTES,
        PreviewKind::Email => EMAIL_MAX_BYTES,
    }
}

pub fn classify_preview(
    ext: &str,
    content_type: &str,
    magic: &[u8],
    size_bytes: u64,
) -> Result<PreviewKind, AppError> {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    let content_type = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();

    let kind = kind_for_extension(&ext).ok_or_else(unsupported)?;
    if size_bytes > max_bytes(kind) {
        return Err(too_large());
    }
    validate_mime(&ext, kind, &content_type)?;
    if !magic.is_empty() {
        validate_magic(&ext, kind, magic)?;
    }
    Ok(kind)
}

fn kind_for_extension(ext: &str) -> Option<PreviewKind> {
    match ext {
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "avif" => Some(PreviewKind::Image),
        "pdf" => Some(PreviewKind::Pdf),
        "txt" | "md" | "markdown" | "json" | "jsonc" | "json5" | "jsonl" | "ndjson" | "log"
        | "csv" | "tsv" | "yaml" | "yml" | "toml" | "ini" | "conf" | "properties" | "xml"
        | "html" | "htm" | "js" | "mjs" | "cjs" | "ts" | "tsx" | "jsx" | "vue" | "svelte"
        | "css" | "scss" | "less" | "py" | "go" | "rs" | "java" | "kt" | "kts" | "c" | "h"
        | "cpp" | "hpp" | "cs" | "php" | "rb" | "swift" | "scala" | "lua" | "r" | "dart" | "sh"
        | "bash" | "zsh" | "ps1" | "bat" | "cmd" | "sql" | "tf" | "tfvars" | "hcl" | "tex"
        | "latex" | "bib" | "gv" | "graphql" | "proto" => Some(PreviewKind::Text),
        "doc" | "docx" | "docm" | "dot" | "dotx" | "dotm" | "rtf" | "odt" | "fodt" | "wps"
        | "xls" | "xlsx" | "xlsm" | "xlsb" | "xlt" | "xltx" | "xltm" | "ods" | "fods"
        | "numbers" | "et" | "ppt" | "pptx" | "pptm" | "pps" | "ppsx" | "ppsm" | "potx"
        | "potm" | "odp" | "fodp" | "key" | "dps" => Some(PreviewKind::Office),
        "zip" | "tar" => Some(PreviewKind::Archive),
        "eml" | "msg" | "mbox" => Some(PreviewKind::Email),
        "mp4" | "webm" | "mov" | "m4v" | "ogv" | "mpg" | "mpeg" | "mp3" | "wav" | "ogg" | "oga"
        | "aac" | "m4a" | "flac" | "opus" | "weba" | "mkv" | "flv" | "avi" => {
            Some(PreviewKind::Media)
        }
        _ => None,
    }
}

/// True when the extension is in the classifier's known set. Use this as an
/// allow-list whenever a file name is built from a user-controlled key.
pub fn is_known_extension(ext: &str) -> bool {
    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    kind_for_extension(&ext).is_some()
}

fn validate_mime(ext: &str, kind: PreviewKind, content_type: &str) -> Result<(), AppError> {
    if content_type.is_empty() || content_type == "application/octet-stream" {
        return Ok(());
    }
    if kind != PreviewKind::Image && content_type.starts_with("image/") {
        return Err(unsupported());
    }
    if kind != PreviewKind::Pdf && content_type == "application/pdf" {
        return Err(unsupported());
    }

    match kind {
        PreviewKind::Image if content_type.starts_with("text/") => Err(unsupported()),
        PreviewKind::Pdf if content_type.starts_with("text/") => Err(unsupported()),
        PreviewKind::Text if is_office_mime(content_type) => Err(unsupported()),
        PreviewKind::Office
            if content_type.starts_with("text/")
                && !office_text_mime_allowed(ext, content_type) =>
        {
            Err(unsupported())
        }
        PreviewKind::Archive | PreviewKind::Media if content_type.starts_with("text/") => {
            Err(unsupported())
        }
        _ => Ok(()),
    }
}

fn office_text_mime_allowed(ext: &str, content_type: &str) -> bool {
    match ext {
        "rtf" => matches!(content_type, "text/rtf" | "text/plain"),
        "doc" | "dot" => matches!(content_type, "text/html" | "text/plain"),
        _ => false,
    }
}

fn is_office_mime(content_type: &str) -> bool {
    matches!(
        content_type,
        "application/msword"
            | "application/rtf"
            | "application/vnd.ms-works"
            | "application/vnd.ms-excel"
            | "application/vnd.ms-powerpoint"
            | "application/vnd.apple.numbers"
            | "application/vnd.apple.keynote"
    ) || content_type.starts_with("application/vnd.openxmlformats-officedocument.")
        || content_type.starts_with("application/vnd.ms-")
        || content_type.starts_with("application/vnd.oasis.opendocument.")
}

fn validate_magic(ext: &str, kind: PreviewKind, magic: &[u8]) -> Result<(), AppError> {
    let matches = match kind {
        PreviewKind::Image => {
            image_magic_matches(ext, magic) || detect_image_extension(ext, magic).is_some()
        }
        PreviewKind::Pdf => magic.starts_with(b"%PDF"),
        PreviewKind::Text => !magic.contains(&0),
        PreviewKind::Office => office_magic_matches(ext, magic),
        PreviewKind::Archive => match ext {
            "zip" => is_zip(magic),
            "tar" => magic.get(257..262) == Some(b"ustar".as_slice()),
            _ => true,
        },
        PreviewKind::Media | PreviewKind::Email => true,
    };
    if matches { Ok(()) } else { Err(unsupported()) }
}

fn office_magic_matches(ext: &str, magic: &[u8]) -> bool {
    match ext {
        "doc" | "dot" => is_ole(magic) || is_zip(magic) || is_rtf(magic) || is_html(magic),
        "rtf" => is_rtf(magic),
        "fodt" | "fods" | "fodp" => is_xml(magic),
        "xls" | "xlt" | "xlsb" | "ppt" | "pps" => is_ole(magic),
        "wps" | "et" | "dps" => is_zip(magic) || is_ole(magic),
        "numbers" | "key" => is_zip(magic),
        _ => is_zip(magic),
    }
}

fn is_ole(magic: &[u8]) -> bool {
    magic.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1])
}

fn is_zip(magic: &[u8]) -> bool {
    magic.starts_with(b"PK\x03\x04")
        || magic.starts_with(b"PK\x05\x06")
        || magic.starts_with(b"PK\x07\x08")
}

fn is_rtf(magic: &[u8]) -> bool {
    magic.starts_with(b"{\\rtf")
}

fn is_html(magic: &[u8]) -> bool {
    let magic = trim_leading_whitespace(magic.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(magic));
    starts_with_ignore_ascii_case(magic, b"<!doctype html")
        || starts_with_ignore_ascii_case(magic, b"<html")
}

fn is_xml(magic: &[u8]) -> bool {
    let magic = trim_leading_whitespace(magic.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(magic));
    magic.first() == Some(&b'<')
}

fn trim_leading_whitespace(mut bytes: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = bytes {
        if !first.is_ascii_whitespace() {
            break;
        }
        bytes = rest;
    }
    bytes
}

fn starts_with_ignore_ascii_case(bytes: &[u8], prefix: &[u8]) -> bool {
    bytes.len() >= prefix.len() && bytes[..prefix.len()].eq_ignore_ascii_case(prefix)
}

fn image_magic_matches(ext: &str, magic: &[u8]) -> bool {
    match ext {
        "png" => magic.starts_with(&[0x89, b'P', b'N', b'G']),
        "jpg" | "jpeg" => magic.starts_with(&[0xFF, 0xD8, 0xFF]),
        "webp" => magic.starts_with(b"RIFF") && magic.get(8..12) == Some(b"WEBP".as_slice()),
        "gif" => magic.starts_with(b"GIF87a") || magic.starts_with(b"GIF89a"),
        "bmp" => magic.starts_with(b"BM"),
        "avif" => is_avif(magic),
        _ => false,
    }
}

/// Returns the real extension when the bytes are a known image format that
/// does not match the claimed extension (for example a WebP payload stored as
/// `.png`). Returns `None` when the extension is already correct or the bytes
/// are not a known image.
pub fn detect_image_extension(ext: &str, magic: &[u8]) -> Option<&'static str> {
    const IMAGE_EXTENSIONS: [&str; 6] = ["png", "jpg", "webp", "gif", "bmp", "avif"];

    let ext = ext.trim_start_matches('.').to_ascii_lowercase();
    if image_magic_matches(&ext, magic) {
        return None;
    }
    IMAGE_EXTENSIONS
        .into_iter()
        .find(|candidate| image_magic_matches(candidate, magic))
}

/// Accepts AVIF when any brand in the `ftyp` box is a still-image (`avif`) or
/// sequence (`avis`) brand, covering files whose major brand is `mif1`.
fn is_avif(magic: &[u8]) -> bool {
    if magic.len() < 12 || magic.get(4..8) != Some(b"ftyp".as_slice()) {
        return false;
    }
    let declared = u32::from_be_bytes([magic[0], magic[1], magic[2], magic[3]]) as usize;
    let end = if declared == 0 {
        magic.len()
    } else {
        declared.min(magic.len())
    };
    let (brands, _) = magic
        .get(8..end.max(8))
        .unwrap_or_default()
        .as_chunks::<4>();
    brands
        .iter()
        .any(|brand| brand == b"avif" || brand == b"avis")
}

fn unsupported() -> AppError {
    AppError::new(error_code::PREVIEW_UNSUPPORTED, "暂不支持预览此文件", false)
}

fn too_large() -> AppError {
    AppError::new(
        error_code::PREVIEW_TOO_LARGE,
        "文件较大，暂不支持在线预览",
        false,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::error_code;

    #[test]
    fn classifies_supported_types_and_rejects_unsupported() {
        assert_eq!(
            classify_preview("png", "image/png", b"\x89PNG\r\n", 1024).unwrap(),
            PreviewKind::Image
        );
        assert_eq!(
            classify_preview("txt", "text/plain", b"hello", 1024).unwrap(),
            PreviewKind::Text
        );
        assert_eq!(
            classify_preview("pdf", "application/pdf", b"%PDF-1.7", 1024).unwrap(),
            PreviewKind::Pdf
        );
        assert_eq!(
            classify_preview("html", "text/html", b"<!doctype html><html>", 1024).unwrap(),
            PreviewKind::Text
        );
        assert_eq!(
            classify_preview("htm", "", b"<html>", 1024).unwrap(),
            PreviewKind::Text
        );
        assert_eq!(
            classify_preview("txt", "text/plain", b"", TEXT_MAX_BYTES).unwrap(),
            PreviewKind::Text
        );
        assert_eq!(
            classify_preview("txt", "text/plain", b"", TEXT_MAX_BYTES + 1)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );
        assert_eq!(
            classify_preview("png", "image/png", b"not-png", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
    }

    #[test]
    fn rejects_extension_content_type_conflicts() {
        assert_eq!(
            classify_preview("txt", "image/png", b"hello", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("pdf", "text/html", b"%PDF-1.7", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
    }

    #[test]
    fn classifies_added_image_and_video_formats() {
        let cases: &[(&str, &str, &[u8], PreviewKind)] = &[
            ("gif", "image/gif", b"GIF89a", PreviewKind::Image),
            (
                "bmp",
                "image/bmp",
                b"BM\x36\x00\x00\x00",
                PreviewKind::Image,
            ),
            (
                "avif",
                "image/avif",
                b"\x00\x00\x00\x1cftypavif\x00\x00\x00\x00",
                PreviewKind::Image,
            ),
            ("mkv", "video/x-matroska", b"", PreviewKind::Media),
            ("flv", "video/x-flv", b"FLV\x01", PreviewKind::Media),
            (
                "avi",
                "video/x-msvideo",
                b"RIFF\x00\x00\x00\x00AVI ",
                PreviewKind::Media,
            ),
        ];
        for (ext, mime, magic, kind) in cases {
            assert_eq!(
                classify_preview(ext, mime, magic, 1024).unwrap(),
                *kind,
                "{ext}"
            );
        }
    }

    #[test]
    fn rejects_bad_magic_for_added_image_formats() {
        for (ext, magic) in [
            ("gif", b"not-a-gif".as_slice()),
            ("bmp", b"XX\x36\x00".as_slice()),
            ("avif", b"\x00\x00\x00\x1cftypmp42".as_slice()),
        ] {
            assert_eq!(
                classify_preview(ext, "image/avif", magic, 1024)
                    .unwrap_err()
                    .code,
                error_code::PREVIEW_UNSUPPORTED,
                "{ext}"
            );
        }
    }

    #[test]
    fn accepts_avif_with_compatible_brand() {
        let magic = b"\x00\x00\x00\x18ftypmif1\x00\x00\x00\x00avif";
        assert_eq!(
            classify_preview("avif", "image/avif", magic, 1024).unwrap(),
            PreviewKind::Image
        );
    }

    #[test]
    fn classifies_extended_preview_formats() {
        let cases: &[(&str, &str, &[u8], PreviewKind)] = &[
            (
                "docx",
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
                b"PK\x03\x04",
                PreviewKind::Office,
            ),
            (
                "doc",
                "application/msword",
                b"\xD0\xCF\x11\xE0\xA1\xB1\x1A\xE1",
                PreviewKind::Office,
            ),
            ("rtf", "text/rtf", b"{\\rtf1", PreviewKind::Office),
            (
                "xlsx",
                "application/octet-stream",
                b"PK\x03\x04",
                PreviewKind::Office,
            ),
            ("pptx", "", b"PK\x03\x04", PreviewKind::Office),
            ("md", "text/markdown", b"# title", PreviewKind::Text),
            (
                "ts",
                "application/typescript",
                b"export {}",
                PreviewKind::Text,
            ),
            (
                "zip",
                "application/zip",
                b"PK\x03\x04",
                PreviewKind::Archive,
            ),
            ("tar", "application/x-tar", b"", PreviewKind::Archive),
            (
                "eml",
                "text/plain",
                b"From: a@example.com",
                PreviewKind::Email,
            ),
            (
                "mbox",
                "application/mbox",
                b"From a@example.com",
                PreviewKind::Email,
            ),
            ("mp4", "video/mp4", b"", PreviewKind::Media),
            ("mp3", "audio/mpeg", b"", PreviewKind::Media),
        ];
        for (ext, mime, magic, kind) in cases {
            assert_eq!(
                classify_preview(ext, mime, magic, 1024).unwrap(),
                *kind,
                "{ext}"
            );
        }
    }

    #[test]
    fn applies_mime_exceptions_and_rejects_conflicts() {
        assert_eq!(
            classify_preview("eml", "text/plain", b"", 1024).unwrap(),
            PreviewKind::Email
        );
        assert_eq!(
            classify_preview("doc", "text/html", b"<html>", 1024).unwrap(),
            PreviewKind::Office
        );
        assert_eq!(
            classify_preview("rtf", "application/rtf", b"{\\rtf1", 1024).unwrap(),
            PreviewKind::Office
        );
        assert_eq!(
            classify_preview("docx", "text/plain", b"PK\x03\x04", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("mp4", "text/plain", b"", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
    }

    #[test]
    fn known_extensions_are_normalized() {
        assert!(is_known_extension("png"));
        assert!(is_known_extension(".PNG"));
        assert!(is_known_extension("PDF"));
        assert!(!is_known_extension("exe"));
        assert!(!is_known_extension(""));
        assert!(!is_known_extension("b\\c"));
    }

    #[test]
    fn accepts_images_whose_bytes_are_another_known_image_format() {
        let webp = b"RIFF\x00\x00\x00\x00WEBP";
        assert_eq!(
            classify_preview("png", "image/png", webp, 1024).unwrap(),
            PreviewKind::Image
        );
        assert_eq!(detect_image_extension("png", webp), Some("webp"));

        let png = b"\x89PNG\r\n\x1a\n";
        assert_eq!(
            classify_preview("jpg", "image/jpeg", png, 1024).unwrap(),
            PreviewKind::Image
        );
        assert_eq!(detect_image_extension("jpg", png), Some("png"));
    }

    #[test]
    fn rejects_images_whose_bytes_are_not_an_image() {
        assert_eq!(
            classify_preview("png", "image/png", b"<!doctype html>", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(detect_image_extension("png", b"<!doctype html>"), None);
    }

    #[test]
    fn rejects_bad_magic_nul_and_oversize() {
        assert_eq!(
            classify_preview("docx", "", b"not-a-zip", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("zip", "", b"not-a-zip", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("tar", "", b"not-a-tar", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("txt", "text/plain", b"abc\0def", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("html", "text/html", b"<html>\0", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("svg", "image/svg+xml", b"<svg>", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
        assert_eq!(
            classify_preview("pptx", "", b"PK\x03\x04", OFFICE_MAX_BYTES + 1)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );
        assert_eq!(
            classify_preview("mp4", "", b"", MEDIA_MAX_BYTES + 1)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );
        assert_eq!(
            classify_preview("zip", "", b"", ARCHIVE_MAX_BYTES + 1)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );
    }
}
