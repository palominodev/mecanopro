#!/usr/bin/env bash
# Install or uninstall MecanoPro from this source checkout.
set -euo pipefail

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BIN_DIR="${CARGO_HOME:-$HOME/.cargo}/bin"
BIN_PATH="$BIN_DIR/mecanopro"
RUSTUP_CMD="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"

if [ "$(uname -s)" = "Darwin" ]; then
    DATA_DIR="$HOME/Library/Application Support/mecanopro"
else
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/mecanopro"
fi

usage() {
    cat <<EOF
Usage: ./install.sh [OPTIONS]

Install or uninstall MecanoPro (the binary goes to $BIN_DIR).
With no action flag, shows a menu when run in a terminal; otherwise installs.

Options:
  --install     Install MecanoPro (reinstall/update if already installed)
  --uninstall   Uninstall MecanoPro (saved progress is kept by default)
  --purge       With --uninstall: also delete saved progress without asking
  -y, --yes     Answer yes to confirmations (reinstall; keeps progress)
  -h, --help    Show this help and exit
EOF
}

ACTION=""
PURGE=0
YES=0
for arg in "$@"; do
    case "$arg" in
        --install | --uninstall)
            if [ -n "$ACTION" ] && [ "$ACTION" != "${arg#--}" ]; then
                echo "Choose only one of --install or --uninstall" >&2
                usage >&2
                exit 2
            fi
            ACTION="${arg#--}"
            ;;
        --purge) PURGE=1 ;;
        -y | --yes) YES=1 ;;
        -h | --help)
            usage
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            usage >&2
            exit 2
            ;;
    esac
done

if [ "$PURGE" -eq 1 ] && [ "$ACTION" != "uninstall" ]; then
    echo "--purge only works with --uninstall" >&2
    usage >&2
    exit 2
fi

INTERACTIVE=0
if [ -t 0 ]; then
    INTERACTIVE=1
fi

# ask "question" -> 0 for yes, 1 for no (default No). Only call when interactive.
ask() {
    local answer=""
    printf '%s [y/N] ' "$1"
    read -r answer </dev/tty || answer=""
    case "$answer" in
        y | Y | yes | YES | Yes) return 0 ;;
        *) return 1 ;;
    esac
}

print_rustup_help() {
    echo "Error: cargo was not found. MecanoPro needs Rust (1.85 or newer)." >&2
    echo "Install Rust with rustup:" >&2
    echo "  $RUSTUP_CMD" >&2
    echo "Then open a new terminal (or run: . \"\$HOME/.cargo/env\") and run ./install.sh again." >&2
}

installed_version() {
    local line list
    list="$(cargo install --list)" || return 1
    while IFS= read -r line; do
        if [[ "$line" =~ ^mecanopro\ v([^ :]+)[\ :] ]]; then
            echo "${BASH_REMATCH[1]}"
            return 0
        fi
    done <<<"$list"
    return 0
}

source_version() {
    local line
    while IFS= read -r line; do
        if [[ "$line" =~ ^version\ *=\ *\"([^\"]+)\" ]]; then
            echo "${BASH_REMATCH[1]}"
            return 0
        fi
    done <"$REPO_DIR/Cargo.toml"
    echo "unknown"
}

do_install() {
    if ! command -v cargo >/dev/null 2>&1; then
        print_rustup_help
        if [ "$INTERACTIVE" -eq 1 ] && ask "Run the rustup installer now?"; then
            bash -c "$RUSTUP_CMD"
            export PATH="$BIN_DIR:$PATH"
        fi
        if ! command -v cargo >/dev/null 2>&1; then
            exit 1
        fi
    fi

    local installed src
    installed="$(installed_version)"
    src="$(source_version)"
    local force=()
    if [ -n "$installed" ]; then
        echo "MecanoPro v$installed is already installed (source version: v$src)."
        if [ "$YES" -eq 1 ]; then
            echo "Reinstalling..."
        elif [ "$INTERACTIVE" -eq 1 ]; then
            if ! ask "Update/reinstall from source?"; then
                echo "Cancelled. Nothing changed."
                exit 0
            fi
        else
            echo "Nothing changed. Run ./install.sh --install --yes to reinstall."
            exit 0
        fi
        force=(--force)
    else
        echo "Installing MecanoPro v$src..."
    fi

    cargo install --path "$REPO_DIR" --locked ${force[@]+"${force[@]}"}

    if [ ! -x "$BIN_PATH" ]; then
        echo "Error: install finished but $BIN_PATH is missing or not executable." >&2
        exit 1
    fi
    echo "Installed: $BIN_PATH"

    case ":$PATH:" in
        *":$BIN_DIR:"*)
            echo "Run it with: mecanopro"
            ;;
        *)
            echo "Warning: $BIN_DIR is not in your PATH. Add this line to ~/.bashrc or ~/.zshrc:"
            echo "  export PATH=\"$BIN_DIR:\$PATH\""
            ;;
    esac
}

do_uninstall() {
    if ! command -v cargo >/dev/null 2>&1; then
        print_rustup_help
        exit 1
    fi

    local installed
    installed="$(installed_version)"
    if [ -z "$installed" ]; then
        echo "MecanoPro is not installed. Nothing to uninstall."
        exit 0
    fi

    cargo uninstall mecanopro
    echo "Uninstalled MecanoPro v$installed."

    if [ ! -d "$DATA_DIR" ]; then
        return 0
    fi
    if [ "$PURGE" -eq 1 ]; then
        rm -rf -- "$DATA_DIR"
        echo "Deleted saved progress: $DATA_DIR"
    elif [ "$INTERACTIVE" -eq 1 ] && [ "$YES" -eq 0 ] && ask "Delete saved progress in $DATA_DIR?"; then
        rm -rf -- "$DATA_DIR"
        echo "Deleted saved progress: $DATA_DIR"
    else
        echo "Saved progress kept in $DATA_DIR"
    fi
}

if [ -z "$ACTION" ]; then
    if [ "$INTERACTIVE" -eq 1 ]; then
        echo "MecanoPro installer"
        echo "  1) Install"
        echo "  2) Uninstall"
        echo "  3) Exit"
        printf 'Choose [1-3]: '
        choice=""
        read -r choice </dev/tty || choice=""
        case "$choice" in
            1) ACTION="install" ;;
            2) ACTION="uninstall" ;;
            *)
                echo "Bye."
                exit 0
                ;;
        esac
    else
        ACTION="install"
    fi
fi

case "$ACTION" in
    install) do_install ;;
    uninstall) do_uninstall ;;
esac
