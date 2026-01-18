//! Lock file management module.
//!
//! Maintains ~/.gitx/gitx.lock for tracking installed packages.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Lock file structure containing all installed packages.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct LockFile {
    #[serde(flatten)]
    pub packages: HashMap<String, PackageInfo>,
}

/// Information about an installed package.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageInfo {
    pub version: String,
    pub source: String,
    pub platform: String,
    pub resolved_url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sha256: Option<String>,
    pub installed_at: String,
    #[serde(default)]
    pub binaries: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homepage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
}

impl LockFile {
    /// Load lock file from path, creating an empty one if it doesn't exist.
    pub fn load(path: &Path) -> Result<Self> {
        if !path.exists() {
            return Ok(Self::default());
        }

        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read lock file: {:?}", path))?;

        if content.trim().is_empty() {
            return Ok(Self::default());
        }

        toml::from_str(&content).with_context(|| "Failed to parse lock file")
    }

    /// Save lock file to path.
    pub fn save(&self, path: &Path) -> Result<()> {
        let content =
            toml::to_string_pretty(self).with_context(|| "Failed to serialize lock file")?;

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }

        fs::write(path, content).with_context(|| format!("Failed to write lock file: {:?}", path))
    }

    /// Add or update a package entry.
    pub fn add_package(&mut self, name: String, info: PackageInfo) {
        self.packages.insert(name, info);
    }

    /// Get package info by name.
    pub fn get_package(&self, name: &str) -> Option<&PackageInfo> {
        self.packages.get(name)
    }

    /// Remove a package entry.
    pub fn remove_package(&mut self, name: &str) -> Option<PackageInfo> {
        self.packages.remove(name)
    }

    /// Check if a package is installed.
    #[allow(dead_code)]
    pub fn is_installed(&self, name: &str) -> bool {
        self.packages.contains_key(name)
    }

    /// Check if a specific version is installed.
    pub fn is_version_installed(&self, name: &str, version: &str) -> bool {
        self.packages
            .get(name)
            .is_some_and(|info| info.version == version)
    }

    /// List all installed packages.
    pub fn list_packages(&self) -> Vec<(&String, &PackageInfo)> {
        self.packages.iter().collect()
    }

    /// Get total number of installed packages.
    #[allow(dead_code)]
    pub fn count(&self) -> usize {
        self.packages.len()
    }

    /// Check if any packages are installed.
    #[allow(dead_code)]
    pub fn is_empty(&self) -> bool {
        self.packages.is_empty()
    }

    /// Search packages by name pattern.
    #[allow(dead_code)]
    pub fn search(&self, pattern: &str) -> Vec<(&String, &PackageInfo)> {
        let pattern_lower = pattern.to_lowercase();
        self.packages
            .iter()
            .filter(|(name, _)| name.to_lowercase().contains(&pattern_lower))
            .collect()
    }

    /// Get all package names.
    #[allow(dead_code)]
    pub fn names(&self) -> Vec<&String> {
        self.packages.keys().collect()
    }
}

/// Create a new PackageInfo entry with current timestamp.
pub fn create_package_info(
    version: &str,
    source: &str,
    platform: &str,
    resolved_url: &str,
    sha256: Option<String>,
    binaries: Vec<String>,
) -> PackageInfo {
    PackageInfo {
        version: version.to_string(),
        source: source.to_string(),
        platform: platform.to_string(),
        resolved_url: resolved_url.to_string(),
        sha256,
        installed_at: get_current_timestamp(),
        binaries,
        description: None,
        homepage: None,
        repository: None,
        license: None,
    }
}

/// Create PackageInfo with manifest metadata.
#[allow(dead_code)]
pub fn create_package_info_with_metadata(
    version: &str,
    source: &str,
    platform: &str,
    resolved_url: &str,
    sha256: Option<String>,
    binaries: Vec<String>,
    description: Option<String>,
    homepage: Option<String>,
    repository: Option<String>,
    license: Option<String>,
) -> PackageInfo {
    PackageInfo {
        version: version.to_string(),
        source: source.to_string(),
        platform: platform.to_string(),
        resolved_url: resolved_url.to_string(),
        sha256,
        installed_at: get_current_timestamp(),
        binaries,
        description,
        homepage,
        repository,
        license,
    }
}

