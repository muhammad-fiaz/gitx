//! Error types for gitx operations.
//!
//! Provides custom error types with detailed messages for user-friendly error reporting.

use thiserror::Error;

/// Custom error types for gitx operations.
#[derive(Error, Debug)]
pub enum GitxError {
    /// Manifest file not found in repository.
    #[error(
        "Manifest file not found.\nThis repository is not a valid gitx package.\n\nExpected one of:\n  - gitx.toml\n  - .gitx.toml\n\nat the repository root."
    )]
    ManifestNotFound,

    /// Invalid manifest format or content.
    #[error("Invalid manifest format: {0}")]
    InvalidManifest(String),

    /// Platform not supported by the package.
    #[error(
        "Unsupported platform: {platform}\n\nThis package does not provide binaries for your system.\nAvailable platforms: {available}"
    )]
    UnsupportedPlatform { platform: String, available: String },

    /// Git clone operation failed.
    #[error("Failed to clone repository: {0}")]
    GitCloneFailed(String),

    /// HTTP download failed.
    #[error("Failed to download: {url}\nReason: {reason}")]
    DownloadFailed { url: String, reason: String },

    /// Checksum verification failed.
    #[error("Checksum verification failed for {filename}\nExpected: {expected}\nActual: {actual}")]
    ChecksumMismatch {
        filename: String,
        expected: String,
        actual: String,
    },

    /// Archive extraction failed.
    #[allow(dead_code)]
    #[error("Failed to extract archive: {0}")]
    ExtractionFailed(String),

    /// Invalid URL format.
    #[error("Invalid URL format: {0}")]
    InvalidUrl(String),

    /// Lock file operation failed.
    #[allow(dead_code)]
    #[error("Lock file error: {0}")]
    LockFileError(String),

    /// IO operation failed.
    #[error("IO error: {0}")]
    IoError(#[from] std::io::Error),

    /// Home directory could not be determined.
    #[error("Could not determine home directory")]
    HomeNotFound,

    /// Package already installed.
    #[error("Package '{name}' version {version} is already installed.\nUse --force to reinstall.")]
    AlreadyInstalled { name: String, version: String },

    /// Package not found in lock file.
    #[error("Package '{0}' is not installed")]
    PackageNotFound(String),

    /// Binary not found in extracted archive.
    #[error("Binary '{0}' not found in extracted archive")]
    BinaryNotFound(String),

    /// Git reference (branch/tag) not found.
    #[error("Git reference not found: {0}")]
    GitRefNotFound(String),
}
