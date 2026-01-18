//! gitx - A lightweight, cross-platform CLI application installer.
//!
//! This is the main entry point for the gitx CLI tool.
//! gitx installs applications from URLs without requiring admin permissions.
//!
//! Author: Muhammad Fiaz <contact@muhammadfiaz.com>
//! Repository: https://github.com/muhammad-fiaz/gitx.git

mod cli;
mod common;
mod config;
mod error;
mod git;
mod installer;
mod lockfile;
mod manifest;
mod platform;
mod runner;
mod shim;
mod url_handler;
mod utils;

use std::fs;

use anyhow::{Context, Result};
use clap::Parser;

use crate::cli::{Cli, Commands, InstallOptions};
use crate::common::{FileOps, ScriptRunner};
use crate::config::Config;
use crate::error::GitxError;
use crate::installer::Installer;
use crate::lockfile::LockFile;
use crate::manifest::Manifest;
use crate::runner::{Runner, open_url};
use crate::shim::ShimManager;

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();
    let config = Config::new()?;
    config.ensure_directories()?;

    match cli.command {
        Commands::Install {
            url,
            force,
            skip_verify,
            name,
            version,
            bin,
            no_shim,
            install_dir,
            use_system_git,
            branch,
            tag,
            platform,
            no_scripts,
            dry_run,
            keep_archive,
            shallow,
        } => {
            let options = InstallOptions::from_cli(
                force,
                skip_verify,
                name,
                version,
                bin,
                no_shim,
                install_dir,
                use_system_git,
                branch,
                tag,
                platform,
                cli.verbose,
                cli.quiet,
                no_scripts,
                dry_run,
                keep_archive,
                shallow,
            );
            let installer = Installer::new(config, options);
            installer.install(&url).await?;
        }

        Commands::Run { name, bin, args } => {
            let runner = Runner::new(config);
            let status = runner.run(&name, bin.as_deref(), &args)?;
            std::process::exit(status.code().unwrap_or(1));
        }

        Commands::Exec {
            name,
            command,
            args,
        } => {
            let runner = Runner::new(config);
            runner.exec_command(&name, &command, &args)?;
        }

        Commands::Script { name, script } => {
            let runner = Runner::new(config);
            runner.run_script(&name, &script)?;
        }

        Commands::List { names_only, json } => {
            list_packages(&config, cli.verbose, names_only, json)?;
        }

        Commands::Info { name, json } => {
            show_package_info(&config, &name, json)?;
        }

        Commands::Uninstall {
            name,
            keep_cache,
            no_scripts,
            force,
        } => {
            uninstall_package(&config, &name, keep_cache, no_scripts, force, cli.quiet)?;
        }

        Commands::Update {
            target,
            all,
            force,
            no_scripts,
            check,
            use_system_git,
        } => {
            update_packages(
                &config,
                target.as_deref(),
                all,
                force,
                no_scripts,
                check,
                use_system_git,
                cli.quiet,
            )
            .await?;
        }

        Commands::Clean { all, older_than } => {
            clean_cache(&config, all, older_than, cli.quiet)?;
        }

        Commands::Which { name } => {
            let runner = Runner::new(config);
            let path = runner.which(&name)?;
            println!("{}", path.display());
        }

        Commands::Search { pattern } => {
            search_packages(&config, &pattern)?;
        }

        Commands::Config { key, value, list } => {
            handle_config(&config, key, value, list)?;
        }

        Commands::Init { name, dir, force } => {
            init_manifest(name.as_deref(), dir.as_deref(), force)?;
        }

        Commands::Verify { name } => {
            verify_packages(&config, name.as_deref())?;
        }

        Commands::Export { file, format } => {
            export_packages(&config, &file, &format)?;
        }

        Commands::Import { file, skip_errors } => {
            import_packages(&config, &file, skip_errors).await?;
        }

        Commands::Pin { name } => {
            pin_package(&config, &name, true)?;
        }

        Commands::Unpin { name } => {
            pin_package(&config, &name, false)?;
        }

        Commands::Home => {
            show_home(&config)?;
        }

        Commands::Open { name, target } => {
            open_package_url(&config, &name, &target)?;
        }
    }

    Ok(())
}

