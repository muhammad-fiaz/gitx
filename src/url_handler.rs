//! URL handling module.
//!
//! Detects and categorizes URL types for installation.
//! Supports all common archive formats.

use crate::error::GitxError;

/// Detected URL type.
#[derive(Debug, Clone, PartialEq)]
pub enum UrlType {
    /// Git repository URL.
    GitRepository(String),
    /// Direct manifest URL (gitx.toml).
    DirectManifest(String),
    /// Direct archive URL.
    DirectArchive(String),
}

/// Archive format based on file extension.
#[derive(Debug, Clone, PartialEq)]
pub enum ArchiveFormat {
    TarGz,
    TarXz,
    TarBz2,
    TarZst,
    Tar,
    Zip,
    SevenZ,
    Rar,
    Gz,
    Xz,
    Bz2,
}

impl ArchiveFormat {
    /// All supported archive extensions.
    pub const EXTENSIONS: &'static [(&'static str, ArchiveFormat)] = &[
        (".tar.gz", ArchiveFormat::TarGz),
        (".tgz", ArchiveFormat::TarGz),
        (".tar.xz", ArchiveFormat::TarXz),
        (".txz", ArchiveFormat::TarXz),
        (".tar.bz2", ArchiveFormat::TarBz2),
        (".tbz2", ArchiveFormat::TarBz2),
        (".tar.zst", ArchiveFormat::TarZst),
        (".tzst", ArchiveFormat::TarZst),
        (".tar", ArchiveFormat::Tar),
        (".zip", ArchiveFormat::Zip),
        (".7z", ArchiveFormat::SevenZ),
        (".rar", ArchiveFormat::Rar),
        (".gz", ArchiveFormat::Gz),
        (".xz", ArchiveFormat::Xz),
        (".bz2", ArchiveFormat::Bz2),
    ];

    /// Detect archive format from URL or filename.
    pub fn from_url(url: &str) -> Option<Self> {
        let lower = url.to_lowercase();

        // Check longest extensions first
        for (ext, format) in Self::EXTENSIONS {
            if lower.ends_with(ext) {
                return Some(format.clone());
            }
        }

        None
    }

    /// Detect archive format from string.
    pub fn from_string(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "tar.gz" | "tgz" => Some(Self::TarGz),
            "tar.xz" | "txz" => Some(Self::TarXz),
            "tar.bz2" | "tbz2" => Some(Self::TarBz2),
            "tar.zst" | "tzst" => Some(Self::TarZst),
            "tar" => Some(Self::Tar),
            "zip" => Some(Self::Zip),
            "7z" => Some(Self::SevenZ),
            "rar" => Some(Self::Rar),
            "gz" | "gzip" => Some(Self::Gz),
            "xz" => Some(Self::Xz),
            "bz2" | "bzip2" => Some(Self::Bz2),
            _ => None,
        }
    }

    /// Get file extension for this format.
    #[allow(dead_code)]
    pub fn extension(&self) -> &'static str {
        match self {
            Self::TarGz => ".tar.gz",
            Self::TarXz => ".tar.xz",
            Self::TarBz2 => ".tar.bz2",
            Self::TarZst => ".tar.zst",
            Self::Tar => ".tar",
            Self::Zip => ".zip",
            Self::SevenZ => ".7z",
            Self::Rar => ".rar",
            Self::Gz => ".gz",
            Self::Xz => ".xz",
            Self::Bz2 => ".bz2",
        }
    }

    /// Check if this is a tar-based format.
    #[allow(dead_code)]
    pub fn is_tar(&self) -> bool {
        matches!(
            self,
            Self::TarGz | Self::TarXz | Self::TarBz2 | Self::TarZst | Self::Tar
        )
    }

    /// Check if this format requires external tools.
    pub fn requires_external_tool(&self) -> bool {
        matches!(self, Self::SevenZ | Self::Rar | Self::TarZst)
    }

    /// Get the external command for this format.
    pub fn external_command(&self) -> Option<&'static str> {
        match self {
            Self::SevenZ => Some("7z"),
            Self::Rar => Some("unrar"),
            Self::TarZst => Some("zstd"),
            _ => None,
        }
    }

    /// Get format description.
    #[allow(dead_code)]
    pub fn description(&self) -> &'static str {
        match self {
            Self::TarGz => "gzip compressed tar archive",
            Self::TarXz => "xz compressed tar archive",
            Self::TarBz2 => "bzip2 compressed tar archive",
            Self::TarZst => "zstd compressed tar archive",
            Self::Tar => "tar archive",
            Self::Zip => "zip archive",
            Self::SevenZ => "7-Zip archive",
            Self::Rar => "RAR archive",
            Self::Gz => "gzip compressed file",
            Self::Xz => "xz compressed file",
            Self::Bz2 => "bzip2 compressed file",
        }
    }
}

/// Parse and categorize a URL for installation.
pub fn parse_url(url: &str) -> Result<UrlType, GitxError> {
    let url = url.trim();

    if url.is_empty() {
        return Err(GitxError::InvalidUrl("URL cannot be empty".to_string()));
    }

    let clean_url = url.strip_prefix("git+").unwrap_or(url);

    if clean_url.ends_with("gitx.toml") || clean_url.ends_with(".gitx.toml") {
        return Ok(UrlType::DirectManifest(clean_url.to_string()));
    }

    if ArchiveFormat::from_url(clean_url).is_some() {
        return Ok(UrlType::DirectArchive(clean_url.to_string()));
    }

    if is_git_url(clean_url) {
        let git_url = clean_url.trim_end_matches(".git");
        return Ok(UrlType::GitRepository(git_url.to_string()));
    }

    Err(GitxError::InvalidUrl(format!(
        "Unrecognized URL format: {}\n\nSupported formats:\n  - Git repository: https://github.com/user/repo\n  - Direct manifest: https://example.com/gitx.toml\n  - Archive: https://example.com/tool.tar.gz",
        url
    )))
}

