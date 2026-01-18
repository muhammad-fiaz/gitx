//! Git operations module.
//!
//! Provides Git repository cloning using the native git2 library.
//! Falls back to system git if requested or if git2 fails.

use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result};
use git2::{FetchOptions, RemoteCallbacks, Repository};

use crate::error::GitxError;

/// Git operation handler.
///
/// Uses the native git2 library by default, eliminating the need for
/// system git installation. Can fall back to system git if requested.
pub struct GitHandler {
    use_system_git: bool,
}

impl GitHandler {
    /// Create a new GitHandler.
    pub fn new(use_system_git: bool) -> Self {
        Self { use_system_git }
    }

    /// Clone a repository to a target directory.
    pub fn clone(
        &self,
        url: &str,
        target_dir: &Path,
        branch: Option<&str>,
        tag: Option<&str>,
    ) -> Result<()> {
        if self.use_system_git {
            self.clone_with_system_git(url, target_dir, branch, tag)
        } else {
            self.clone_with_git2(url, target_dir, branch, tag)
                .or_else(|e| {
                    eprintln!("Native git clone failed: {}", e);
                    eprintln!("Falling back to system git...");
                    self.clone_with_system_git(url, target_dir, branch, tag)
                })
        }
    }

    /// Clone using the native git2 library.
    fn clone_with_git2(
        &self,
        url: &str,
        target_dir: &Path,
        branch: Option<&str>,
        tag: Option<&str>,
    ) -> Result<()> {
        println!("Cloning repository: {}", url);

        let mut callbacks = RemoteCallbacks::new();
        callbacks.transfer_progress(|stats| {
            if stats.received_objects() == stats.total_objects() {
                print!(
                    "\rResolving deltas {}/{}",
                    stats.indexed_deltas(),
                    stats.total_deltas()
                );
            } else {
                print!(
                    "\rReceived {}/{} objects ({}) in {} bytes",
                    stats.received_objects(),
                    stats.total_objects(),
                    stats.indexed_objects(),
                    stats.received_bytes()
                );
            }
            std::io::Write::flush(&mut std::io::stdout()).ok();
            true
        });

        let mut fetch_options = FetchOptions::new();
        fetch_options.remote_callbacks(callbacks);
        fetch_options.depth(1);

        let mut builder = git2::build::RepoBuilder::new();
        builder.fetch_options(fetch_options);

        if let Some(b) = branch {
            builder.branch(b);
        }

        let repo = builder
            .clone(url, target_dir)
            .map_err(|e| GitxError::GitCloneFailed(e.to_string()))?;

        println!("\nRepository cloned successfully.");

        if let Some(t) = tag {
            self.checkout_tag(&repo, t)?;
        }

        Ok(())
    }

    /// Checkout a specific tag.
    fn checkout_tag(&self, repo: &Repository, tag: &str) -> Result<()> {
        let tag_ref = format!("refs/tags/{}", tag);
        let reference = repo
            .find_reference(&tag_ref)
            .or_else(|_| repo.find_reference(&format!("refs/remotes/origin/{}", tag)))
            .map_err(|_| GitxError::GitRefNotFound(tag.to_string()))?;

        let commit = reference
            .peel_to_commit()
            .map_err(|e| GitxError::GitRefNotFound(format!("{}: {}", tag, e)))?;

        repo.checkout_tree(commit.as_object(), None)
            .map_err(|e| GitxError::GitCloneFailed(format!("Failed to checkout tag: {}", e)))?;

        repo.set_head_detached(commit.id())
            .map_err(|e| GitxError::GitCloneFailed(format!("Failed to set HEAD: {}", e)))?;

        println!("Checked out tag: {}", tag);
        Ok(())
    }

    /// Clone using system git command.
    fn clone_with_system_git(
        &self,
        url: &str,
        target_dir: &Path,
        branch: Option<&str>,
        tag: Option<&str>,
    ) -> Result<()> {
        println!("Cloning repository with system git: {}", url);

        let git_check = Command::new("git").arg("--version").output();
        if git_check.is_err() {
            return Err(GitxError::GitCloneFailed(
                "Git is not installed or not in PATH. Please install Git first.".to_string(),
            )
            .into());
        }

        let mut args = vec![
            "clone".to_string(),
            "--depth".to_string(),
            "1".to_string(),
            "--single-branch".to_string(),
            "-c".to_string(),
            "core.hooksPath=/dev/null".to_string(),
        ];

        if let Some(b) = branch {
            args.push("--branch".to_string());
            args.push(b.to_string());
        } else if let Some(t) = tag {
            args.push("--branch".to_string());
            args.push(t.to_string());
        }

        args.push(url.to_string());
        args.push(target_dir.to_string_lossy().to_string());

        let output = Command::new("git")
            .args(&args)
            .output()
            .with_context(|| format!("Failed to execute git clone for: {}", url))?;

        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(
                GitxError::GitCloneFailed(format!("Git clone failed:\n{}", stderr.trim())).into(),
            );
        }

        println!("Repository cloned successfully.");
        Ok(())
    }

    /// Clone a repository to a temporary directory.
    pub fn clone_to_temp(
        &self,
        url: &str,
        branch: Option<&str>,
        tag: Option<&str>,
    ) -> Result<tempfile::TempDir> {
        let temp_dir = tempfile::TempDir::new()
            .with_context(|| "Failed to create temporary directory for clone")?;
        self.clone(url, temp_dir.path(), branch, tag)?;
        Ok(temp_dir)
    }
}

impl Default for GitHandler {
    fn default() -> Self {
        Self::new(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_git_handler_creation() {
        let handler = GitHandler::new(false);
        assert!(!handler.use_system_git);
    }

    #[test]
    fn test_git_handler_default() {
        let handler = GitHandler::default();
        assert!(!handler.use_system_git);
    }

    #[test]
    fn test_git_handler_system_git() {
        let handler = GitHandler::new(true);
        assert!(handler.use_system_git);
    }
}