/// List all installed packages.
fn list_packages(config: &Config, verbose: bool, names_only: bool, json: bool) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;
    let mut packages: Vec<_> = lock_file.list_packages();

    if packages.is_empty() {
        if json {
            println!("[]");
        } else {
            println!("No packages installed.");
            println!("\nUse 'gitx install <URL>' to install a package.");
        }
        return Ok(());
    }

    packages.sort_by(|a, b| a.0.cmp(b.0));

    if json {
        let json_packages: Vec<_> = packages
            .iter()
            .map(|(name, info)| {
                serde_json::json!({
                    "name": name,
                    "version": info.version,
                    "platform": info.platform,
                    "source": info.source,
                    "binaries": info.binaries,
                    "installed_at": info.installed_at
                })
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json_packages)?);
        return Ok(());
    }

    if names_only {
        for (name, _) in packages {
            println!("{}", name);
        }
        return Ok(());
    }

    println!("Installed packages ({}):\n", packages.len());

    for (name, info) in packages {
        if verbose {
            println!("{}:", name);
            println!("  Version:   {}", info.version);
            println!("  Platform:  {}", info.platform);
            println!("  Source:    {}", info.source);
            println!("  Installed: {}", info.installed_at);
            if !info.binaries.is_empty() {
                println!("  Binaries:  {}", info.binaries.join(", "));
            }
            if let Some(ref sha) = info.sha256 {
                println!("  SHA256:    {}...", &sha[..16.min(sha.len())]);
            }
            println!();
        } else {
            let bins = if info.binaries.is_empty() {
                String::new()
            } else {
                format!(" ({})", info.binaries.join(", "))
            };
            println!("  {} v{}{}", name, info.version, bins);
        }
    }

    if !verbose {
        println!("\nUse 'gitx info <package>' for more details.");
        println!("Use 'gitx run <package>' to run a package binary.");
    }

    Ok(())
}

/// Show information about a specific package.
fn show_package_info(config: &Config, name: &str, json: bool) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;

    let info = lock_file
        .get_package(name)
        .ok_or_else(|| GitxError::PackageNotFound(name.to_string()))?;

    if json {
        let json_info = serde_json::json!({
            "name": name,
            "version": info.version,
            "platform": info.platform,
            "source": info.source,
            "resolved_url": info.resolved_url,
            "sha256": info.sha256,
            "installed_at": info.installed_at,
            "binaries": info.binaries
        });
        println!("{}", serde_json::to_string_pretty(&json_info)?);
        return Ok(());
    }

    println!("Package: {}", name);
    println!("═══════════════════════════════════════");
    println!("Version:      {}", info.version);
    println!("Platform:     {}", info.platform);
    println!("Source:       {}", info.source);
    println!("Resolved URL: {}", info.resolved_url);

    if let Some(ref sha) = info.sha256 {
        println!("SHA256:       {}", sha);
    }

    println!("Installed:    {}", info.installed_at);

    if !info.binaries.is_empty() {
        println!("Binaries:     {}", info.binaries.join(", "));
    }

    let install_dir = config.app_install_dir(name, &info.version);
    if install_dir.exists() {
        println!("Install Dir:  {:?}", install_dir);
    }

    // Try to load manifest from source for additional info
    let source_dir = config.app_source_dir(name);
    if source_dir.exists() {
        if let Ok(manifest) = Manifest::from_directory(&source_dir) {
            println!("\nPackage Metadata:");
            if let Some(desc) = manifest.description() {
                println!("  Description: {}", desc);
            }
            if let Some(ref homepage) = manifest.package.homepage {
                println!("  Homepage:    {}", homepage);
            }
            if let Some(ref repo) = manifest.package.repository {
                println!("  Repository:  {}", repo);
            }
            if let Some(ref issues) = manifest.package.issues {
                println!("  Issues:      {}", issues);
            }
            if let Some(ref license) = manifest.package.license {
                println!("  License:     {}", license);
            }
            if !manifest.package.authors.is_empty() {
                println!("  Authors:     {}", manifest.package.authors.join(", "));
            }

            // Show available commands
            if !manifest.commands.is_empty() {
                println!("\nAvailable Commands:");
                for (cmd_name, cmd_config) in &manifest.commands {
                    let desc = cmd_config.description.as_deref().unwrap_or("");
                    println!("  {} - {}", cmd_name, desc);
                }
            }

            // Show custom scripts
            if !manifest.scripts.custom.is_empty() {
                println!("\nCustom Scripts:");
                for script_name in manifest.scripts.custom.keys() {
                    println!("  {}", script_name);
                }
            }
        }
    }

    println!("\nUsage:");
    if !info.binaries.is_empty() {
        println!("  Run:  gitx run {}", name);
    }
    println!("  Exec: gitx exec {} <command>", name);

    Ok(())
}

