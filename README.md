<div align="center">

<h1>gitx</h1>

<a href="https://muhammad-fiaz.github.io/gitx/"><img src="https://img.shields.io/badge/docs-muhammad--fiaz.github.io-blue" alt="Documentation"></a>
<a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-Stable-orange.svg?logo=rust" alt="Rust Version"></a>
<a href="https://github.com/muhammad-fiaz/gitx"><img src="https://img.shields.io/github/stars/muhammad-fiaz/gitx" alt="GitHub stars"></a>
<a href="https://github.com/muhammad-fiaz/gitx/issues"><img src="https://img.shields.io/github/issues/muhammad-fiaz/gitx" alt="GitHub issues"></a>
<a href="https://github.com/muhammad-fiaz/gitx/pulls"><img src="https://img.shields.io/github/issues-pr/muhammad-fiaz/gitx" alt="GitHub pull requests"></a>
<a href="https://github.com/muhammad-fiaz/gitx"><img src="https://img.shields.io/github/last-commit/muhammad-fiaz/gitx" alt="GitHub last commit"></a>
<a href="https://github.com/muhammad-fiaz/gitx"><img src="https://img.shields.io/github/license/muhammad-fiaz/gitx" alt="License"></a>
<a href="https://github.com/muhammad-fiaz/gitx/actions/workflows/release.yml"><img src="https://github.com/muhammad-fiaz/gitx/actions/workflows/release.yml/badge.svg" alt="Release"></a>
<img src="https://img.shields.io/badge/platforms-linux%20%7C%20windows%20%7C%20macos-blue" alt="Supported Platforms">
<a href="https://github.com/muhammad-fiaz/gitx/releases/latest"><img src="https://img.shields.io/github/v/release/muhammad-fiaz/gitx?label=Latest%20Release&style=flat-square" alt="Latest Release"></a>
<a href="https://pay.muhammadfiaz.com"><img src="https://img.shields.io/badge/Sponsor-pay.muhammadfiaz.com-ff69b4?style=flat&logo=heart" alt="Sponsor"></a>
<a href="https://github.com/sponsors/muhammad-fiaz"><img src="https://img.shields.io/badge/Sponsor-GitHub-pink?style=social&logo=github" alt="GitHub Sponsors"></a>
<a href="https://hits.sh/muhammad-fiaz/gitx/"><img src="https://hits.sh/muhammad-fiaz/gitx.svg?label=Visitors&extraCount=0&color=green" alt="Repo Visitors"></a>

<p><em>A lightweight, cross-platform CLI application installer that works without admin permissions.</em></p>

<b><a href="https://muhammad-fiaz.github.io/gitx/">Documentation</a> |
<a href="https://muhammad-fiaz.github.io/gitx/guide/getting-started">Quick Start</a> |
<a href="https://muhammad-fiaz.github.io/gitx/guide/manifest">Manifest Reference</a> |
<a href="CONTRIBUTING.md">Contributing</a></b>

</div>

`gitx` is a native package manager designed to install applications directly from URLs (Git repositories, tarballs, zips) into your user directory. It requires **no administrator privileges**, modifies **no system files**, and works seamlessly across **Windows, macOS, and Linux**.

> [!NOTE]
> This project is still in active development.


**If you love `gitx`, make sure to give it a star!**

## Features

- **No Admin Required**: Installs everything to `~/.gitx`.
- **Manifest Driven**: Validates packages using a `gitx.toml` file at the repository root.
- **Cross-Platform**: Smartly resolving platform-specific binaries for Windows, macOS, and Linux.
- **Dependency Free**: Written in Rust, compiled to a single static binary.
- **Flexible Sources**: Install from Git URLs (GitHub, GitLab, Codeberg, etc.) or direct archives.

## Installation

### One-Line Install (Recommended)

**Linux / macOS:**
```bash
curl -fsSL https://github.com/muhammad-fiaz/gitx/raw/main/install.sh | sh
```

**Windows (PowerShell):**
```powershell
iex (irm https://github.com/muhammad-fiaz/gitx/raw/main/build.ps1)
```

### From Source

```bash
cargo install --path .
```

For more details, see the [Installation Guide](https://muhammad-fiaz.github.io/gitx/guide/installation).

## Quick Start

Install a tool from a GitHub repository:

```bash
gitx install https://github.com/username/my-tool
```

Run the installed tool:

```bash
gitx run my-tool
# or if ~/.gitx/bin is in your PATH:
my-tool --version
```

Update all packages:

```bash
gitx update --all
```

Uninstall a package:

```bash
gitx uninstall my-tool
```

## Configuration

`gitx` uses a `gitx.toml` manifest file to understand how to install a package.

Example `gitx.toml`:

```toml
[package]
name = "my-cli"
version = "1.0.0"

[install]
bin = ["my-cli"]

[platform.linux-x86_64]
url = "https://example.com/cli-linux.tar.gz"
sha256 = "..."

[platform.windows-x86_64]
url = "https://example.com/cli-windows.zip"
```

## Contributing

We welcome contributions! Please see [CONTRIBUTING.md](CONTRIBUTING.md) for details on how to get involved.

## License

This project is licensed under the [GPL-3.0 License](LICENSE).
