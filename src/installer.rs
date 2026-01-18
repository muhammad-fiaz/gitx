//! Main installer module.
//!
//! Orchestrates the complete installation flow from URL parsing to shim creation.

use anyhow::{Context, Result};

use crate::cli::InstallOptions;
use crate::common::{CacheManager, ScriptRunner, StringUtils};
use crate::config::Config;
use crate::error::GitxError;
use crate::git::GitHandler;
use crate::lockfile::{LockFile, create_package_info};
use crate::manifest::{Manifest, parse_manifest};
use crate::platform::Platform;
use crate::shim::ShimManager;
use crate::url_handler::{ArchiveFormat, UrlType, extract_filename, extract_repo_name, parse_url};
use crate::utils::{copy_binary, download_file, extract_archive, find_binary, verify_checksum};

/// Main installer that orchestrates the installation process.
pub struct Installer {
    config: Config,
    platform: Platform,
    options: InstallOptions,
    cache: CacheManager,
}

impl Installer {
    /// Create a new installer with the given configuration and options.
    pub fn new(config: Config, options: InstallOptions) -> Self {
        let platform = if let Some(ref p) = options.platform_override {
            Platform::from_string(p).unwrap_or_else(Platform::current)
        } else {
            Platform::current()
        };

        let cache = CacheManager::new(config.cache_dir.clone(), 0);

        Self {
            config,
            platform,
            options,
            cache,
        }
    }

    /// Install a package from a URL.
    pub async fn install(&self, url: &str) -> Result<()> {
        if !self.options.quiet {
            println!("Installing from: {}", url);
            println!("Platform: {}", self.platform);
        }

        let url_type = parse_url(url)?;

        match url_type {
            UrlType::GitRepository(git_url) => self.install_from_git(&git_url, url).await,
            UrlType::DirectManifest(manifest_url) => {
                self.install_from_manifest_url(&manifest_url).await
            }
            UrlType::DirectArchive(archive_url) => {
                self.install_from_archive_url(&archive_url).await
            }
        }
    }

    /// Install from a Git repository.
    async fn install_from_git(&self, git_url: &str, original_url: &str) -> Result<()> {
        let git_handler = GitHandler::new(self.options.use_system_git);
        let temp_dir = git_handler.clone_to_temp(
            git_url,
            self.options.branch.as_deref(),
            self.options.tag.as_deref(),
        )?;

        let manifest = Manifest::from_directory(temp_dir.path())?;
        self.install_with_manifest(&manifest, original_url).await
    }

    /// Install from a direct manifest URL.
    async fn install_from_manifest_url(&self, manifest_url: &str) -> Result<()> {
        let temp_dir = tempfile::TempDir::new()?;
        let manifest_path = temp_dir.path().join("gitx.toml");

        download_file(manifest_url, &manifest_path, self.options.quiet).await?;

        let content = std::fs::read_to_string(&manifest_path)?;
        let manifest = parse_manifest(&content)?;

        self.install_with_manifest(&manifest, manifest_url).await
    }

    /// Install from a direct archive URL.
    async fn install_from_archive_url(&self, archive_url: &str) -> Result<()> {
        let filename = extract_filename(archive_url)
            .ok_or_else(|| GitxError::InvalidUrl("Cannot extract filename from URL".to_string()))?;

        let name = self
            .options
            .name_override
            .clone()
            .or_else(|| extract_repo_name(archive_url))
            .unwrap_or_else(|| filename.split('-').next().unwrap_or("unknown").to_string());

        let name = StringUtils::sanitize_name(&name);

        let version = self.options.version_override.clone().unwrap_or_else(|| {
            extract_version_from_filename(&filename).unwrap_or_else(|| "0.0.0".to_string())
        });

        if !self.options.quiet {
            println!("Detected package: {} v{}", name, version);
        }

        self.check_already_installed(&name, &version)?;

        let format = ArchiveFormat::from_url(archive_url)
            .ok_or_else(|| GitxError::InvalidUrl("Unknown archive format".to_string()))?;

        // Check if external tool is required
        if format.requires_external_tool() {
            if let Some(cmd) = format.external_command() {
                if !self.options.quiet {
                    println!(
                        "Note: This archive format requires '{}' to be installed.",
                        cmd
                    );
                }
            }
        }

        let archive_path = self.get_cached_or_download(archive_url, &filename).await?;

        let temp_extract = tempfile::TempDir::new()?;
        extract_archive(
            &archive_path,
            temp_extract.path(),
            &format,
            self.options.quiet,
        )?;

        let binaries = self
            .options
            .bin_override
            .clone()
            .unwrap_or_else(|| vec![name.clone()]);
        let install_dir = self.get_install_dir(&name, &version);
        let mut installed_binaries = Vec::new();

        for binary_name in &binaries {
            let binary_source =
                find_binary(temp_extract.path(), binary_name, self.platform.is_windows())?;
            let installed_binary = copy_binary(
                &binary_source,
                &install_dir,
                binary_name,
                self.platform.is_windows(),
            )?;

            if !self.options.no_shim {
                let shim_manager = ShimManager::new(self.config.bin_dir.clone());
                shim_manager.create_shim(binary_name, &installed_binary)?;
            }

            installed_binaries.push(binary_name.clone());
        }

        self.update_lock_file(
            &name,
            &version,
            archive_url,
            archive_url,
            None,
            installed_binaries.clone(),
        )?;
        self.print_success(&name, &version, &installed_binaries, None);

        Ok(())
    }