/// Get current timestamp in ISO 8601 format.
fn get_current_timestamp() -> String {
    use std::time::SystemTime;

    SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| {
            let secs = d.as_secs();
            let days = secs / 86400;
            let remaining = secs % 86400;
            let hours = remaining / 3600;
            let minutes = (remaining % 3600) / 60;
            let seconds = remaining % 60;

            let mut year = 1970u64;
            let mut remaining_days = days;

            loop {
                let days_in_year = if is_leap_year(year) { 366 } else { 365 };
                if remaining_days < days_in_year {
                    break;
                }
                remaining_days -= days_in_year;
                year += 1;
            }

            let (month, day) = day_of_year_to_month_day(remaining_days as u32, is_leap_year(year));
            format!(
                "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z",
                year, month, day, hours, minutes, seconds
            )
        })
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_string())
}

fn is_leap_year(year: u64) -> bool {
    (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
}

fn day_of_year_to_month_day(day: u32, leap: bool) -> (u32, u32) {
    let days_in_months = if leap {
        [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    } else {
        [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]
    };

    let mut remaining = day;
    for (i, &days) in days_in_months.iter().enumerate() {
        if remaining < days {
            return ((i + 1) as u32, remaining + 1);
        }
        remaining -= days;
    }
    (12, 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_lockfile_empty() {
        let lock = LockFile::default();
        assert!(lock.packages.is_empty());
        assert!(lock.is_empty());
    }

    #[test]
    fn test_add_package() {
        let mut lock = LockFile::default();
        let info = create_package_info(
            "1.0.0",
            "https://github.com/user/repo",
            "linux-x86_64",
            "https://example.com/tool.tar.gz",
            Some("abc123".to_string()),
            vec!["mytool".to_string()],
        );

        lock.add_package("mytool".to_string(), info);
        assert!(lock.is_installed("mytool"));
        assert!(lock.is_version_installed("mytool", "1.0.0"));
        assert_eq!(lock.count(), 1);
    }

    #[test]
    fn test_remove_package() {
        let mut lock = LockFile::default();
        let info = create_package_info(
            "1.0.0",
            "https://github.com/user/repo",
            "linux-x86_64",
            "https://example.com/tool.tar.gz",
            None,
            vec![],
        );
        lock.add_package("mytool".to_string(), info);
        assert!(lock.is_installed("mytool"));

        lock.remove_package("mytool");
        assert!(!lock.is_installed("mytool"));
    }

    #[test]
    fn test_get_package() {
        let mut lock = LockFile::default();
        let info = create_package_info(
            "1.0.0",
            "https://github.com/user/repo",
            "linux-x86_64",
            "https://example.com/tool.tar.gz",
            None,
            vec!["tool".to_string()],
        );
        lock.add_package("mytool".to_string(), info);

        let pkg = lock.get_package("mytool").unwrap();
        assert_eq!(pkg.version, "1.0.0");
    }

    #[test]
    fn test_list_packages() {
        let mut lock = LockFile::default();
        let info1 = create_package_info("1.0.0", "source1", "linux-x86_64", "url1", None, vec![]);
        let info2 = create_package_info("2.0.0", "source2", "linux-x86_64", "url2", None, vec![]);
        lock.add_package("tool1".to_string(), info1);
        lock.add_package("tool2".to_string(), info2);

        let packages = lock.list_packages();
        assert_eq!(packages.len(), 2);
    }

    #[test]
    fn test_search_packages() {
        let mut lock = LockFile::default();
        let info1 = create_package_info("1.0.0", "source1", "linux-x86_64", "url1", None, vec![]);
        let info2 = create_package_info("2.0.0", "source2", "linux-x86_64", "url2", None, vec![]);
        lock.add_package("my-tool".to_string(), info1);
        lock.add_package("other-app".to_string(), info2);

        let results = lock.search("tool");
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].0, "my-tool");
    }

    #[test]
    fn test_serialize_deserialize() {
        let mut lock = LockFile::default();
        let info = create_package_info(
            "1.2.0",
            "git+https://gitlab.com/user/mytool",
            "linux-x86_64",
            "https://example.com/mytool.tar.gz",
            Some("abc123def456".to_string()),
            vec!["mytool".to_string()],
        );
        lock.add_package("mytool".to_string(), info);

        let serialized = toml::to_string_pretty(&lock).unwrap();
        let deserialized: LockFile = toml::from_str(&serialized).unwrap();
        assert!(deserialized.is_installed("mytool"));
    }
}
