//! Manifest parsing module.
//!
//! Parses gitx.toml manifest files that define package metadata,
//! platform-specific binaries, and custom installation scripts.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

use crate::error::GitxError;
use crate::platform::Platform;

/// Accepted manifest filenames at repository root.
pub const MANIFEST_FILENAMES: [&str; 2] = ["gitx.toml", ".gitx.toml"];

/// Complete package manifest structure.
///
/// Example manifest:
/// ```toml
/// [package]
/// name = "mytool"
/// version = "1.2.0"
/// description = "A powerful CLI tool"
/// authors = ["Author Name <author@example.com>"]
/// license = "MIT"
/// homepage = "https://example.com"
/// repository = "https://github.com/user/mytool"
/// documentation = "https://docs.example.com"
/// issues = "https://github.com/user/mytool/issues"
/// keywords = ["cli", "tool"]
/// categories = ["command-line-utilities"]
///
/// [install]
/// bin = ["mytool"]
/// force = false
/// skip_verify = false
/// shim = true
///
/// [scripts]
/// pre_install = ["echo 'Starting installation...'"]
/// post_install = ["echo 'Installation complete!'"]
/// pre_uninstall = ["echo 'Removing...'"]
/// post_uninstall = ["echo 'Removed!'"]
///
/// [platform.windows-x86_64]
/// url = "https://example.com/mytool.zip"
/// sha256 = "..."
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Manifest {
    /// Package metadata section.
    pub package: PackageMetadata,

    /// Installation configuration.
    #[serde(default)]
    pub install: InstallConfig,

    /// Custom scripts.
    #[serde(default)]
    pub scripts: ScriptsConfig,

    /// Cache configuration.
    #[serde(default)]
    pub cache: CacheConfig,

    /// Environment variables to set.
    #[serde(default)]
    pub env: HashMap<String, String>,

    /// Custom CLI commands defined in manifest.
    #[serde(default)]
    pub commands: HashMap<String, CommandConfig>,

    /// Platform-specific configurations.
    #[serde(default)]
    pub platform: HashMap<String, PlatformConfig>,

    /// Dependencies (other gitx packages).
    #[serde(default)]
    pub dependencies: HashMap<String, DependencyConfig>,
}

/// Package metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackageMetadata {
    /// Package name (required).
    pub name: String,

    /// Package version (required).
    pub version: String,

    /// Package description.
    #[serde(default)]
    pub description: Option<String>,

    /// Package authors.
    #[serde(default)]
    pub authors: Vec<String>,

    /// License identifier (e.g., "MIT", "Apache-2.0").
    #[serde(default)]
    pub license: Option<String>,

    /// License file path.
    #[serde(default)]
    pub license_file: Option<String>,

    /// Homepage URL.
    #[serde(default)]
    pub homepage: Option<String>,

    /// Repository URL (GitHub, GitLab, etc.).
    #[serde(default)]
    pub repository: Option<String>,

    /// Documentation URL.
    #[serde(default)]
    pub documentation: Option<String>,

    /// Issues/bug tracker URL.
    #[serde(default)]
    pub issues: Option<String>,

    /// Changelog URL or file path.
    #[serde(default)]
    pub changelog: Option<String>,

    /// Keywords for discovery.
    #[serde(default)]
    pub keywords: Vec<String>,

    /// Categories for classification.
    #[serde(default)]
    pub categories: Vec<String>,

    /// Readme file path.
    #[serde(default)]
    pub readme: Option<String>,

    /// Minimum gitx version required.
    #[serde(default)]
    pub min_gitx_version: Option<String>,

    /// Whether this is a private package.
    #[serde(default)]
    pub private: bool,
}

/// Installation configuration.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InstallConfig {
    /// Binary names to install and create shims for.
    #[serde(default)]
    pub bin: Vec<String>,

    /// Force reinstall by default.
    #[serde(default)]
    pub force: bool,

    /// Skip checksum verification by default.
    #[serde(default)]
    pub skip_verify: bool,

    /// Create shims (default: true).
    #[serde(default = "default_true")]
    pub shim: bool,

    /// Files to extract from archive (extract all if empty).
    #[serde(default)]
    pub extract: Vec<String>,

    /// Files to copy after extraction.
    #[serde(default)]
    pub copy: Vec<CopyConfig>,

    /// Symlinks to create.
    #[serde(default)]
    pub symlinks: Vec<SymlinkConfig>,

    /// Directory where binaries are located within the archive.
    #[serde(default)]
    pub bin_dir: Option<String>,

    /// Keep extracted files (don't move to install dir).
    #[serde(default)]
    pub keep_extracted: bool,

    /// Wrapper scripts instead of direct shims.
    #[serde(default)]
    pub wrappers: Vec<WrapperConfig>,
}