    /// Install using a parsed manifest.
    async fn install_with_manifest(&self, manifest: &Manifest, source_url: &str) -> Result<()> {
        let name = self
            .options
            .name_override
            .clone()
            .unwrap_or_else(|| manifest.name().to_string());
        let version = self
            .options
            .version_override
            .clone()
            .unwrap_or_else(|| manifest.version().to_string());

        if !self.options.quiet {
            println!("Package: {} v{}", name, version);
            if let Some(desc) = manifest.description() {
                println!("Description: {}", desc);
            }
        }

        // Check for force flag from manifest or CLI
        let force = self.options.force || manifest.is_force();
        if !force {
            self.check_already_installed(&name, &version)?;
        }

        let platform_config = manifest.get_platform_config(&self.platform)?;

        if !self.options.quiet {
            println!("Platform binary URL: {}", platform_config.url);
        }

        // Run pre-install scripts
        let pre_scripts = manifest.get_pre_install_scripts(&self.platform);
        if !pre_scripts.is_empty() {
            if !self.options.quiet {
                println!("Running pre-install scripts...");
            }
            let runner = ScriptRunner::new(self.options.quiet).with_envs(manifest.env.clone());
            runner.run_scripts(&pre_scripts, None)?;
        }

        let format = if let Some(ref fmt) = platform_config.format {
            ArchiveFormat::from_string(fmt)
                .ok_or_else(|| GitxError::InvalidManifest(format!("Unknown format: {}", fmt)))?
        } else {
            ArchiveFormat::from_url(&platform_config.url).ok_or_else(|| {
                GitxError::InvalidUrl(format!(
                    "Unknown archive format for URL: {}",
                    platform_config.url
                ))
            })?
        };

        let filename =
            extract_filename(&platform_config.url).unwrap_or_else(|| "archive".to_string());
        let archive_path = self
            .get_cached_or_download(&platform_config.url, &filename)
            .await?;

        // Verify checksum
        let skip_verify = self.options.skip_verify || manifest.should_skip_verify();
        let actual_checksum = if !skip_verify {
            if let Some(ref sha256) = platform_config.sha256 {
                verify_checksum(&archive_path, sha256, self.options.quiet)?;
                Some(sha256.clone())
            } else {
                if !self.options.quiet {
                    println!("Warning: No checksum provided, skipping verification.");
                }
                None
            }
        } else {
            None
        };

        let temp_extract = tempfile::TempDir::new()?;
        extract_archive(
            &archive_path,
            temp_extract.path(),
            &format,
            self.options.quiet,
        )?;

        let install_dir = self.get_install_dir(&name, &version);
        let binaries = self
            .options
            .bin_override
            .clone()
            .unwrap_or_else(|| manifest.get_binaries(&self.platform));

        let create_shim = !self.options.no_shim && manifest.should_create_shim();
        let bin_dir = platform_config
            .bin_dir
            .as_ref()
            .or(manifest.install.bin_dir.as_ref());

        let mut installed_binaries = Vec::new();
        let shim_manager = ShimManager::new(self.config.bin_dir.clone());

        for binary_name in &binaries {
            // Look in bin_dir if specified
            let binary_source = if let Some(dir) = bin_dir {
                let path = temp_extract.path().join(dir).join(binary_name);
                if path.exists() {
                    path
                } else {
                    find_binary(temp_extract.path(), binary_name, self.platform.is_windows())?
                }
            } else {
                find_binary(temp_extract.path(), binary_name, self.platform.is_windows())?
            };

            let installed_binary = copy_binary(
                &binary_source,
                &install_dir,
                binary_name,
                self.platform.is_windows(),
            )?;

            if create_shim {
                shim_manager.create_shim(binary_name, &installed_binary)?;
            }

            installed_binaries.push(binary_name.clone());
        }

        // Run post-install scripts
        let post_scripts = manifest.get_post_install_scripts(&self.platform);
        if !post_scripts.is_empty() {
            if !self.options.quiet {
                println!("Running post-install scripts...");
            }
            let runner = ScriptRunner::new(self.options.quiet)
                .with_envs(manifest.env.clone())
                .with_env("GITX_INSTALL_DIR", install_dir.to_string_lossy().as_ref())
                .with_env("GITX_PACKAGE_NAME", &name)
                .with_env("GITX_PACKAGE_VERSION", &version);
            runner.run_scripts(&post_scripts, Some(&install_dir))?;
        }

        self.update_lock_file(
            &name,
            &version,
            source_url,
            &platform_config.url,
            actual_checksum,
            installed_binaries.clone(),
        )?;
        self.print_success(&name, &version, &installed_binaries, Some(manifest));

        Ok(())
    }