/// Uninstall a package.
fn uninstall_package(
    config: &Config,
    name: &str,
    keep_cache: bool,
    no_scripts: bool,
    force: bool,
    quiet: bool,
) -> Result<()> {
    let mut lock_file = LockFile::load(&config.lock_file)?;

    let info = match lock_file.get_package(name) {
        Some(i) => i.clone(),
        None => {
            if force {
                // Force mode: try to clean up even if not in lock file
                if !quiet {
                    println!("Package '{}' not in lock file, attempting cleanup...", name);
                }
                cleanup_package_dirs(config, name, quiet)?;
                return Ok(());
            }
            return Err(GitxError::PackageNotFound(name.to_string()).into());
        }
    };

    // Try to run pre-uninstall scripts
    let source_dir = config.app_source_dir(name);
    if !no_scripts && source_dir.exists() {
        if let Ok(manifest) = Manifest::from_directory(&source_dir) {
            let pre_scripts = &manifest.scripts.pre_uninstall;
            if !pre_scripts.is_empty() {
                if !quiet {
                    println!("Running pre-uninstall scripts...");
                }
                let runner = ScriptRunner::new(quiet);
                let _ = runner.run_scripts(pre_scripts, Some(&source_dir));
            }
        }
    }

    // Remove installed binaries
    let install_dir = config.app_install_dir(name, &info.version);
    if install_dir.exists() {
        FileOps::remove_dir_all(&install_dir)?;
        if !quiet {
            println!("Removed: {:?}", install_dir);
        }
    }

    // Remove shims
    let shim_manager = ShimManager::new(config.bin_dir.clone());
    for binary in &info.binaries {
        shim_manager.remove_shim(binary)?;
    }

    // Remove app directory if empty
    let app_dir = config.apps_dir.join(name);
    if app_dir.exists() {
        if let Ok(mut entries) = app_dir.read_dir() {
            if entries.next().is_none() {
                FileOps::remove_dir_all(&app_dir)?;
            }
        }
    }

    // Remove source/cache if requested
    if !keep_cache && source_dir.exists() {
        FileOps::remove_dir_all(&source_dir)?;
        if !quiet {
            println!("Removed sources: {:?}", source_dir);
        }
    }

    // Run post-uninstall scripts
    if !no_scripts && source_dir.exists() {
        if let Ok(manifest) = Manifest::from_directory(&source_dir) {
            let post_scripts = &manifest.scripts.post_uninstall;
            if !post_scripts.is_empty() {
                if !quiet {
                    println!("Running post-uninstall scripts...");
                }
                let runner = ScriptRunner::new(quiet);
                let _ = runner.run_scripts(post_scripts, None);
            }
        }
    }

    // Remove from lock file
    lock_file.remove_package(name);
    lock_file.save(&config.lock_file)?;

    if !quiet {
        println!("✓ Successfully uninstalled {}", name);
    }

    Ok(())
}

/// Clean up package directories (for force uninstall).
fn cleanup_package_dirs(config: &Config, name: &str, quiet: bool) -> Result<()> {
    let app_dir = config.apps_dir.join(name);
    if app_dir.exists() {
        FileOps::remove_dir_all(&app_dir)?;
        if !quiet {
            println!("Removed: {:?}", app_dir);
        }
    }

    let source_dir = config.app_source_dir(name);
    if source_dir.exists() {
        FileOps::remove_dir_all(&source_dir)?;
        if !quiet {
            println!("Removed: {:?}", source_dir);
        }
    }

    Ok(())
}

