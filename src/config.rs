//! Configuration module for gitx.
//!
//! Manages directory paths and settings. All paths are under ~/.gitx
//! to ensure no admin permissions are required.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};

use crate::error::GitxError;

/// Application configuration.
///
/// All paths are stored under the user's home directory (~/.gitx) to avoid
/// requiring administrator permissions for any operations.
#[derive(Debug, Clone)]
pub struct Config {
    /// Base directory: ~/.gitx
    pub base_dir: PathBuf,
    /// Apps directory: ~/.gitx/apps
    pub apps_dir: PathBuf,
    /// Bin directory: ~/.gitx/bin (user adds this to PATH once)
    pub bin_dir: PathBuf,
    /// Cache directory: ~/.gitx/cache
    pub cache_dir: PathBuf,
    /// Sources directory: ~/.gitx/sources (cloned repositories)
    pub sources_dir: PathBuf,
    /// Lock file path: ~/.gitx/gitx.lock
    pub lock_file: PathBuf,
}

impl Config {
    /// Create a new configuration with default paths.
    pub fn new() -> Result<Self> {
        let home_dir = dirs::home_dir().ok_or(GitxError::HomeNotFound)?;

        let base_dir = home_dir.join(".gitx");
        let apps_dir = base_dir.join("apps");
        let bin_dir = base_dir.join("bin");
        let cache_dir = base_dir.join("cache");
        let sources_dir = base_dir.join("sources");
        let lock_file = base_dir.join("gitx.lock");

        Ok(Self {
            base_dir,
            apps_dir,
            bin_dir,
            cache_dir,
            sources_dir,
            lock_file,
        })
    }

    /// Create configuration with a custom base directory.
    #[allow(dead_code)]
    pub fn with_base_dir(base_dir: PathBuf) -> Self {
        let apps_dir = base_dir.join("apps");
        let bin_dir = base_dir.join("bin");
        let cache_dir = base_dir.join("cache");
        let sources_dir = base_dir.join("sources");
        let lock_file = base_dir.join("gitx.lock");

        Self {
            base_dir,
            apps_dir,
            bin_dir,
            cache_dir,
            sources_dir,
            lock_file,
        }
    }

    /// Ensure all required directories exist.
    pub fn ensure_directories(&self) -> Result<()> {
        fs::create_dir_all(&self.base_dir)
            .with_context(|| format!("Failed to create base directory: {:?}", self.base_dir))?;

        fs::create_dir_all(&self.apps_dir)
            .with_context(|| format!("Failed to create apps directory: {:?}", self.apps_dir))?;

        fs::create_dir_all(&self.bin_dir)
            .with_context(|| format!("Failed to create bin directory: {:?}", self.bin_dir))?;

        fs::create_dir_all(&self.cache_dir)
            .with_context(|| format!("Failed to create cache directory: {:?}", self.cache_dir))?;

        fs::create_dir_all(&self.sources_dir).with_context(|| {
            format!("Failed to create sources directory: {:?}", self.sources_dir)
        })?;

        Ok(())
    }

    /// Get the installation directory for a specific app and version.
    pub fn app_install_dir(&self, name: &str, version: &str) -> PathBuf {
        self.apps_dir.join(name).join(version)
    }

    /// Get the source directory for a specific app.
    pub fn app_source_dir(&self, name: &str) -> PathBuf {
        self.sources_dir.join(name)
    }

    /// Get cache path for a downloaded file.
    #[allow(dead_code)]
    pub fn cache_path(&self, filename: &str) -> PathBuf {
        self.cache_dir.join(filename)
    }

    /// Clean the cache directory.
    #[allow(dead_code)]
    pub fn clean_cache(&self) -> Result<()> {
        if self.cache_dir.exists() {
            fs::remove_dir_all(&self.cache_dir)
                .with_context(|| format!("Failed to clean cache: {:?}", self.cache_dir))?;
            fs::create_dir_all(&self.cache_dir)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_config_creation() {
        let config = Config::new().unwrap();
        assert!(config.base_dir.ends_with(".gitx"));
        assert!(config.apps_dir.ends_with("apps"));
        assert!(config.bin_dir.ends_with("bin"));
    }

    #[test]
    fn test_config_with_custom_base() {
        let temp = tempfile::TempDir::new().unwrap();
        let config = Config::with_base_dir(temp.path().to_path_buf());
        assert_eq!(config.base_dir, temp.path());
    }

    #[test]
    fn test_app_install_dir() {
        let config = Config::new().unwrap();
        let install_dir = config.app_install_dir("mytool", "1.2.0");
        let path_str = install_dir.to_string_lossy();
        assert!(path_str.contains("mytool"));
        assert!(path_str.contains("1.2.0"));
    }

    #[test]
    fn test_app_source_dir() {
        let config = Config::new().unwrap();
        let source_dir = config.app_source_dir("mytool");
        assert!(source_dir.to_string_lossy().contains("sources"));
    }
}
