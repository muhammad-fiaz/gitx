//! Utility functions for downloading, checksum verification, and archive extraction.

use std::fs::{self, File};
use std::io::{self, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result};
use futures_util::StreamExt;
use sha2::{Digest, Sha256};

use crate::common::FileOps;
use crate::error::GitxError;
use crate::url_handler::ArchiveFormat;

/// Download a file from a URL to a local path with progress display.
pub async fn download_file(url: &str, target_path: &Path, quiet: bool) -> Result<()> {
    if !quiet {
        println!("Downloading: {}", url);
    }

    let client = reqwest::Client::builder()
        .user_agent("gitx/0.0.0")
        .build()
        .with_context(|| "Failed to create HTTP client")?;

    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| GitxError::DownloadFailed {
            url: url.to_string(),
            reason: e.to_string(),
        })?;

    if !response.status().is_success() {
        return Err(GitxError::DownloadFailed {
            url: url.to_string(),
            reason: format!("HTTP {}", response.status()),
        }
        .into());
    }

    let total_size = response.content_length();

    if let Some(parent) = target_path.parent() {
        FileOps::ensure_dir(parent)?;
    }

    let mut file = File::create(target_path)
        .with_context(|| format!("Failed to create file: {:?}", target_path))?;

    let mut downloaded: u64 = 0;
    let mut stream = response.bytes_stream();

    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| GitxError::DownloadFailed {
            url: url.to_string(),
            reason: e.to_string(),
        })?;

        file.write_all(&chunk)?;
        downloaded += chunk.len() as u64;

        if !quiet {
            if let Some(total) = total_size {
                let percent = (downloaded as f64 / total as f64 * 100.0) as u32;
                print!("\rDownloading... {}%", percent);
                io::stdout().flush()?;
            }
        }
    }

    if !quiet {
        println!("\rDownload complete: {:?}", target_path);
    }

    Ok(())
}

/// Verify SHA256 checksum of a file.
pub fn verify_checksum(file_path: &Path, expected: &str, quiet: bool) -> Result<()> {
    if !quiet {
        println!("Verifying checksum...");
    }

    let actual = calculate_checksum(file_path)?;

    if actual.to_lowercase() != expected.to_lowercase() {
        return Err(GitxError::ChecksumMismatch {
            filename: file_path
                .file_name()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "unknown".to_string()),
            expected: expected.to_string(),
            actual,
        }
        .into());
    }

    if !quiet {
        println!("Checksum verified.");
    }

    Ok(())
}

/// Calculate SHA256 checksum of a file.
pub fn calculate_checksum(file_path: &Path) -> Result<String> {
    let file =
        File::open(file_path).with_context(|| format!("Failed to open file: {:?}", file_path))?;

    let mut reader = BufReader::new(file);
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 8192];

    loop {
        let bytes_read = reader.read(&mut buffer)?;
        if bytes_read == 0 {
            break;
        }
        hasher.update(&buffer[..bytes_read]);
    }

    Ok(hex::encode(hasher.finalize()))
}

/// Extract an archive to a target directory.
pub fn extract_archive(
    archive_path: &Path,
    target_dir: &Path,
    format: &ArchiveFormat,
    quiet: bool,
) -> Result<()> {
    if !quiet {
        println!("Extracting archive to: {:?}", target_dir);
    }

    FileOps::ensure_dir(target_dir)?;

    // Check if format requires external tool
    if format.requires_external_tool() {
        return extract_with_external_tool(archive_path, target_dir, format, quiet);
    }

    match format {
        ArchiveFormat::TarGz => extract_tar_gz(archive_path, target_dir),
        ArchiveFormat::TarXz => extract_tar_xz(archive_path, target_dir),
        ArchiveFormat::TarBz2 => extract_tar_bz2(archive_path, target_dir),
        ArchiveFormat::Tar => extract_tar(archive_path, target_dir),
        ArchiveFormat::Zip => extract_zip(archive_path, target_dir),
        ArchiveFormat::Gz => extract_gz(archive_path, target_dir),
        ArchiveFormat::Xz => extract_xz(archive_path, target_dir),
        ArchiveFormat::Bz2 => extract_bz2(archive_path, target_dir),
        _ => {
            return Err(anyhow::anyhow!("Unsupported archive format: {:?}", format));
        }
    }?;

    if !quiet {
        println!("Extraction complete.");
    }

    Ok(())
}

