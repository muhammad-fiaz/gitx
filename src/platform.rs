//! Platform detection module.
//!
//! Detects the current operating system and architecture for selecting
//! the correct platform-specific binary from package manifests.

use std::env::consts::{ARCH, OS};

/// Platform representation (OS + architecture).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Platform {
    /// Operating system (windows, linux, darwin).
    pub os: String,
    /// Architecture (x86_64, aarch64, etc).
    pub arch: String,
}

impl Platform {
    /// Detect the current platform.
    pub fn current() -> Self {
        let os = match OS {
            "windows" => "windows",
            "linux" => "linux",
            "macos" => "darwin",
            other => other,
        };

        let arch = match ARCH {
            "x86_64" => "x86_64",
            "aarch64" => "aarch64",
            "arm" => "arm",
            "x86" => "i686",
            other => other,
        };

        Self {
            os: os.to_string(),
            arch: arch.to_string(),
        }
    }

    /// Create a platform from a string (e.g., "linux-x86_64").
    pub fn from_string(s: &str) -> Option<Self> {
        let parts: Vec<&str> = s.split('-').collect();
        if parts.len() >= 2 {
            Some(Self {
                os: parts[0].to_string(),
                arch: parts[1..].join("-"),
            })
        } else {
            None
        }
    }

    /// Get the platform string (e.g., "linux-x86_64").
    pub fn as_string(&self) -> String {
        format!("{}-{}", self.os, self.arch)
    }

    /// Check if the platform is Windows.
    pub fn is_windows(&self) -> bool {
        self.os == "windows"
    }

    /// Check if the platform is Unix-like (Linux or macOS).
    #[allow(dead_code)]
    pub fn is_unix(&self) -> bool {
        self.os == "linux" || self.os == "darwin"
    }

    /// Get common platform aliases for manifest matching.
    pub fn aliases(&self) -> Vec<String> {
        let mut aliases = vec![self.as_string()];

        match (self.os.as_str(), self.arch.as_str()) {
            ("windows", "x86_64") => {
                aliases.push("win64".to_string());
                aliases.push("windows-amd64".to_string());
                aliases.push("win-x64".to_string());
            }
            ("linux", "x86_64") => {
                aliases.push("linux-amd64".to_string());
                aliases.push("linux64".to_string());
            }
            ("darwin", "x86_64") => {
                aliases.push("macos-x86_64".to_string());
                aliases.push("mac-x64".to_string());
                aliases.push("osx-x86_64".to_string());
            }
            ("darwin", "aarch64") => {
                aliases.push("darwin-arm64".to_string());
                aliases.push("macos-arm64".to_string());
                aliases.push("mac-arm64".to_string());
            }
            _ => {}
        }

        aliases
    }
}

impl std::fmt::Display for Platform {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.as_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_platform_detection() {
        let platform = Platform::current();
        assert!(!platform.os.is_empty());
        assert!(!platform.arch.is_empty());
    }

    #[test]
    fn test_platform_string() {
        let platform = Platform {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
        };
        assert_eq!(platform.as_string(), "linux-x86_64");
    }

    #[test]
    fn test_platform_from_string() {
        let platform = Platform::from_string("linux-x86_64").unwrap();
        assert_eq!(platform.os, "linux");
        assert_eq!(platform.arch, "x86_64");
    }

    #[test]
    fn test_platform_aliases() {
        let platform = Platform {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
        };
        let aliases = platform.aliases();
        assert!(aliases.contains(&"linux-x86_64".to_string()));
        assert!(aliases.contains(&"linux-amd64".to_string()));
    }

    #[test]
    fn test_is_windows() {
        let win = Platform {
            os: "windows".to_string(),
            arch: "x86_64".to_string(),
        };
        let linux = Platform {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
        };
        assert!(win.is_windows());
        assert!(!linux.is_windows());
    }

    #[test]
    fn test_is_unix() {
        let linux = Platform {
            os: "linux".to_string(),
            arch: "x86_64".to_string(),
        };
        let darwin = Platform {
            os: "darwin".to_string(),
            arch: "x86_64".to_string(),
        };
        let win = Platform {
            os: "windows".to_string(),
            arch: "x86_64".to_string(),
        };
        assert!(linux.is_unix());
        assert!(darwin.is_unix());
        assert!(!win.is_unix());
    }
}