/// Copy configuration for post-extraction file copying.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CopyConfig {
    pub from: String,
    pub to: String,
}

/// Symlink configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SymlinkConfig {
    pub source: String,
    pub target: String,
}

/// Wrapper script configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WrapperConfig {
    pub name: String,
    pub cmd: String,
    #[serde(default)]
    pub args: Vec<String>,
}

/// Scripts configuration for lifecycle hooks.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ScriptsConfig {
    /// Commands to run before installation.
    #[serde(default)]
    pub pre_install: Vec<String>,

    /// Commands to run after installation.
    #[serde(default)]
    pub post_install: Vec<String>,

    /// Commands to run before uninstallation.
    #[serde(default)]
    pub pre_uninstall: Vec<String>,

    /// Commands to run after uninstallation.
    #[serde(default)]
    pub post_uninstall: Vec<String>,

    /// Commands to run before update.
    #[serde(default)]
    pub pre_update: Vec<String>,

    /// Commands to run after update.
    #[serde(default)]
    pub post_update: Vec<String>,

    /// Custom script commands (key = script name).
    #[serde(default)]
    pub custom: HashMap<String, Vec<String>>,
}

/// Cache configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheConfig {
    /// Enable caching (default: true).
    #[serde(default = "default_true")]
    pub enabled: bool,

    /// Cache duration in seconds (0 = forever).
    #[serde(default)]
    pub ttl: u64,

    /// Files to cache.
    #[serde(default)]
    pub files: Vec<String>,
}

impl Default for CacheConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            ttl: 0,
            files: Vec::new(),
        }
    }
}

/// Custom CLI command configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CommandConfig {
    /// Command description.
    #[serde(default)]
    pub description: Option<String>,

    /// Shell command to execute.
    pub run: String,

    /// Working directory.
    #[serde(default)]
    pub cwd: Option<String>,

    /// Environment variables.
    #[serde(default)]
    pub env: HashMap<String, String>,

    /// Whether command requires installed package.
    #[serde(default)]
    pub requires_install: bool,
}

/// Platform-specific configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformConfig {
    /// Download URL for this platform's binary.
    pub url: String,

    /// SHA256 checksum for verification.
    #[serde(default)]
    pub sha256: Option<String>,

    /// SHA512 checksum (alternative).
    #[serde(default)]
    pub sha512: Option<String>,

    /// MD5 checksum (fallback).
    #[serde(default)]
    pub md5: Option<String>,

    /// Binary names for this platform (overrides top-level).
    #[serde(default)]
    pub bin: Option<Vec<String>>,

    /// Files to extract for this platform.
    #[serde(default)]
    pub extract: Option<Vec<String>>,

    /// Archive format override (auto-detected if not specified).
    #[serde(default)]
    pub format: Option<String>,

    /// Pre-install scripts for this platform.
    #[serde(default)]
    pub pre_install: Vec<String>,

    /// Post-install scripts for this platform.
    #[serde(default)]
    pub post_install: Vec<String>,

    /// Binary directory within archive for this platform.
    #[serde(default)]
    pub bin_dir: Option<String>,

    /// Custom extraction command (overrides built-in).
    #[serde(default)]
    pub extract_cmd: Option<String>,
}

/// Dependency configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DependencyConfig {
    /// URL to install from.
    #[serde(default)]
    pub url: Option<String>,

    /// Version constraint.
    #[serde(default)]
    pub version: Option<String>,

    /// Git branch.
    #[serde(default)]
    pub branch: Option<String>,

    /// Git tag.
    #[serde(default)]
    pub tag: Option<String>,

    /// Whether dependency is optional.
    #[serde(default)]
    pub optional: bool,
}

fn default_true() -> bool {
    true
}

impl Manifest {
    /// Load manifest from a directory.
    pub fn from_directory(dir: &Path) -> Result<Self> {
        for filename in MANIFEST_FILENAMES {
            let manifest_path = dir.join(filename);
            if manifest_path.exists() {
                return Self::from_file(&manifest_path);
            }
        }
        Err(GitxError::ManifestNotFound.into())
    }

    /// Load manifest from a file path.
    pub fn from_file(path: &Path) -> Result<Self> {
        let content = fs::read_to_string(path)
            .with_context(|| format!("Failed to read manifest file: {:?}", path))?;
        Self::from_str(&content)
    }