    /// Get cached file or download it.
    async fn get_cached_or_download(
        &self,
        url: &str,
        filename: &str,
    ) -> Result<std::path::PathBuf> {
        let cache_path = self.cache.get_path(filename);

        if self.cache.is_valid(filename) && !self.options.force {
            if !self.options.quiet {
                println!("Using cached: {:?}", cache_path);
            }
            return Ok(cache_path);
        }

        self.cache.ensure_dir()?;
        download_file(url, &cache_path, self.options.quiet).await?;

        Ok(cache_path)
    }

    /// Check if package is already installed (unless --force).
    fn check_already_installed(&self, name: &str, version: &str) -> Result<()> {
        if self.options.force {
            return Ok(());
        }

        let lock_file = LockFile::load(&self.config.lock_file)?;
        if lock_file.is_version_installed(name, version) {
            return Err(GitxError::AlreadyInstalled {
                name: name.to_string(),
                version: version.to_string(),
            }
            .into());
        }

        Ok(())
    }

    /// Get install directory (custom or default).
    fn get_install_dir(&self, name: &str, version: &str) -> std::path::PathBuf {
        if let Some(ref custom) = self.options.install_dir {
            std::path::PathBuf::from(custom)
        } else {
            self.config.app_install_dir(name, version)
        }
    }

    /// Update the lock file with installation info.
    fn update_lock_file(
        &self,
        name: &str,
        version: &str,
        source_url: &str,
        resolved_url: &str,
        sha256: Option<String>,
        binaries: Vec<String>,
    ) -> Result<()> {
        let mut lock_file = LockFile::load(&self.config.lock_file)?;

        let package_info = create_package_info(
            version,
            source_url,
            &self.platform.as_string(),
            resolved_url,
            sha256,
            binaries,
        );

        lock_file.add_package(name.to_string(), package_info);
        lock_file
            .save(&self.config.lock_file)
            .with_context(|| "Failed to update lock file")
    }

    /// Print success message.
    fn print_success(
        &self,
        name: &str,
        version: &str,
        binaries: &[String],
        manifest: Option<&Manifest>,
    ) {
        if self.options.quiet {
            return;
        }

        println!("\n✓ Successfully installed {} v{}", name, version);

        if let Some(m) = manifest {
            if let Some(ref homepage) = m.package.homepage {
                println!("  Homepage: {}", homepage);
            }
            if let Some(ref repo) = m.package.repository {
                println!("  Repository: {}", repo);
            }
            if let Some(ref license) = m.package.license {
                println!("  License: {}", license);
            }
        }

        println!("\nBinaries installed:");
        for binary in binaries {
            println!("  - {}", binary);
        }
        println!("\nMake sure ~/.gitx/bin is in your PATH to use these tools.");
    }
}

/// Extract version from a filename.
fn extract_version_from_filename(filename: &str) -> Option<String> {
    // Remove common extensions first
    let name = filename
        .trim_end_matches(".gz")
        .trim_end_matches(".xz")
        .trim_end_matches(".bz2")
        .trim_end_matches(".zst")
        .trim_end_matches(".tar")
        .trim_end_matches(".zip")
        .trim_end_matches(".7z")
        .trim_end_matches(".rar")
        .trim_end_matches(".tgz");

    // Split by common separators
    let parts: Vec<&str> = name.split(|c: char| c == '-' || c == '_').collect();

    for part in parts {
        // Check if this looks like a version (X.Y or X.Y.Z pattern)
        let segments: Vec<&str> = part.split('.').collect();
        if segments.len() >= 2 && segments.len() <= 4 {
            if segments
                .iter()
                .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
            {
                return Some(part.to_string());
            }
        }
        // Check for v-prefixed version like v1.2.3
        if part.starts_with('v') || part.starts_with('V') {
            let rest = &part[1..];
            let segments: Vec<&str> = rest.split('.').collect();
            if segments.len() >= 2 && segments.len() <= 4 {
                if segments
                    .iter()
                    .all(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit()))
                {
                    return Some(rest.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_version_from_filename() {
        assert_eq!(
            extract_version_from_filename("tool-1.2.3-linux.tar.gz"),
            Some("1.2.3".to_string())
        );
        assert_eq!(
            extract_version_from_filename("app_v2.0.0_amd64.zip"),
            Some("2.0.0".to_string())
        );
        assert_eq!(
            extract_version_from_filename("tool-10.20.30.tar.gz"),
            Some("10.20.30".to_string())
        );
    }

    #[test]
    fn test_extract_version_no_version() {
        assert_eq!(extract_version_from_filename("tool.tar.gz"), None);
    }

    #[test]
    fn test_installer_creation() {
        let config = Config::new().unwrap();
        let options = InstallOptions::default();
        let installer = Installer::new(config, options);
        assert!(!installer.options.force);
    }

    #[test]
    fn test_installer_with_platform_override() {
        let config = Config::new().unwrap();
        let mut options = InstallOptions::default();
        options.platform_override = Some("linux-x86_64".to_string());
        let installer = Installer::new(config, options);
        assert_eq!(installer.platform.os, "linux");
    }
}
