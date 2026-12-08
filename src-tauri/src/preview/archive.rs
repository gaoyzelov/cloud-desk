use crate::error::{AppError, error_code};
use crate::preview::classify::ARCHIVE_MAX_UNCOMPRESSED_BYTES;
use std::fs::File;
use std::io::Read;
use std::path::Path;

pub fn ensure_archive_within_limit(path: &Path, extension: &str) -> Result<(), AppError> {
    ensure_within_limit_with(path, extension, ARCHIVE_MAX_UNCOMPRESSED_BYTES).map(|_| ())
}

/// Bounds OOXML/ODF documents, which are zip containers too. Legacy formats
/// (OLE, RTF, XHTML) are not zips and must not be rejected for failing to parse
/// as one.
pub fn ensure_office_within_limit(path: &Path) -> Result<(), AppError> {
    office_zip_total(path, ARCHIVE_MAX_UNCOMPRESSED_BYTES).map(|_| ())
}

fn office_zip_total(path: &Path, limit: u64) -> Result<u64, AppError> {
    let file = File::open(path).map_err(parse_error)?;
    if zip::ZipArchive::new(file).is_err() {
        return Ok(0);
    }
    zip_total(path, limit)
}

pub(crate) fn ensure_within_limit_with(
    path: &Path,
    extension: &str,
    limit: u64,
) -> Result<u64, AppError> {
    let total = match extension {
        "zip" => zip_total(path, limit)?,
        "tar" => tar_total(path)?,
        _ => 0,
    };
    if total > limit {
        return Err(too_large());
    }
    Ok(total)
}

fn zip_total(path: &Path, limit: u64) -> Result<u64, AppError> {
    let file = File::open(path).map_err(parse_error)?;
    let mut archive = zip::ZipArchive::new(file).map_err(parse_error)?;
    let mut total = 0u64;
    let mut buffer = [0u8; 64 * 1024];
    for index in 0..archive.len() {
        // Encrypted or unsupported compression entries cannot be streamed
        // without a password/codec. The first probe releases its borrow before
        // the raw-metadata fallback runs.
        if archive.by_index(index).is_ok() {
            let mut entry = archive.by_index(index).map_err(parse_error)?;
            loop {
                let read = entry.read(&mut buffer).map_err(parse_error)?;
                if read == 0 {
                    break;
                }
                total = total.checked_add(read as u64).ok_or_else(too_large)?;
                if total > limit {
                    return Err(too_large());
                }
            }
        } else {
            let entry = archive.by_index_raw(index).map_err(parse_error)?;
            total = total.checked_add(entry.size()).ok_or_else(too_large)?;
            if total > limit {
                return Err(too_large());
            }
        }
    }
    Ok(total)
}

fn tar_total(path: &Path) -> Result<u64, AppError> {
    let file = File::open(path).map_err(parse_error)?;
    let mut archive = tar::Archive::new(file);
    let entries = archive.entries().map_err(parse_error)?;
    let mut total = 0u64;
    for entry in entries {
        let entry = entry.map_err(parse_error)?;
        total = total.checked_add(entry.size()).ok_or_else(too_large)?;
    }
    Ok(total)
}

