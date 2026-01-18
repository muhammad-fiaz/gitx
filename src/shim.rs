//! Shim creation module.
//!
//! Creates platform-specific shims (wrapper scripts) that allow installed
//! binaries to be executed from ~/.gitx/bin.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::platform::Platform;

/// Shim manager for creating executable wrappers.
pub struct ShimManager {
    bin_dir: PathBuf,
    platform: Platform,
}

impl ShimManager {
    /// Create a new shim manager.
    pub fn new(bin_dir: PathBuf) -> Self {
        Self {
            bin_dir,
            platform: Platform::current(),
        }
    }

    /// Create a shim for a binary.
    pub fn create_shim(&self, binary_name: &str, binary_path: &Path) -> Result<PathBuf> {
        fs::create_dir_all(&self.bin_dir)
            .with_context(|| format!("Failed to create bin directory: {:?}", self.bin_dir))?;

        if self.platform.is_windows() {
            self.create_windows_shim(binary_name, binary_path)
        } else {
            self.create_unix_shim(binary_name, binary_path)
        }
    }

    /// Create a Windows .cmd shim.
    fn create_windows_shim(&self, binary_name: &str, binary_path: &Path) -> Result<PathBuf> {
        let shim_path = self.bin_dir.join(format!("{}.cmd", binary_name));
        let binary_path_str = binary_path.to_string_lossy();

        let content = format!("@echo off\r\n\"{}\" %*\r\n", binary_path_str);

        fs::write(&shim_path, content)
            .with_context(|| format!("Failed to create Windows shim: {:?}", shim_path))?;

        println!("Created shim: {:?}", shim_path);
        Ok(shim_path)
    }

    /// Create a Unix shell shim.
    fn create_unix_shim(&self, binary_name: &str, binary_path: &Path) -> Result<PathBuf> {
        let shim_path = self.bin_dir.join(binary_name);
        let binary_path_str = binary_path.to_string_lossy();

        let content = format!("#!/usr/bin/env sh\nexec \"{}\" \"$@\"\n", binary_path_str);

        fs::write(&shim_path, &content)
            .with_context(|| format!("Failed to create Unix shim: {:?}", shim_path))?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = fs::metadata(&shim_path)?.permissions();
            perms.set_mode(0o755);
            fs::set_permissions(&shim_path, perms)?;
        }

        println!("Created shim: {:?}", shim_path);
        Ok(shim_path)
    }

    /// Remove a shim.
    pub fn remove_shim(&self, binary_name: &str) -> Result<()> {
        let shim_path = self.get_shim_path(binary_name);

        if shim_path.exists() {
            fs::remove_file(&shim_path)
                .with_context(|| format!("Failed to remove shim: {:?}", shim_path))?;
            println!("Removed shim: {:?}", shim_path);
        }

        Ok(())
    }

    /// Get the shim path for a binary.
    pub fn get_shim_path(&self, binary_name: &str) -> PathBuf {
        if self.platform.is_windows() {
            self.bin_dir.join(format!("{}.cmd", binary_name))
        } else {
            self.bin_dir.join(binary_name)
        }
    }

    /// Check if a shim exists.
    #[allow(dead_code)]
    pub fn shim_exists(&self, binary_name: &str) -> bool {
        self.get_shim_path(binary_name).exists()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_shim_manager_creation() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let bin_dir = temp_dir.path().join("bin");
        let manager = ShimManager::new(bin_dir.clone());
        assert_eq!(manager.bin_dir, bin_dir);
    }

    #[test]
    fn test_get_shim_path() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let manager = ShimManager::new(temp_dir.path().to_path_buf());
        let path = manager.get_shim_path("mytool");

        if cfg!(windows) {
            assert!(path.to_string_lossy().ends_with("mytool.cmd"));
        } else {
            assert!(path.to_string_lossy().ends_with("mytool"));
        }
    }

    #[test]
    fn test_shim_exists_false() {
        let temp_dir = tempfile::TempDir::new().unwrap();
        let manager = ShimManager::new(temp_dir.path().to_path_buf());
        assert!(!manager.shim_exists("nonexistent"));
    }
}