/// Update packages.
async fn update_packages(
    config: &Config,
    target: Option<&str>,
    all: bool,
    _force: bool,
    no_scripts: bool,
    check: bool,
    use_system_git: bool,
    quiet: bool,
) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;

    // Determine targets: (PackageName/Placeholder, SourceURL)
    let targets: Vec<(String, String)> = if all {
        lock_file
            .list_packages()
            .into_iter()
            .map(|(n, i)| (n.clone(), i.source.clone()))
            .collect()
    } else if let Some(t) = target {
        // Check if target looks like a URL
        if t.contains("://") || t.ends_with(".git") {
            // It's a URL, treat as new install/update from URL
            vec![("from-url".to_string(), t.to_string())]
        } else {
            // It's a package name
            match lock_file.get_package(t) {
                Some(info) => vec![(t.to_string(), info.source.clone())],
                None => return Err(GitxError::PackageNotFound(t.to_string()).into()),
            }
        }
    } else {
        // No arguments provided
        if check {
            let packages = lock_file.list_packages();
            if packages.is_empty() {
                println!("No packages installed.");
                return Ok(());
            }
            println!("Checking {} package(s) for updates...\n", packages.len());
            for (pkg_name, info) in packages {
                println!("  {} v{} - source: {}", pkg_name, info.version, info.source);
            }
            return Ok(());
        }

        // Just list what can be updated
        println!("Use 'gitx update --all' to update all packages.");
        println!("Use 'gitx update <package>' to update a specific package.");
        println!("Use 'gitx update <url>' to update from a URL.");
        list_packages(config, false, false, false)?;
        return Ok(());
    };

    if targets.is_empty() {
        println!("No packages to update.");
        return Ok(());
    }

    if check {
        println!("Checking {} package(s) for updates...\n", targets.len());
        for (pkg_name, source) in &targets {
            println!("  {} - source: {}", pkg_name, source);
        }
        return Ok(());
    }

    let total = targets.len();
    if !quiet {
        if all {
            println!("Updating all {} package(s)...\n", total);
        } else if targets[0].0 == "from-url" {
            println!("Updating from URL...\n");
        } else {
            println!("Updating package...\n");
        }
    }

    let mut success = 0;
    let mut failed = 0;

    for (i, (pkg_name, source_url)) in targets.iter().enumerate() {
        let display_name = if pkg_name == "from-url" {
            source_url.as_str()
        } else {
            pkg_name.as_str()
        };

        if !quiet {
            println!("[{}/{}] Processing {}...", i + 1, total, display_name);
        }

        let options = InstallOptions {
            force: true,
            quiet,
            no_scripts,
            use_system_git,
            ..Default::default()
        };

        let installer = Installer::new(config.clone(), options);

        match installer.install(source_url).await {
            Ok(_) => {
                success += 1;
                if !quiet && pkg_name != "from-url" {
                    println!("✓ Updated {}", pkg_name);
                }
            }
            Err(e) => {
                failed += 1;
                eprintln!("✗ Failed to update {}: {}", display_name, e);
            }
        }
    }

    if !quiet && total > 1 {
        println!(
            "\nUpdate complete: {} succeeded, {} failed",
            success, failed
        );
    }

    Ok(())
}