    /// Parse manifest from a TOML string.
    pub fn from_str(content: &str) -> Result<Self> {
        let manifest: Manifest =
            toml::from_str(content).map_err(|e| GitxError::InvalidManifest(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validate the manifest content.
    fn validate(&self) -> Result<()> {
        if self.package.name.is_empty() {
            return Err(
                GitxError::InvalidManifest("Package name cannot be empty".to_string()).into(),
            );
        }
        if self.package.version.is_empty() {
            return Err(
                GitxError::InvalidManifest("Package version cannot be empty".to_string()).into(),
            );
        }
        Ok(())
    }

    /// Get package name.
    pub fn name(&self) -> &str {
        &self.package.name
    }

    /// Get package version.
    pub fn version(&self) -> &str {
        &self.package.version
    }

    /// Get package description.
    pub fn description(&self) -> Option<&str> {
        self.package.description.as_deref()
    }

    /// Get platform configuration for the current or specified platform.
    pub fn get_platform_config(&self, platform: &Platform) -> Result<&PlatformConfig> {
        for alias in platform.aliases() {
            if let Some(config) = self.platform.get(&alias) {
                return Ok(config);
            }
        }

        let available: Vec<&String> = self.platform.keys().collect();
        let available_str = if available.is_empty() {
            "none".to_string()
        } else {
            available
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };

        Err(GitxError::UnsupportedPlatform {
            platform: platform.as_string(),
            available: available_str,
        }
        .into())
    }

    /// Get binary names for a specific platform.
    pub fn get_binaries(&self, platform: &Platform) -> Vec<String> {
        if let Ok(config) = self.get_platform_config(platform) {
            if let Some(bins) = &config.bin {
                return bins.clone();
            }
        }
        self.install.bin.clone()
    }

    /// Get all pre-install scripts (global + platform-specific).
    pub fn get_pre_install_scripts(&self, platform: &Platform) -> Vec<String> {
        let mut scripts = self.scripts.pre_install.clone();
        if let Ok(config) = self.get_platform_config(platform) {
            scripts.extend(config.pre_install.clone());
        }
        scripts
    }

    /// Get all post-install scripts (global + platform-specific).
    pub fn get_post_install_scripts(&self, platform: &Platform) -> Vec<String> {
        let mut scripts = self.scripts.post_install.clone();
        if let Ok(config) = self.get_platform_config(platform) {
            scripts.extend(config.post_install.clone());
        }
        scripts
    }

    /// Get custom command by name.
    #[allow(dead_code)]
    pub fn get_command(&self, name: &str) -> Option<&CommandConfig> {
        self.commands.get(name)
    }

    /// Check if caching is enabled.
    #[allow(dead_code)]
    pub fn is_cache_enabled(&self) -> bool {
        self.cache.enabled
    }

    /// Check if this is a force install package.
    pub fn is_force(&self) -> bool {
        self.install.force
    }

    /// Check if verification should be skipped.
    pub fn should_skip_verify(&self) -> bool {
        self.install.skip_verify
    }

    /// Check if shims should be created.
    pub fn should_create_shim(&self) -> bool {
        self.install.shim
    }
}

/// Backwards compatible simple manifest format.
/// Allows users to use flat structure for simple packages.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
#[allow(dead_code)]
pub enum ManifestFormat {
    /// Full manifest with [package] section.
    Full(Manifest),
    /// Simple flat manifest for backwards compatibility.
    Simple(SimpleManifest),
}

/// Simple manifest format for backwards compatibility.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimpleManifest {
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub bin: Vec<String>,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub license: Option<String>,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub force: bool,
    #[serde(default)]
    pub skip_verify: bool,
    #[serde(default)]
    pub platform: HashMap<String, PlatformConfig>,
}

impl SimpleManifest {
    /// Convert to full manifest format.
    pub fn to_manifest(self) -> Manifest {
        Manifest {
            package: PackageMetadata {
                name: self.name,
                version: self.version,
                description: self.description,
                authors: Vec::new(),
                license: self.license,
                license_file: None,
                homepage: self.homepage,
                repository: self.repository,
                documentation: None,
                issues: None,
                changelog: None,
                keywords: Vec::new(),
                categories: Vec::new(),
                readme: None,
                min_gitx_version: None,
                private: false,
            },
            install: InstallConfig {
                bin: self.bin,
                force: self.force,
                skip_verify: self.skip_verify,
                shim: true,
                extract: Vec::new(),
                copy: Vec::new(),
                symlinks: Vec::new(),
                bin_dir: None,
                keep_extracted: false,
                wrappers: Vec::new(),
            },
            scripts: ScriptsConfig::default(),
            cache: CacheConfig::default(),
            env: HashMap::new(),
            commands: HashMap::new(),
            platform: self.platform,
            dependencies: HashMap::new(),
        }
    }
}

/// Parse manifest supporting both formats.
pub fn parse_manifest(content: &str) -> Result<Manifest> {
    // Try full format first
    if let Ok(manifest) = toml::from_str::<Manifest>(content) {
        manifest.validate()?;
        return Ok(manifest);
    }

    // Try simple format
    let simple: SimpleManifest =
        toml::from_str(content).map_err(|e| GitxError::InvalidManifest(e.to_string()))?;

    let manifest = simple.to_manifest();
    manifest.validate()?;
    Ok(manifest)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_full_manifest() {
        let toml = r#"
            [package]
            name = "mytool"
            version = "1.2.0"
            description = "A powerful CLI tool"
            authors = ["John Doe <john@example.com>"]
            license = "MIT"
            homepage = "https://example.com"
            repository = "https://github.com/user/mytool"
            issues = "https://github.com/user/mytool/issues"
            keywords = ["cli", "tool"]

            [install]
            bin = ["mytool"]
            force = false
            skip_verify = false

            [scripts]
            pre_install = ["echo 'Installing...'"]
            post_install = ["echo 'Done!'"]

            [platform.linux-x86_64]
            url = "https://example.com/mytool.tar.gz"
            sha256 = "abc123"
        "#;

        let manifest = parse_manifest(toml).unwrap();
        assert_eq!(manifest.name(), "mytool");
        assert_eq!(manifest.version(), "1.2.0");
        assert_eq!(manifest.package.license, Some("MIT".to_string()));
        assert!(manifest.platform.contains_key("linux-x86_64"));
    }

    #[test]
    fn test_parse_simple_manifest() {
        let toml = r#"
            name = "mytool"
            version = "1.2.0"
            bin = ["mytool"]

            [platform.linux-x86_64]
            url = "https://example.com/mytool.tar.gz"
            sha256 = "abc123"
        "#;

        let manifest = parse_manifest(toml).unwrap();
        assert_eq!(manifest.name(), "mytool");
        assert_eq!(manifest.version(), "1.2.0");
    }

    #[test]
    fn test_get_platform_config() {
        let toml = r#"
            [package]
            name = "mytool"
            version = "1.2.0"

            [install]
            bin = ["mytool"]

            [platform.linux-x86_64]
            url = "https://example.com/mytool.tar.gz"
        "#;

        let manifest = parse_manifest(toml).unwrap();
        let platform = Platform {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
        };
        let config = manifest.get_platform_config(&platform).unwrap();
        assert_eq!(config.url, "https://example.com/mytool.tar.gz");
    }

    #[test]
    fn test_custom_commands() {
        let toml = r#"
            [package]
            name = "mytool"
            version = "1.0.0"

            [install]
            bin = ["mytool"]

            [commands.run]
            description = "Run the tool"
            run = "mytool --start"

            [platform.linux-x86_64]
            url = "https://example.com/mytool.tar.gz"
        "#;

        let manifest = parse_manifest(toml).unwrap();
        let cmd = manifest.get_command("run").unwrap();
        assert_eq!(cmd.run, "mytool --start");
    }

    #[test]
    fn test_scripts_config() {
        let toml = r#"
            [package]
            name = "mytool"
            version = "1.0.0"

            [install]
            bin = ["mytool"]

            [scripts]
            pre_install = ["echo 'before'"]
            post_install = ["echo 'after'"]

            [platform.linux-x86_64]
            url = "https://example.com/mytool.tar.gz"
        "#;

        let manifest = parse_manifest(toml).unwrap();
        assert_eq!(manifest.scripts.pre_install, vec!["echo 'before'"]);
        assert_eq!(manifest.scripts.post_install, vec!["echo 'after'"]);
    }

    #[test]
    fn test_cache_config() {
        let toml = r#"
            [package]
            name = "mytool"
            version = "1.0.0"

            [install]
            bin = ["mytool"]

            [cache]
            enabled = true
            ttl = 3600

            [platform.linux-x86_64]
            url = "https://example.com/mytool.tar.gz"
        "#;

        let manifest = parse_manifest(toml).unwrap();
        assert!(manifest.is_cache_enabled());
        assert_eq!(manifest.cache.ttl, 3600);
    }
}