/// Extract using external tools (7z, unrar, zstd).
fn extract_with_external_tool(
    archive_path: &Path,
    target_dir: &Path,
    format: &ArchiveFormat,
    quiet: bool,
) -> Result<()> {
    let cmd = format
        .external_command()
        .ok_or_else(|| anyhow::anyhow!("No external command for format: {:?}", format))?;

    let args: Vec<String> = match format {
        ArchiveFormat::SevenZ => {
            vec![
                "x".to_string(),
                "-o".to_string() + &target_dir.to_string_lossy(),
                archive_path.to_string_lossy().to_string(),
            ]
        }
        ArchiveFormat::Rar => {
            vec![
                "x".to_string(),
                archive_path.to_string_lossy().to_string(),
                target_dir.to_string_lossy().to_string(),
            ]
        }
        ArchiveFormat::TarZst => {
            // First decompress with zstd, then extract tar
            let tar_path = target_dir.join("archive.tar");
            let status = Command::new("zstd")
                .args([
                    "-d",
                    &archive_path.to_string_lossy(),
                    "-o",
                    &tar_path.to_string_lossy(),
                ])
                .status()
                .with_context(|| format!("Failed to run zstd for: {:?}", archive_path))?;

            if !status.success() {
                return Err(anyhow::anyhow!("zstd decompression failed"));
            }

            extract_tar(&tar_path, target_dir)?;
            fs::remove_file(&tar_path)?;
            return Ok(());
        }
        _ => return Err(anyhow::anyhow!("Unsupported external format: {:?}", format)),
    };

    if !quiet {
        println!("Using external tool: {}", cmd);
    }

    let status = Command::new(cmd)
        .args(&args)
        .status()
        .with_context(|| format!("Failed to run {}", cmd))?;

    if !status.success() {
        return Err(anyhow::anyhow!("{} extraction failed", cmd));
    }

    Ok(())
}

fn extract_tar_gz(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(target_dir)
        .with_context(|| "Failed to extract tar.gz archive")
}

fn extract_tar_xz(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let decoder = xz2::read::XzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(target_dir)
        .with_context(|| "Failed to extract tar.xz archive")
}

fn extract_tar_bz2(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let decoder = bzip2::read::BzDecoder::new(file);
    let mut archive = tar::Archive::new(decoder);
    archive
        .unpack(target_dir)
        .with_context(|| "Failed to extract tar.bz2 archive")
}

fn extract_tar(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut archive = tar::Archive::new(file);
    archive
        .unpack(target_dir)
        .with_context(|| "Failed to extract tar archive")
}

fn extract_zip(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut archive = zip::ZipArchive::new(file).with_context(|| "Failed to read zip archive")?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let outpath = match file.enclosed_name() {
            Some(path) => target_dir.join(path),
            None => continue,
        };

        if file.name().ends_with('/') {
            fs::create_dir_all(&outpath)?;
        } else {
            if let Some(parent) = outpath.parent() {
                if !parent.exists() {
                    FileOps::ensure_dir(parent)?;
                }
            }
            let mut outfile = File::create(&outpath)?;
            io::copy(&mut file, &mut outfile)?;
        }

        if let Some(mode) = file.unix_mode() {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&outpath, fs::Permissions::from_mode(mode))?;
            }
            #[cfg(not(unix))]
            {
                // On windows, if mode indicates executable, maybe we can try?
                // But generally zip stores unix mode.
                // For now, if it looks executable (0o111), we could use make_executable
                if mode & 0o111 != 0 {
                    let _ = FileOps::make_executable(&outpath);
                }
            }
        }
    }

    Ok(())
}

fn extract_gz(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut decoder = flate2::read::GzDecoder::new(file);

    // Get output filename from archive path
    let filename = archive_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());

    let output_path = target_dir.join(&filename);
    let mut output = File::create(&output_path)?;

    io::copy(&mut decoder, &mut output).with_context(|| "Failed to extract gz archive")?;

    Ok(())
}

fn extract_xz(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut decoder = xz2::read::XzDecoder::new(file);

    let filename = archive_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());

    let output_path = target_dir.join(&filename);
    let mut output = File::create(&output_path)?;

    io::copy(&mut decoder, &mut output).with_context(|| "Failed to extract xz archive")?;

    Ok(())
}

