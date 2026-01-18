//! Binary and command runner module.
//!
//! Provides functionality to run installed package binaries and custom commands.

use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};

use anyhow::{Context, Result};

use crate::config::Config;
use crate::error::GitxError;
use crate::lockfile::LockFile;
use crate::manifest::Manifest;
use crate::platform::Platform;

/// Binary runner for executing installed package binaries.
pub struct Runner {
    config: Config,
    platform: Platform,
}

impl Runner {
    /// Create a new runner.
    pub fn new(config: Config) -> Self {
        Self {
            config,
            platform: Platform::current(),
        }
    }

    /// Run a package binary with arguments.
    pub fn run(&self, package: &str, binary: Option<&str>, args: &[String]) -> Result<ExitStatus> {
        let lock_file = LockFile::load(&self.config.lock_file)?;

        let info = lock_file
            .get_package(package)
            .ok_or_else(|| GitxError::PackageNotFound(package.to_string()))?;

        // Determine which binary to run
        let binary_name = if let Some(b) = binary {
            b.to_string()
        } else if info.binaries.len() == 1 {
            info.binaries[0].clone()
        } else if info.binaries.is_empty() {
            package.to_string()
        } else {
            return Err(anyhow::anyhow!(
                "Package '{}' has multiple binaries: {}. Use --bin to specify which one.",
                package,
                info.binaries.join(", ")
            ));
        };

        let binary_path = self.find_binary(package, &info.version, &binary_name)?;

        println!("Running: {:?}", binary_path);

        let status = Command::new(&binary_path)
            .args(args)
            .stdin(Stdio::inherit())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .status()
            .with_context(|| format!("Failed to run: {:?}", binary_path))?;

        Ok(status)
    }

    /// Execute a custom command from the manifest.
    pub fn exec_command(&self, package: &str, command: &str, args: &[String]) -> Result<()> {
        let lock_file = LockFile::load(&self.config.lock_file)?;

        let info = lock_file
            .get_package(package)
            .ok_or_else(|| GitxError::PackageNotFound(package.to_string()))?;

        // Load manifest from source directory
        let source_dir = self.config.app_source_dir(package);
        let manifest = if source_dir.exists() {
            Manifest::from_directory(&source_dir).ok()
        } else {
            None
        };

        let cmd_config = manifest
            .as_ref()
            .and_then(|m| m.get_command(command))
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "Command '{}' not found in package '{}' manifest.\nAvailable commands: {}",
                    command,
                    package,
                    manifest
                        .as_ref()
                        .map(|m| m
                            .commands
                            .keys()
                            .map(|k| k.as_str())
                            .collect::<Vec<_>>()
                            .join(", "))
                        .unwrap_or_else(|| "none".to_string())
                )
            })?;

        let install_dir = self.config.app_install_dir(package, &info.version);

        // Build the command
        let full_cmd = if args.is_empty() {
            cmd_config.run.clone()
        } else {
            format!("{} {}", cmd_config.run, args.join(" "))
        };

        // Determine CWD
        let cwd_path = if let Some(ref cwd) = cmd_config.cwd {
            let path = install_dir.join(cwd);
            if path.exists() {
                Some(path)
            } else {
                eprintln!(
                    "Warning: Configured cwd {:?} does not exist, using install dir.",
                    path
                );
                Some(install_dir.clone())
            }
        } else if install_dir.exists() {
            Some(install_dir.clone())
        } else {
            None
        };

        let mut runner = crate::common::ScriptRunner::new(false).with_envs(cmd_config.env.clone());

        // Add install dir to PATH
        if let Ok(path) = std::env::var("PATH") {
            let new_path = format!(
                "{}{}{}",
                install_dir.display(),
                std::path::MAIN_SEPARATOR,
                path
            );
            runner = runner.with_env("PATH", &new_path);
        }

        runner.run_script(&full_cmd, cwd_path.as_deref())?;

        Ok(())
    }

    /// Run a custom script from the manifest.
    pub fn run_script(&self, package: &str, script_name: &str) -> Result<()> {
        let lock_file = LockFile::load(&self.config.lock_file)?;

        let info = lock_file
            .get_package(package)
            .ok_or_else(|| GitxError::PackageNotFound(package.to_string()))?;

        // Load manifest from source directory
        let source_dir = self.config.app_source_dir(package);
        let manifest = Manifest::from_directory(&source_dir)
            .with_context(|| format!("Could not load manifest for package: {}", package))?;

        let scripts = manifest.scripts.custom.get(script_name).ok_or_else(|| {
            anyhow::anyhow!(
                "Script '{}' not found in package '{}' manifest.\nAvailable scripts: {}",
                script_name,
                package,
                manifest
                    .scripts
                    .custom
                    .keys()
                    .map(|k| k.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        })?;

        let install_dir = self.config.app_install_dir(package, &info.version);

        let runner = crate::common::ScriptRunner::new(false);
        runner.run_scripts(scripts, Some(&install_dir))?;

        Ok(())
    }

    /// Find the binary path for a package.
    fn find_binary(&self, package: &str, version: &str, binary_name: &str) -> Result<PathBuf> {
        let install_dir = self.config.app_install_dir(package, version);

        let binary_filename = if self.platform.is_windows() {
            format!("{}.exe", binary_name)
        } else {
            binary_name.to_string()
        };

        // Check direct path
        let direct_path = install_dir.join(&binary_filename);
        if direct_path.exists() {
            return Ok(direct_path);
        }

        // Check bin subdirectory
        let bin_path = install_dir.join("bin").join(&binary_filename);
        if bin_path.exists() {
            return Ok(bin_path);
        }

        // Check without .exe on Windows (might be a script)
        if self.platform.is_windows() {
            let script_path = install_dir.join(binary_name);
            if script_path.exists() {
                return Ok(script_path);
            }
        }

        Err(GitxError::BinaryNotFound(format!("{} in {:?}", binary_filename, install_dir)).into())
    }

    /// Get the path to a binary (for 'which' command).
    pub fn which(&self, binary_name: &str) -> Result<PathBuf> {
        let lock_file = LockFile::load(&self.config.lock_file)?;

        // Search all installed packages for this binary
        for (name, info) in lock_file.list_packages() {
            if info.binaries.contains(&binary_name.to_string()) || name == binary_name {
                if let Ok(path) = self.find_binary(name, &info.version, binary_name) {
                    return Ok(path);
                }
            }
        }

        // Also check the shim directory
        let shim_path = self.config.bin_dir.join(if self.platform.is_windows() {
            format!("{}.cmd", binary_name)
        } else {
            binary_name.to_string()
        });

        if shim_path.exists() {
            return Ok(shim_path);
        }

        Err(anyhow::anyhow!(
            "Binary '{}' not found in any installed package",
            binary_name
        ))
    }
}

/// Open a URL in the default browser.
pub fn open_url(url: &str) -> Result<()> {
    #[cfg(target_os = "windows")]
    {
        Command::new("cmd")
            .args(["/C", "start", "", url])
            .spawn()
            .with_context(|| format!("Failed to open URL: {}", url))?;
    }

    #[cfg(target_os = "macos")]
    {
        Command::new("open")
            .arg(url)
            .spawn()
            .with_context(|| format!("Failed to open URL: {}", url))?;
    }

    #[cfg(target_os = "linux")]
    {
        Command::new("xdg-open")
            .arg(url)
            .spawn()
            .with_context(|| format!("Failed to open URL: {}", url))?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_runner_creation() {
        let config = Config::new().unwrap();
        let runner = Runner::new(config);
        assert!(!runner.platform.os.is_empty());
    }
}
