//! CLI argument parsing module.
//!
//! Provides command-line interface definitions using clap derive macros.

use clap::{Parser, Subcommand};

/// gitx - A lightweight, cross-platform application installer.
///
/// Installs applications from URLs without requiring admin/root permissions.
/// Works with any Git provider (GitHub, GitLab, Codeberg, Gitea, self-hosted, etc).
#[derive(Parser, Debug)]
#[command(name = "gitx")]
#[command(author = "Muhammad Fiaz <contact@muhammadfiaz.com>")]
#[command(version = "0.0.0")]
#[command(about = "A lightweight, cross-platform CLI application installer", long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Commands,

    /// Enable verbose output for debugging.
    #[arg(short, long, global = true)]
    pub verbose: bool,

    /// Suppress all output except errors.
    #[arg(short, long, global = true)]
    pub quiet: bool,
}

/// Available commands for gitx.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Install an application from a URL.
    Install {
        /// URL of the package to install.
        #[arg(value_name = "URL")]
        url: String,

        /// Force reinstall even if already installed.
        #[arg(short, long)]
        force: bool,

        /// Skip checksum verification.
        #[arg(long)]
        skip_verify: bool,

        /// Override the package name from manifest.
        #[arg(long, value_name = "NAME")]
        name: Option<String>,

        /// Override the version from manifest.
        #[arg(long, value_name = "VERSION")]
        version: Option<String>,

        /// Specify binary names to install (comma-separated).
        #[arg(long, value_name = "BINS", value_delimiter = ',')]
        bin: Option<Vec<String>>,

        /// Skip creating shims in bin directory.
        #[arg(long)]
        no_shim: bool,

        /// Custom installation directory (default: ~/.gitx/apps).
        #[arg(long, value_name = "DIR")]
        install_dir: Option<String>,

        /// Use system git instead of built-in git support.
        #[arg(long)]
        use_system_git: bool,

        /// Git branch to checkout (default: default branch).
        #[arg(long, value_name = "BRANCH")]
        branch: Option<String>,

        /// Git tag to checkout.
        #[arg(long, value_name = "TAG")]
        tag: Option<String>,

        /// Specific platform override (e.g., linux-x86_64).
        #[arg(long, value_name = "PLATFORM")]
        platform: Option<String>,

        /// Skip pre/post install scripts.
        #[arg(long)]
        no_scripts: bool,

        /// Run only, don't install (dry run).
        #[arg(long)]
        dry_run: bool,

        /// Keep downloaded archive after installation.
        #[arg(long)]
        keep_archive: bool,

        /// Shallow clone (depth 1) for Git repositories.
        #[arg(long, default_value = "true")]
        shallow: bool,
    },

    /// Run an installed package binary.
    Run {
        /// Package name to run.
        #[arg(value_name = "PACKAGE")]
        name: String,

        /// Binary name to run (if package has multiple binaries).
        #[arg(long, value_name = "BIN")]
        bin: Option<String>,

        /// Arguments to pass to the binary.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Execute a custom command defined in package manifest.
    Exec {
        /// Package name.
        #[arg(value_name = "PACKAGE")]
        name: String,

        /// Command name from manifest [commands] section.
        #[arg(value_name = "COMMAND")]
        command: String,

        /// Arguments to pass to the command.
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },

    /// Run a script defined in package manifest.
    Script {
        /// Package name.
        #[arg(value_name = "PACKAGE")]
        name: String,

        /// Script name from manifest [scripts.custom] section.
        #[arg(value_name = "SCRIPT")]
        script: String,
    },

    /// List all installed packages.
    List {
        /// Show only package names (one per line).
        #[arg(long)]
        names_only: bool,

        /// Output in JSON format.
        #[arg(long)]
        json: bool,
    },

    /// Show information about an installed package.
    Info {
        /// Package name to show info for.
        #[arg(value_name = "PACKAGE")]
        name: String,

        /// Output in JSON format.
        #[arg(long)]
        json: bool,
    },

    /// Uninstall a package.
    Uninstall {
        /// Package name to uninstall.
        #[arg(value_name = "PACKAGE")]
        name: String,

        /// Keep cached files.
        #[arg(long)]
        keep_cache: bool,

        /// Skip pre/post uninstall scripts.
        #[arg(long)]
        no_scripts: bool,

        /// Force uninstall even if package not found in lock file.
        #[arg(short, long)]
        force: bool,
    },

    /// Update installed packages.
    ///
    /// Examples:
    ///   gitx update                    # Interactive: shows what can be updated
    ///   gitx update --all              # Update all installed packages
    ///   gitx update mypackage          # Update specific package by name
    ///   gitx update https://...        # Update/install from URL
    Update {
        /// Package name or URL to update. Use --all to update all packages.
        #[arg(value_name = "PACKAGE_OR_URL")]
        target: Option<String>,

        /// Update all installed packages.
        #[arg(short, long)]
        all: bool,

        /// Force update even if up-to-date.
        #[arg(short, long)]
        force: bool,

        /// Skip pre/post update scripts.
        #[arg(long)]
        no_scripts: bool,

        /// Check for updates only, don't install.
        #[arg(long)]
        check: bool,

        /// Use system git instead of built-in git support.
        #[arg(long)]
        use_system_git: bool,
    },

    /// Clean cache and temporary files.
    Clean {
        /// Remove all cached downloads.
        #[arg(long)]
        all: bool,

        /// Remove only files older than N days.
        #[arg(long, value_name = "DAYS")]
        older_than: Option<u32>,
    },

    /// Show which binary will be run.
    Which {
        /// Binary name to locate.
        #[arg(value_name = "BINARY")]
        name: String,
    },

    /// Search installed packages.
    Search {
        /// Search pattern.
        #[arg(value_name = "PATTERN")]
        pattern: String,
    },

    /// Show or modify gitx configuration.
    Config {
        /// Configuration key to get/set.
        #[arg(value_name = "KEY")]
        key: Option<String>,

        /// Value to set.
        #[arg(value_name = "VALUE")]
        value: Option<String>,

        /// List all configuration.
        #[arg(long)]
        list: bool,
    },

    /// Create a new gitx.toml manifest template.
    Init {
        /// Package name.
        #[arg(long, value_name = "NAME")]
        name: Option<String>,

        /// Output directory (default: current directory).
        #[arg(long, value_name = "DIR")]
        dir: Option<String>,

        /// Force overwrite existing manifest.
        #[arg(short, long)]
        force: bool,
    },

    /// Verify installed packages.
    Verify {
        /// Package name to verify (verifies all if not specified).
        #[arg(value_name = "PACKAGE")]
        name: Option<String>,
    },

    /// Export installed packages to a file.
    Export {
        /// Output file path.
        #[arg(value_name = "FILE")]
        file: String,

        /// Export format (toml, json, yaml).
        #[arg(long, value_name = "FORMAT", default_value = "toml")]
        format: String,
    },

    /// Import packages from an export file.
    Import {
        /// Input file path.
        #[arg(value_name = "FILE")]
        file: String,

        /// Skip errors and continue importing.
        #[arg(long)]
        skip_errors: bool,
    },

    /// Pin a package to prevent updates.
    Pin {
        /// Package name to pin.
        #[arg(value_name = "PACKAGE")]
        name: String,
    },

    /// Unpin a package to allow updates.
    Unpin {
        /// Package name to unpin.
        #[arg(value_name = "PACKAGE")]
        name: String,
    },

    /// Show gitx home directory and paths.
    Home,

    /// Open package homepage or repository in browser.
    Open {
        /// Package name.
        #[arg(value_name = "PACKAGE")]
        name: String,

        /// What to open: homepage, repo, issues, docs.
        #[arg(long, value_name = "TARGET", default_value = "homepage")]
        target: String,
    },
}