fn extract_bz2(archive_path: &Path, target_dir: &Path) -> Result<()> {
    let file = File::open(archive_path)?;
    let mut decoder = bzip2::read::BzDecoder::new(file);

    let filename = archive_path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "output".to_string());

    let output_path = target_dir.join(&filename);
    let mut output = File::create(&output_path)?;

    io::copy(&mut decoder, &mut output).with_context(|| "Failed to extract bz2 archive")?;

    Ok(())
}

/// Find a binary file in an extracted directory.
pub fn find_binary(extract_dir: &Path, binary_name: &str, is_windows: bool) -> Result<PathBuf> {
    let binary_filename = if is_windows {
        format!("{}.exe", binary_name)
    } else {
        binary_name.to_string()
    };

    // Direct path
    let direct_path = extract_dir.join(&binary_filename);
    if direct_path.exists() {
        return Ok(direct_path);
    }

    // Check for single subdirectory (common in GitHub releases)
    let entries: Vec<_> = fs::read_dir(extract_dir)?.filter_map(|e| e.ok()).collect();

    if entries.len() == 1 && entries[0].file_type()?.is_dir() {
        let subdir = entries[0].path();

        // Check subdir root
        let subdir_path = subdir.join(&binary_filename);
        if subdir_path.exists() {
            return Ok(subdir_path);
        }

        // Check subdir/bin
        let bin_path = subdir.join("bin").join(&binary_filename);
        if bin_path.exists() {
            return Ok(bin_path);
        }
    }

    // Check extract_dir/bin
    let bin_path = extract_dir.join("bin").join(&binary_filename);
    if bin_path.exists() {
        return Ok(bin_path);
    }

    // Recursive search (with depth limit)
    if let Some(found) = find_file_recursive(extract_dir, &binary_filename, 3) {
        return Ok(found);
    }

    // Try without extension on Unix
    if !is_windows {
        if let Some(found) = find_file_recursive(extract_dir, binary_name, 3) {
            return Ok(found);
        }
    }

    Err(GitxError::BinaryNotFound(binary_filename).into())
}

fn find_file_recursive(dir: &Path, filename: &str, max_depth: usize) -> Option<PathBuf> {
    if max_depth == 0 {
        return None;
    }

    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name() {
                    if name.to_string_lossy() == filename {
                        return Some(path);
                    }
                }
            } else if path.is_dir() {
                if let Some(found) = find_file_recursive(&path, filename, max_depth - 1) {
                    return Some(found);
                }
            }
        }
    }

    None
}

/// Copy a binary to the installation directory.
pub fn copy_binary(
    source: &Path,
    install_dir: &Path,
    binary_name: &str,
    is_windows: bool,
) -> Result<PathBuf> {
    FileOps::ensure_dir(install_dir)?;

    let binary_filename = if is_windows {
        format!("{}.exe", binary_name)
    } else {
        binary_name.to_string()
    };

    let target_path = install_dir.join(&binary_filename);

    // Use copy_with_progress for consistency, but quiet=true since it's an internal copy
    FileOps::copy_with_progress(source, &target_path, true)?;

    FileOps::make_executable(&target_path)?;

    Ok(target_path)
}

/// Get file size in human-readable format.
#[allow(dead_code)]
pub fn human_readable_size(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;

    if bytes >= GB {
        format!("{:.2} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.2} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.2} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_calculate_checksum() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "hello world").unwrap();

        let checksum = calculate_checksum(&test_file).unwrap();
        assert_eq!(
            checksum,
            "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9"
        );
    }

    #[test]
    fn test_verify_checksum_success() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "hello world").unwrap();

        let expected = "b94d27b9934d3e08a52e52d7da7dabfac484efe37a5380ee9088f7ace2efcde9";
        verify_checksum(&test_file, expected, true).unwrap();
    }

    #[test]
    fn test_verify_checksum_failure() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let test_file = temp_dir.path().join("test.txt");
        fs::write(&test_file, "hello world").unwrap();

        let wrong_checksum = "0000000000000000000000000000000000000000000000000000000000000000";
        let result = verify_checksum(&test_file, wrong_checksum, true);
        assert!(result.is_err());
    }

    #[test]
    fn test_human_readable_size() {
        assert_eq!(human_readable_size(500), "500 B");
        assert_eq!(human_readable_size(1024), "1.00 KB");
        assert_eq!(human_readable_size(1024 * 1024), "1.00 MB");
        assert_eq!(human_readable_size(1024 * 1024 * 1024), "1.00 GB");
    }
}
