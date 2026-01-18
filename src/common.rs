//! Common utilities and shared functionality module.
//!
//! Provides reusable components for script execution, caching, and other shared operations.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

use anyhow::{Context, Result};

use crate::platform::Platform;

/// Script executor for running pre/post install scripts.
pub struct ScriptRunner {
    platform: Platform,
    env: HashMap<String, String>,
    quiet: bool,
}

impl ScriptRunner {
    /// Create a new script runner.
    pub fn new(quiet: bool) -> Self {
        Self {
            platform: Platform::current(),
            env: HashMap::new(),
            quiet,
        }
    }

    /// Add environment variable.
    pub fn with_env(mut self, key: &str, value: &str) -> Self {
        self.env.insert(key.to_string(), value.to_string());
        self
    }

    /// Add multiple environment variables.
    pub fn with_envs(mut self, envs: HashMap<String, String>) -> Self {
        self.env.extend(envs);
        self
    }

    /// Run a list of scripts.
    pub fn run_scripts(&self, scripts: &[String], cwd: Option<&Path>) -> Result<()> {
        for script in scripts {
            self.run_script(script, cwd)?;
        }
        Ok(())
    }

    /// Run a single script.
    pub fn run_script(&self, script: &str, cwd: Option<&Path>) -> Result<()> {
        if !self.quiet {
            println!("Running: {}", script);
        }

        let (shell, shell_arg) = if self.platform.is_windows() {
            ("cmd", "/C")
        } else {
            ("sh", "-c")
        };

        let mut cmd = Command::new(shell);
        cmd.arg(shell_arg).arg(script);

        if let Some(dir) = cwd {
            cmd.current_dir(dir);
        }

        for (key, value) in &self.env {
            cmd.env(key, value);
        }

        if self.quiet {
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
        }

        let status = cmd
            .status()
            .with_context(|| format!("Failed to execute script: {}", script))?;

        if !status.success() {
            anyhow::bail!("Script failed with exit code: {:?}", status.code());
        }

        Ok(())
    }
}

/// Cache manager for downloaded files.
pub struct CacheManager {
    cache_dir: PathBuf,
    ttl: Duration,
}

impl CacheManager {
    /// Create a new cache manager.
    pub fn new(cache_dir: PathBuf, ttl_seconds: u64) -> Self {
        Self {
            cache_dir,
            ttl: Duration::from_secs(ttl_seconds),
        }
    }

    /// Ensure cache directory exists.
    pub fn ensure_dir(&self) -> Result<()> {
        fs::create_dir_all(&self.cache_dir)?;
        Ok(())
    }

    /// Get cached file path.
    pub fn get_path(&self, filename: &str) -> PathBuf {
        self.cache_dir.join(filename)
    }

    /// Check if file is cached and valid.
    pub fn is_valid(&self, filename: &str) -> bool {
        let path = self.get_path(filename);
        if !path.exists() {
            return false;
        }

        // TTL of 0 means forever
        if self.ttl.is_zero() {
            return true;
        }

        if let Ok(metadata) = fs::metadata(&path) {
            if let Ok(modified) = metadata.modified() {
                if let Ok(age) = SystemTime::now().duration_since(modified) {
                    return age < self.ttl;
                }
            }
        }

        false
    }

    /// Invalidate (remove) cached file.
    #[allow(dead_code)]
    pub fn invalidate(&self, filename: &str) -> Result<()> {
        let path = self.get_path(filename);
        if path.exists() {
            fs::remove_file(&path)?;
        }
        Ok(())
    }

    /// Clear all cached files.
    #[allow(dead_code)]
    pub fn clear(&self) -> Result<()> {
        if self.cache_dir.exists() {
            FileOps::remove_dir_all(&self.cache_dir)?;
            fs::create_dir_all(&self.cache_dir)?;
        }
        Ok(())
    }

    /// Get cache size in bytes.
    #[allow(dead_code)]
    pub fn size(&self) -> u64 {
        if !self.cache_dir.exists() {
            return 0;
        }

        fs::read_dir(&self.cache_dir)
            .map(|entries| {
                entries
                    .filter_map(|e| e.ok())
                    .filter_map(|e| e.metadata().ok())
                    .map(|m| m.len())
                    .sum()
            })
            .unwrap_or(0)
    }
}

/// Progress reporter for download/extraction operations.
#[allow(dead_code)]
pub struct ProgressReporter {
    total: Option<u64>,
    current: u64,
    message: String,
    quiet: bool,
}