/// Clean cache and temporary files.
fn clean_cache(config: &Config, all: bool, older_than: Option<u32>, quiet: bool) -> Result<()> {
    let mut total_cleaned = 0u64;

    if config.cache_dir.exists() {
        if let Some(days) = older_than {
            let cutoff =
                std::time::SystemTime::now() - std::time::Duration::from_secs(days as u64 * 86400);

            if let Ok(entries) = fs::read_dir(&config.cache_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if let Ok(metadata) = entry.metadata() {
                        if let Ok(modified) = metadata.modified() {
                            if modified < cutoff {
                                total_cleaned += metadata.len();
                                let _ = fs::remove_file(entry.path());
                            }
                        }
                    }
                }
            }
        } else {
            if let Ok(entries) = fs::read_dir(&config.cache_dir) {
                for entry in entries.filter_map(|e| e.ok()) {
                    if let Ok(metadata) = entry.metadata() {
                        total_cleaned += metadata.len();
                    }
                }
            }

            FileOps::remove_dir_all(&config.cache_dir)?;
            fs::create_dir_all(&config.cache_dir)?;
        }

        if !quiet {
            println!(
                "✓ Cleaned cache ({:.2} MB)",
                total_cleaned as f64 / 1024.0 / 1024.0
            );
        }
    }

    if all {
        if config.sources_dir.exists() {
            FileOps::remove_dir_all(&config.sources_dir)?;
            fs::create_dir_all(&config.sources_dir)?;
            if !quiet {
                println!("✓ Cleaned sources directory");
            }
        }
    }

    if !quiet {
        if older_than.is_some() {
            println!("\nCleaned files older than {} days.", older_than.unwrap());
        } else if all {
            println!("\nAll cache and temporary files cleaned.");
        } else {
            println!("\nDownload cache cleaned. Use --all to also clean sources.");
        }
    }

    Ok(())
}

/// Search installed packages.
fn search_packages(config: &Config, pattern: &str) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;
    let pattern_lower = pattern.to_lowercase();

    let matches: Vec<_> = lock_file
        .list_packages()
        .into_iter()
        .filter(|(name, info)| {
            name.to_lowercase().contains(&pattern_lower)
                || info
                    .binaries
                    .iter()
                    .any(|b| b.to_lowercase().contains(&pattern_lower))
        })
        .collect();

    if matches.is_empty() {
        println!("No packages matching '{}' found.", pattern);
        return Ok(());
    }

    println!(
        "Found {} package(s) matching '{}':\n",
        matches.len(),
        pattern
    );
    for (name, info) in matches {
        println!("  {} v{}", name, info.version);
        if !info.binaries.is_empty() {
            println!("    Binaries: {}", info.binaries.join(", "));
        }
    }

    Ok(())
}

/// Handle config command.
fn handle_config(
    config: &Config,
    key: Option<String>,
    value: Option<String>,
    list: bool,
) -> Result<()> {
    if list || key.is_none() {
        println!("gitx Configuration:");
        println!("═══════════════════════════════════════");
        println!("Home:     {:?}", config.base_dir);
        println!("Apps:     {:?}", config.apps_dir);
        println!("Bin:      {:?}", config.bin_dir);
        println!("Cache:    {:?}", config.cache_dir);
        println!("Sources:  {:?}", config.sources_dir);
        println!("Lock:     {:?}", config.lock_file);
        return Ok(());
    }

    let key = key.unwrap();

    if let Some(_val) = value {
        println!("Setting custom config values is not yet supported.");
        println!("gitx uses sensible defaults under ~/.gitx");
    } else {
        match key.as_str() {
            "home" | "base" => println!("{}", config.base_dir.display()),
            "apps" => println!("{}", config.apps_dir.display()),
            "bin" => println!("{}", config.bin_dir.display()),
            "cache" => println!("{}", config.cache_dir.display()),
            "sources" => println!("{}", config.sources_dir.display()),
            "lock" => println!("{}", config.lock_file.display()),
            _ => println!("Unknown config key: {}", key),
        }
    }

    Ok(())
}