fn parse_error(error: impl std::fmt::Display) -> AppError {
    AppError::new(
        error_code::PREVIEW_UNSUPPORTED,
        "压缩包内容无法解析，请下载查看",
        false,
    )
    .with_detail(error.to_string())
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
    use std::io::Write;

    fn write_zip(path: &Path, entries: &[(&str, usize)]) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default();
        for (name, size) in entries {
            writer.start_file(*name, options).unwrap();
            writer.write_all(&vec![b'a'; *size]).unwrap();
        }
        writer.finish().unwrap();
    }

    fn write_deflated_zip(path: &Path, size: usize) {
        let file = std::fs::File::create(path).unwrap();
        let mut writer = zip::ZipWriter::new(file);
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        writer.start_file("data.bin", options).unwrap();
        writer.write_all(&vec![0u8; size]).unwrap();
        writer.finish().unwrap();
    }

    fn write_forged_size_zip(path: &Path) {
        write_deflated_zip(path, 64 * 1024);

        let mut bytes = std::fs::read(path).unwrap();
        let local = bytes
            .windows(4)
            .position(|window| window == b"PK\x03\x04")
            .unwrap();
        bytes[local + 22..local + 26].copy_from_slice(&8u32.to_le_bytes());
        let central = bytes
            .windows(4)
            .rposition(|window| window == b"PK\x01\x02")
            .unwrap();
        bytes[central + 24..central + 28].copy_from_slice(&8u32.to_le_bytes());
        std::fs::write(path, bytes).unwrap();
    }

    fn write_tar(path: &Path, entries: &[(&str, usize)]) {
        let file = std::fs::File::create(path).unwrap();
        let mut builder = tar::Builder::new(file);
        for (name, size) in entries {
            let data = vec![b'a'; *size];
            let mut header = tar::Header::new_gnu();
            header.set_size(data.len() as u64);
            header.set_mode(0o644);
            header.set_cksum();
            builder
                .append_data(&mut header, name, data.as_slice())
                .unwrap();
        }
        builder.finish().unwrap();
    }

    #[test]
    fn accepts_small_archives_and_rejects_over_limit() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("ok.zip");
        write_zip(&zip_path, &[("a.txt", 16)]);
        assert_eq!(ensure_within_limit_with(&zip_path, "zip", 32).unwrap(), 16);
        assert_eq!(
            ensure_within_limit_with(&zip_path, "zip", 8)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );

        let tar_path = dir.path().join("ok.tar");
        write_tar(&tar_path, &[("a.txt", 16)]);
        assert_eq!(ensure_within_limit_with(&tar_path, "tar", 32).unwrap(), 16);
        assert_eq!(
            ensure_within_limit_with(&tar_path, "tar", 8)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );
    }

    #[test]
    fn rejects_forged_declared_sizes() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("forged.zip");
        write_forged_size_zip(&path);
        let error = ensure_within_limit_with(&path, "zip", 1024).unwrap_err();
        assert_eq!(error.code, error_code::PREVIEW_UNSUPPORTED);
        assert!(
            error
                .detail
                .unwrap_or_default()
                .contains("declared uncompressed size")
        );
    }

    #[test]
    fn streams_deflated_entries_against_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("deflated.zip");
        write_deflated_zip(&path, 16 * 1024);
        assert_eq!(
            ensure_within_limit_with(&path, "zip", 32 * 1024).unwrap(),
            16 * 1024
        );
        assert_eq!(
            ensure_within_limit_with(&path, "zip", 8 * 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_TOO_LARGE
        );
    }

    #[test]
    fn bounds_zip_documents_and_ignores_other_office_files() {
        let dir = tempfile::tempdir().unwrap();

        let xlsx = dir.path().join("sheet.xlsx");
        write_deflated_zip(&xlsx, 16 * 1024);
        assert_eq!(office_zip_total(&xlsx, 32 * 1024).unwrap(), 16 * 1024);
        assert_eq!(
            office_zip_total(&xlsx, 1024).unwrap_err().code,
            error_code::PREVIEW_TOO_LARGE
        );

        let rtf = dir.path().join("legacy.rtf");
        std::fs::write(&rtf, b"{\\rtf1 hello}").unwrap();
        assert_eq!(office_zip_total(&rtf, 1024).unwrap(), 0);
    }

    #[test]
    fn rejects_malformed_archives() {
        let dir = tempfile::tempdir().unwrap();
        let zip_path = dir.path().join("bad.zip");
        std::fs::write(&zip_path, b"not a zip").unwrap();
        assert_eq!(
            ensure_within_limit_with(&zip_path, "zip", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );

        let tar_path = dir.path().join("bad.tar");
        std::fs::write(&tar_path, b"not a tar").unwrap();
        assert_eq!(
            ensure_within_limit_with(&tar_path, "tar", 1024)
                .unwrap_err()
                .code,
            error_code::PREVIEW_UNSUPPORTED
        );
    }
}