/// Check if a URL appears to be a Git repository URL.
fn is_git_url(url: &str) -> bool {
    if !url.starts_with("https://") && !url.starts_with("http://") && !url.starts_with("git://") {
        return false;
    }

    let lower = url.to_lowercase();

    if lower.ends_with(".git") {
        return true;
    }

    let git_hosts = [
        "github.com",
        "gitlab.com",
        "bitbucket.org",
        "codeberg.org",
        "gitea.com",
        "sr.ht",
        "git.",
    ];

    for host in git_hosts {
        if lower.contains(host) {
            return true;
        }
    }

    if let Some(path_start) = url.find("://") {
        let rest = &url[path_start + 3..];
        if let Some(slash_pos) = rest.find('/') {
            let path = &rest[slash_pos + 1..];
            if (path.contains('/') || !path.contains('.'))
                && !path.is_empty()
                && !path.ends_with('/')
            {
                return true;
            }
        }
    }

    false
}

/// Extract repository name from a Git URL.
pub fn extract_repo_name(url: &str) -> Option<String> {
    let clean_url = url.trim_end_matches(".git");
    clean_url
        .rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Extract filename from URL.
pub fn extract_filename(url: &str) -> Option<String> {
    url.rsplit('/')
        .next()
        .filter(|s| !s.is_empty())
        .map(String::from)
}

/// Build URL with query parameters.
#[allow(dead_code)]
pub fn build_url(base: &str, params: &[(&str, &str)]) -> String {
    if params.is_empty() {
        return base.to_string();
    }

    let query = params
        .iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    if base.contains('?') {
        format!("{}&{}", base, query)
    } else {
        format!("{}?{}", base, query)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_github_url() {
        let result = parse_url("https://github.com/user/repo").unwrap();
        assert_eq!(
            result,
            UrlType::GitRepository("https://github.com/user/repo".to_string())
        );
    }

    #[test]
    fn test_parse_git_plus_url() {
        let result = parse_url("git+https://gitlab.com/user/repo").unwrap();
        assert_eq!(
            result,
            UrlType::GitRepository("https://gitlab.com/user/repo".to_string())
        );
    }

    #[test]
    fn test_parse_url_with_git_suffix() {
        let result = parse_url("https://codeberg.org/org/repo.git").unwrap();
        assert_eq!(
            result,
            UrlType::GitRepository("https://codeberg.org/org/repo".to_string())
        );
    }

    #[test]
    fn test_parse_manifest_url() {
        let result = parse_url("https://example.com/gitx.toml").unwrap();
        assert_eq!(
            result,
            UrlType::DirectManifest("https://example.com/gitx.toml".to_string())
        );
    }

    #[test]
    fn test_parse_archive_url() {
        let result = parse_url("https://example.com/tool-1.2.0-x86_64.tar.gz").unwrap();
        assert_eq!(
            result,
            UrlType::DirectArchive("https://example.com/tool-1.2.0-x86_64.tar.gz".to_string())
        );
    }

    #[test]
    fn test_archive_format_detection() {
        assert_eq!(
            ArchiveFormat::from_url("file.tar.gz"),
            Some(ArchiveFormat::TarGz)
        );
        assert_eq!(
            ArchiveFormat::from_url("file.tgz"),
            Some(ArchiveFormat::TarGz)
        );
        assert_eq!(
            ArchiveFormat::from_url("file.zip"),
            Some(ArchiveFormat::Zip)
        );
        assert_eq!(
            ArchiveFormat::from_url("file.tar.xz"),
            Some(ArchiveFormat::TarXz)
        );
        assert_eq!(
            ArchiveFormat::from_url("file.tar.bz2"),
            Some(ArchiveFormat::TarBz2)
        );
        assert_eq!(
            ArchiveFormat::from_url("file.7z"),
            Some(ArchiveFormat::SevenZ)
        );
        assert_eq!(ArchiveFormat::from_url("file.txt"), None);
    }

    #[test]
    fn test_archive_format_from_string() {
        assert_eq!(
            ArchiveFormat::from_string("tar.gz"),
            Some(ArchiveFormat::TarGz)
        );
        assert_eq!(ArchiveFormat::from_string("zip"), Some(ArchiveFormat::Zip));
        assert_eq!(
            ArchiveFormat::from_string("7z"),
            Some(ArchiveFormat::SevenZ)
        );
    }

    #[test]
    fn test_is_tar() {
        assert!(ArchiveFormat::TarGz.is_tar());
        assert!(ArchiveFormat::TarXz.is_tar());
        assert!(!ArchiveFormat::Zip.is_tar());
    }

    #[test]
    fn test_requires_external_tool() {
        assert!(ArchiveFormat::SevenZ.requires_external_tool());
        assert!(ArchiveFormat::Rar.requires_external_tool());
        assert!(!ArchiveFormat::TarGz.requires_external_tool());
    }

    #[test]
    fn test_extract_repo_name() {
        assert_eq!(
            extract_repo_name("https://github.com/user/myrepo"),
            Some("myrepo".to_string())
        );
        assert_eq!(
            extract_repo_name("https://github.com/user/myrepo.git"),
            Some("myrepo".to_string())
        );
    }

    #[test]
    fn test_extract_filename() {
        assert_eq!(
            extract_filename("https://example.com/path/file.tar.gz"),
            Some("file.tar.gz".to_string())
        );
    }

    #[test]
    fn test_empty_url() {
        assert!(parse_url("").is_err());
    }
}