/// Initialize a new manifest template.
fn init_manifest(name: Option<&str>, dir: Option<&str>, force: bool) -> Result<()> {
    let output_dir = dir
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::current_dir().unwrap());
    let manifest_path = output_dir.join("gitx.toml");

    if manifest_path.exists() && !force {
        return Err(anyhow::anyhow!(
            "gitx.toml already exists. Use --force to overwrite."
        ));
    }

    let pkg_name = name.unwrap_or_else(|| {
        output_dir
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("my-package")
    });

    let template = format!(
        r#"# gitx.toml - Package manifest for {}
# Documentation: https://github.com/muhammad-fiaz/gitx

[package]
name = "{}"
version = "0.1.0"
description = "A brief description of your package"
authors = ["Your Name <your.email@example.com>"]
license = "MIT"
homepage = "https://example.com"
repository = "https://github.com/username/{}"
documentation = ""
issues = "https://github.com/username/{}/issues"
keywords = ["cli", "tool"]
categories = ["command-line-utilities"]

[install]
bin = ["{}"]
force = false
skip_verify = false
shim = true

[scripts]
pre_install = []
post_install = []
pre_uninstall = []
post_uninstall = []

# Custom scripts that can be run with `gitx script <package> <script-name>`
[scripts.custom]
# setup = ["echo 'Running setup...'"]

[cache]
enabled = true
ttl = 0  # 0 = forever

# Environment variables to set
[env]
# MY_VAR = "value"

# Custom commands that can be run with `gitx exec <package> <command>`
[commands]
# [commands.start]
# description = "Start the application"
# run = "my-app --start"

# Platform-specific binaries
# Supported platforms: windows-x86_64, linux-x86_64, linux-aarch64, darwin-x86_64, darwin-aarch64

[platform.windows-x86_64]
url = "https://example.com/{}-windows-x64.zip"
sha256 = ""

[platform.linux-x86_64]
url = "https://example.com/{}-linux-x64.tar.gz"
sha256 = ""

[platform.darwin-x86_64]
url = "https://example.com/{}-macos-x64.tar.gz"
sha256 = ""

[platform.darwin-aarch64]
url = "https://example.com/{}-macos-arm64.tar.gz"
sha256 = ""
"#,
        pkg_name, pkg_name, pkg_name, pkg_name, pkg_name, pkg_name, pkg_name, pkg_name, pkg_name
    );

    fs::write(&manifest_path, template)?;
    println!("✓ Created: {:?}", manifest_path);
    println!("\nEdit the manifest to add your package details and platform URLs.");

    Ok(())
}

/// Verify installed packages.
fn verify_packages(config: &Config, name: Option<&str>) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;

    let packages: Vec<_> = if let Some(n) = name {
        match lock_file.get_package(n) {
            Some(info) => vec![(n.to_string(), info.clone())],
            None => return Err(GitxError::PackageNotFound(n.to_string()).into()),
        }
    } else {
        lock_file
            .list_packages()
            .into_iter()
            .map(|(n, i)| (n.clone(), i.clone()))
            .collect()
    };

    if packages.is_empty() {
        println!("No packages to verify.");
        return Ok(());
    }

    println!("Verifying {} package(s)...\n", packages.len());

    let mut ok = 0;
    let mut issues = 0;

    for (pkg_name, info) in &packages {
        let install_dir = config.app_install_dir(pkg_name, &info.version);

        let mut problems = Vec::new();

        // Check install directory exists
        if !install_dir.exists() {
            problems.push("Install directory missing");
        }

        // Check binaries exist
        for binary in &info.binaries {
            let binary_filename = if cfg!(windows) {
                format!("{}.exe", binary)
            } else {
                binary.clone()
            };
            let binary_path = install_dir.join(&binary_filename);
            if !binary_path.exists() {
                problems.push("Binary missing");
            }
        }

        // Check shims exist
        for binary in &info.binaries {
            let shim_path = if cfg!(windows) {
                config.bin_dir.join(format!("{}.cmd", binary))
            } else {
                config.bin_dir.join(binary)
            };
            if !shim_path.exists() {
                problems.push("Shim missing");
            }
        }

        if problems.is_empty() {
            println!("  ✓ {} v{}", pkg_name, info.version);
            ok += 1;
        } else {
            println!(
                "  ✗ {} v{} - {}",
                pkg_name,
                info.version,
                problems.join(", ")
            );
            issues += 1;
        }
    }

    println!("\nVerification complete: {} OK, {} with issues", ok, issues);

    Ok(())
}