/// Installation options derived from CLI arguments and manifest.
#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub force: bool,
    pub skip_verify: bool,
    pub name_override: Option<String>,
    pub version_override: Option<String>,
    pub bin_override: Option<Vec<String>>,
    pub no_shim: bool,
    pub install_dir: Option<String>,
    pub use_system_git: bool,
    pub branch: Option<String>,
    pub tag: Option<String>,
    pub platform_override: Option<String>,
    #[allow(dead_code)]
    pub verbose: bool,
    pub quiet: bool,
    #[allow(dead_code)]
    pub no_scripts: bool,
    #[allow(dead_code)]
    pub dry_run: bool,
    #[allow(dead_code)]
    pub keep_archive: bool,
    #[allow(dead_code)]
    pub shallow: bool,
}

impl InstallOptions {
    /// Create InstallOptions from CLI arguments.
    #[allow(clippy::too_many_arguments)]
    pub fn from_cli(
        force: bool,
        skip_verify: bool,
        name: Option<String>,
        version: Option<String>,
        bin: Option<Vec<String>>,
        no_shim: bool,
        install_dir: Option<String>,
        use_system_git: bool,
        branch: Option<String>,
        tag: Option<String>,
        platform: Option<String>,
        verbose: bool,
        quiet: bool,
        no_scripts: bool,
        dry_run: bool,
        keep_archive: bool,
        shallow: bool,
    ) -> Self {
        Self {
            force,
            skip_verify,
            name_override: name,
            version_override: version,
            bin_override: bin,
            no_shim,
            install_dir,
            use_system_git,
            branch,
            tag,
            platform_override: platform,
            verbose,
            quiet,
            no_scripts,
            dry_run,
            keep_archive,
            shallow,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cli_parsing_install() {
        let cli = Cli::parse_from(["gitx", "install", "https://github.com/user/repo"]);
        match cli.command {
            Commands::Install { url, force, .. } => {
                assert_eq!(url, "https://github.com/user/repo");
                assert!(!force);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_cli_parsing_install_with_force() {
        let cli = Cli::parse_from(["gitx", "install", "--force", "https://github.com/user/repo"]);
        match cli.command {
            Commands::Install { force, .. } => {
                assert!(force);
            }
            _ => panic!("Expected Install command"),
        }
    }

    #[test]
    fn test_cli_parsing_run() {
        let cli = Cli::parse_from(["gitx", "run", "mytool", "--", "--version"]);
        match cli.command {
            Commands::Run { name, args, .. } => {
                assert_eq!(name, "mytool");
                assert_eq!(args, vec!["--version"]);
            }
            _ => panic!("Expected Run command"),
        }
    }

    #[test]
    fn test_cli_parsing_list() {
        let cli = Cli::parse_from(["gitx", "list"]);
        assert!(matches!(cli.command, Commands::List { .. }));
    }

    #[test]
    fn test_install_options_default() {
        let opts = InstallOptions::default();
        assert!(!opts.force);
        assert!(!opts.skip_verify);
        assert!(opts.name_override.is_none());
    }
}