impl ProgressReporter {
    /// Create a new progress reporter.
    pub fn new(message: &str, total: Option<u64>, quiet: bool) -> Self {
        Self {
            total,
            current: 0,
            message: message.to_string(),
            quiet,
        }
    }

    /// Update progress.
    pub fn update(&mut self, bytes: u64) {
        self.current += bytes;
        if !self.quiet {
            self.print();
        }
    }

    /// Set current progress.
    #[allow(dead_code)]
    pub fn set(&mut self, current: u64) {
        self.current = current;
        if !self.quiet {
            self.print();
        }
    }

    /// Print progress.
    fn print(&self) {
        if let Some(total) = self.total {
            let percent = (self.current as f64 / total as f64 * 100.0) as u32;
            print!("\r{} {}%", self.message, percent);
        } else {
            print!("\r{} {} bytes", self.message, self.current);
        }
        io::stdout().flush().ok();
    }

    /// Finish progress.
    pub fn finish(&self) {
        if !self.quiet {
            println!();
        }
    }
}

/// File operations helper.
#[allow(dead_code)]
pub struct FileOps;

impl FileOps {
    /// Copy file with progress.
    pub fn copy_with_progress(from: &Path, to: &Path, quiet: bool) -> Result<()> {
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent)?;
        }

        let metadata = fs::metadata(from)?;
        let total = metadata.len();

        let mut src = fs::File::open(from)?;
        let mut dst = fs::File::create(to)?;

        if quiet || total < 1024 * 1024 {
            // Small files: just copy
            io::copy(&mut src, &mut dst)?;
        } else {
            // Large files: show progress
            let mut progress = ProgressReporter::new("Copying...", Some(total), quiet);
            let mut buf = [0u8; 8192];

            loop {
                use std::io::Read;
                let n = src.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                dst.write_all(&buf[..n])?;
                progress.update(n as u64);
            }
            progress.finish();
        }

        // Preserve permissions on Unix
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = metadata.permissions();
            fs::set_permissions(to, perms)?;
        }

        Ok(())
    }

    /// Remove directory recursively.
    pub fn remove_dir_all(path: &Path) -> Result<()> {
        if path.exists() {
            fs::remove_dir_all(path)
                .with_context(|| format!("Failed to remove directory: {:?}", path))?;
        }
        Ok(())
    }

    /// Ensure directory exists.
    pub fn ensure_dir(path: &Path) -> Result<()> {
        fs::create_dir_all(path).with_context(|| format!("Failed to create directory: {:?}", path))
    }

    /// Make file executable.
    #[cfg(unix)]
    pub fn make_executable(path: &Path) -> Result<()> {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path)?.permissions();
        perms.set_mode(perms.mode() | 0o111);
        fs::set_permissions(path, perms)?;
        Ok(())
    }

    #[cfg(not(unix))]
    pub fn make_executable(_path: &Path) -> Result<()> {
        Ok(())
    }
}

/// String utilities.
#[allow(dead_code)]
pub struct StringUtils;

impl StringUtils {
    /// Sanitize package name for filesystem use.
    pub fn sanitize_name(name: &str) -> String {
        name.chars()
            .map(|c| {
                if c.is_alphanumeric() || c == '-' || c == '_' {
                    c
                } else {
                    '_'
                }
            })
            .collect()
    }

    /// Truncate string to max length.
    #[allow(dead_code)]
    pub fn truncate(s: &str, max_len: usize) -> String {
        if s.len() <= max_len {
            s.to_string()
        } else {
            format!("{}...", &s[..max_len - 3])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_script_runner_creation() {
        let runner = ScriptRunner::new(true);
        assert!(runner.quiet);
    }

    #[test]
    fn test_cache_manager() {
        let temp = tempfile::TempDir::new().unwrap();
        let cache = CacheManager::new(temp.path().to_path_buf(), 3600);
        assert!(!cache.is_valid("nonexistent"));
    }

    #[test]
    fn test_progress_reporter() {
        let mut progress = ProgressReporter::new("Test", Some(100), true);
        progress.update(50);
        assert_eq!(progress.current, 50);
    }

    #[test]
    fn test_sanitize_name() {
        assert_eq!(StringUtils::sanitize_name("my-tool"), "my-tool");
        assert_eq!(StringUtils::sanitize_name("my tool!"), "my_tool_");
    }
}