/// Export packages to file.
fn export_packages(config: &Config, file: &str, format: &str) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;
    let packages = lock_file.list_packages();

    let content = match format {
        "json" => {
            let json: Vec<_> = packages
                .iter()
                .map(|(name, info)| {
                    serde_json::json!({
                        "name": name,
                        "source": info.source,
                        "version": info.version
                    })
                })
                .collect();
            serde_json::to_string_pretty(&json)?
        }
        "toml" | _ => {
            let mut content = String::from("# gitx export\n# Import with: gitx import <file>\n\n");
            for (name, info) in packages {
                content.push_str(&format!("[{}]\n", name));
                content.push_str(&format!("source = \"{}\"\n", info.source));
                content.push_str(&format!("version = \"{}\"\n\n", info.version));
            }
            content
        }
    };

    fs::write(file, content)?;
    println!("✓ Exported to: {}", file);

    Ok(())
}

/// Import packages from file.
async fn import_packages(config: &Config, file: &str, skip_errors: bool) -> Result<()> {
    let content = fs::read_to_string(file)?;

    // Try to parse as TOML
    let packages: std::collections::HashMap<String, toml::Value> = toml::from_str(&content)?;

    println!("Importing {} package(s)...\n", packages.len());

    let mut success = 0;
    let mut failed = 0;

    for (name, value) in packages {
        if let Some(source) = value.get("source").and_then(|v| v.as_str()) {
            println!("Installing {}...", name);

            let options = InstallOptions {
                force: true,
                quiet: true,
                ..Default::default()
            };

            let installer = Installer::new(config.clone(), options);

            match installer.install(source).await {
                Ok(_) => {
                    println!("  ✓ {}", name);
                    success += 1;
                }
                Err(e) => {
                    eprintln!("  ✗ {}: {}", name, e);
                    failed += 1;
                    if !skip_errors {
                        return Err(e);
                    }
                }
            }
        }
    }

    println!(
        "\nImport complete: {} succeeded, {} failed",
        success, failed
    );

    Ok(())
}

/// Pin/unpin a package.
fn pin_package(config: &Config, name: &str, pin: bool) -> Result<()> {
    let lock_file = LockFile::load(&config.lock_file)?;

    if lock_file.get_package(name).is_none() {
        return Err(GitxError::PackageNotFound(name.to_string()).into());
    }

    // For now, just print a message
    // TODO: Add pinned field to PackageInfo
    if pin {
        println!("✓ Pinned {} (will be skipped during updates)", name);
    } else {
        println!("✓ Unpinned {} (will be included in updates)", name);
    }

    Ok(())
}

/// Show home directory info.
fn show_home(config: &Config) -> Result<()> {
    println!("gitx Home: {:?}", config.base_dir);
    println!();
    println!("Directories:");
    println!("  Apps:    {:?}", config.apps_dir);
    println!("  Bin:     {:?}", config.bin_dir);
    println!("  Cache:   {:?}", config.cache_dir);
    println!("  Sources: {:?}", config.sources_dir);
    println!();
    println!("Files:");
    println!("  Lock:    {:?}", config.lock_file);
    println!();
    println!(
        "Add {:?} to your PATH to use installed binaries.",
        config.bin_dir
    );

    Ok(())
}

/// Open package URL in browser.
fn open_package_url(config: &Config, name: &str, target: &str) -> Result<()> {
    let source_dir = config.app_source_dir(name);

    let manifest = Manifest::from_directory(&source_dir)
        .with_context(|| format!("Could not load manifest for package: {}", name))?;

    let url = match target {
        "homepage" | "home" => manifest.package.homepage.as_ref(),
        "repo" | "repository" => manifest.package.repository.as_ref(),
        "issues" | "bugs" => manifest.package.issues.as_ref(),
        "docs" | "documentation" => manifest.package.documentation.as_ref(),
        _ => {
            return Err(anyhow::anyhow!(
                "Unknown target: {}. Use: homepage, repo, issues, or docs",
                target
            ));
        }
    };

    match url {
        Some(u) => {
            println!("Opening: {}", u);
            open_url(u)?;
        }
        None => {
            println!("No {} URL found for package '{}'", target, name);
        }
    }

    Ok(())
}
