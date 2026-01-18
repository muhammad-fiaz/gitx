#!/bin/sh
set -e

# Check for Cargo
if ! command -v cargo >/dev/null 2>&1; then
    echo "Error: Cargo not found. Please install Rust from https://rustup.rs/"
    exit 1
fi

echo "Building gitx (release)..."
cargo build --release

# Define paths
INSTALL_BASE="$HOME/.gitx"
INSTALL_BIN="$INSTALL_BASE/bin"

mkdir -p "$INSTALL_BIN"

# Copy binary
echo "Installing to $INSTALL_BIN..."
cp target/release/gitx "$INSTALL_BIN/gitx"
chmod +x "$INSTALL_BIN/gitx"

# Add to PATH
case ":$PATH:" in
    *":$INSTALL_BIN:"*) 
        echo "Already in PATH."
        ;;
    *)
        echo "Adding to PATH..."
        SHELL_RC=""
        case "$SHELL" in
            */zsh) SHELL_RC="$HOME/.zshrc" ;;
            */bash) 
                if [ -f "$HOME/.bash_profile" ]; then
                    SHELL_RC="$HOME/.bash_profile"
                else
                    SHELL_RC="$HOME/.bashrc"
                fi
                ;;
            */fish) SHELL_RC="$HOME/.config/fish/config.fish" ;;
            *) SHELL_RC="$HOME/.profile" ;;
        esac

        if [ -n "$SHELL_RC" ]; then
            if [[ "$SHELL" == *"fish"* ]]; then
                 echo "set -U fish_user_paths $INSTALL_BIN \$fish_user_paths" >> "$SHELL_RC"
            else
                 echo "" >> "$SHELL_RC"
                 echo "# gitx" >> "$SHELL_RC"
                 echo "export PATH=\"\$PATH:$INSTALL_BIN\"" >> "$SHELL_RC"
            fi
            echo "Added $INSTALL_BIN to $SHELL_RC"
            echo "Please run: source $SHELL_RC (or restart your terminal)"
        else
            echo "Could not detect shell configuration file."
            echo "Please manually add '$INSTALL_BIN' to your PATH."
        fi
        ;;
esac

echo "gitx installed successfully!"
