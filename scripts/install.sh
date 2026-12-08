#!/usr/bin/env bash
# video-player installer for macOS and Linux
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.sh | bash
#   curl -fsSL https://raw.githubusercontent.com/LHagfoss/video-player/main/scripts/install.sh | bash -s -- --version 0.1.0
#
# Options:
#   --version VER    Install a specific release (e.g. 0.1.0), or VIDEO_PLAYER_VERSION
#   --bin-dir DIR    CLI symlink directory (default: /usr/local/bin if writable, else ~/.local/bin)
#   --app-dir DIR    macOS .app directory (default: /Applications if writable, else ~/Applications)
#   --no-cli         Skip creating the CLI symlink on PATH (or VIDEO_PLAYER_NO_CLI=1)
#   --help           Show this help
#
# Environment:
#   VIDEO_PLAYER_INSTALL_ARTIFACTS=<dir>  Install from a local directory containing release
#                                         assets and SHA256SUMS instead of GitHub.
set -euo pipefail

REPO="LHagfoss/video-player"
BUNDLE_ID="dev.lhagfoss.videoplayer"
APP_NAME="video-player.app"
CLI_NAME="video-player"

VERSION="${VIDEO_PLAYER_VERSION:-}"
BIN_DIR=""
APP_DIR=""
INSTALL_CLI=1
[ "${VIDEO_PLAYER_NO_CLI:-0}" = "1" ] && INSTALL_CLI=0
ARTIFACTS="${VIDEO_PLAYER_INSTALL_ARTIFACTS:-}"

info()    { printf '\033[0;36m==>\033[0m %s\n' "$*"; }
success() { printf '\033[0;32m==>\033[0m %s\n' "$*"; }
warn()    { printf '\033[0;33mWarning:\033[0m %s\n' "$*" >&2; }
die()     { printf '\033[0;31mError:\033[0m %s\n' "$*" >&2; exit 1; }

usage() {
    sed -n '2,18p' "$0" | sed 's/^# \{0,1\}//'
}

while [ $# -gt 0 ]; do
    case "$1" in
        --version)
            [ $# -ge 2 ] || die "--version requires an argument"
            VERSION="$2"; shift 2 ;;
        --bin-dir)
            [ $# -ge 2 ] || die "--bin-dir requires an argument"
            BIN_DIR="$2"; shift 2 ;;
        --app-dir)
            [ $# -ge 2 ] || die "--app-dir requires an argument"
            APP_DIR="$2"; shift 2 ;;
        --no-cli)
            INSTALL_CLI=0; shift ;;
        -h|--help)
            usage; exit 0 ;;
        *)
            die "Unknown option: $1 (try --help)" ;;
    esac
done

if [ -n "$VERSION" ]; then
    VERSION="${VERSION#v}"
    if ! printf '%s' "$VERSION" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.]+)?$'; then
        die "--version must look like 0.1.0, not $VERSION"
    fi
fi

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
    Darwin) PLATFORM="macos" ;;
    Linux)  PLATFORM="linux" ;;
    *)      die "Unsupported OS: $OS. On Windows use install.ps1." ;;
esac

case "$ARCH" in
    arm64|aarch64) ARCH_NORM="aarch64" ;;
    x86_64|amd64)  ARCH_NORM="x86_64" ;;
    *)             die "Unsupported architecture: $ARCH" ;;
esac

if [ "$PLATFORM" = "macos" ] && [ "$ARCH_NORM" != "aarch64" ]; then
    die "Prebuilt macOS releases currently target Apple Silicon (arm64). Build from source on Intel Macs."
fi

if [ -z "$BIN_DIR" ]; then
    if [ -d "/usr/local/bin" ] && [ -w "/usr/local/bin" ]; then
        BIN_DIR="/usr/local/bin"
    else
        BIN_DIR="$HOME/.local/bin"
    fi
fi

if [ "$PLATFORM" = "macos" ] && [ -z "$APP_DIR" ]; then
    if [ -d "/Applications" ] && [ -w "/Applications" ]; then
        APP_DIR="/Applications"
    else
        APP_DIR="$HOME/Applications"
    fi
fi

need_cmd() {
    command -v "$1" >/dev/null 2>&1 || die "Required command not found: $1"
}

if [ -z "$ARTIFACTS" ]; then
    need_cmd curl
fi

sha256_file() {
    if command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | awk '{print $1}'
    elif command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | awk '{print $1}'
    else
        die "Neither shasum nor sha256sum is available."
    fi
}

LATEST_TAG=""
if [ -n "$ARTIFACTS" ]; then
    [ -d "$ARTIFACTS" ] || die "VIDEO_PLAYER_INSTALL_ARTIFACTS=$ARTIFACTS is not a directory"
    ARTIFACTS="$(cd "$ARTIFACTS" && pwd)"
    LATEST_TAG="(local artifacts)"
    info "Installing from local artifacts in $ARTIFACTS"
elif [ -n "$VERSION" ]; then
    LATEST_TAG="v$VERSION"
    info "Installing release $LATEST_TAG..."
else
    info "Fetching latest release from GitHub ($REPO)..."
    API_JSON="$(curl -fsSL -H 'User-Agent: video-player-installer' \
        "https://api.github.com/repos/$REPO/releases/latest" 2>/dev/null || true)"
    LATEST_TAG="$(printf '%s' "$API_JSON" | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
    if [ -z "$LATEST_TAG" ]; then
        # Fallback if GitHub API is rate-limited
        LATEST_URL="$(curl -fsSL -o /dev/null -w '%{url_effective}' "https://github.com/$REPO/releases/latest" || true)"
        LATEST_TAG="${LATEST_URL##*/}"
    fi
    if [ -z "$LATEST_TAG" ] || [ "$LATEST_TAG" = "releases" ] || [ "$LATEST_TAG" = "latest" ]; then
        die "Could not determine the latest release tag for $REPO. Pass --version <ver> or check GitHub Releases."
    fi
    info "Latest release: $LATEST_TAG"
fi

TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/video-player-install.XXXXXX")"
trap 'rm -rf "$TMP_DIR"' EXIT

fetch_asset() {
    local name="$1"
    local dest="$2"
    if [ -n "$ARTIFACTS" ]; then
        [ -f "$ARTIFACTS/$name" ] || die "$name not found in $ARTIFACTS"
        cp "$ARTIFACTS/$name" "$dest"
    else
        curl -fsSL --retry 3 \
            "https://github.com/$REPO/releases/download/$LATEST_TAG/$name" \
            -o "$dest"
    fi
}

MANIFEST="$TMP_DIR/SHA256SUMS"
info "Downloading SHA256SUMS..."
fetch_asset "SHA256SUMS" "$MANIFEST" \
    || die "Could not download SHA256SUMS for $LATEST_TAG; refusing to install an unverified download."

find_manifest_asset() {
    local pattern="$1"
    awk -v pat="$pattern" '
        NF >= 2 {
            name = $2
            sub(/^\*/, "", name)
            if (name ~ pat) { print name; exit }
        }
    ' "$MANIFEST"
}

verify_asset() {
    local name="$1"
    local path="$2"
    local expected actual
    expected="$(awk -v target="$name" '
        NF >= 2 {
            n = $2
            sub(/^\*/, "", n)
            if (n == target) { print tolower($1); exit }
        }
    ' "$MANIFEST")"
    [ -n "$expected" ] || die "$name is not listed in SHA256SUMS"
    actual="$(sha256_file "$path" | tr '[:upper:]' '[:lower:]')"
    if [ "$actual" != "$expected" ]; then
        die "Checksum mismatch for $name (expected $expected, got $actual)"
    fi
    info "Verified SHA-256 for $name"
}

install_macos() {
    need_cmd ditto
    need_cmd codesign

    local asset
    asset="$(find_manifest_asset '^video-player-.*-macos-aarch64\.app\.zip$')"
    [ -n "$asset" ] || die "Release $LATEST_TAG does not include a macOS arm64 .app.zip asset."

    local zip_path="$TMP_DIR/$asset"
    info "Downloading $asset..."
    fetch_asset "$asset" "$zip_path"
    verify_asset "$asset" "$zip_path"

    local unpack_dir="$TMP_DIR/unpack"
    mkdir -p "$unpack_dir"
    info "Extracting $asset..."
    ditto -x -k "$zip_path" "$unpack_dir"

    local staged_app="$unpack_dir/$APP_NAME"
    [ -d "$staged_app" ] || die "Expected $APP_NAME inside $asset"

    # Verify bundle identifier and code signature before touching /Applications.
    local plist_id=""
    if [ -x /usr/libexec/PlistBuddy ]; then
        plist_id="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleIdentifier' "$staged_app/Contents/Info.plist" 2>/dev/null || true)"
    fi
    if [ -n "$plist_id" ] && [ "$plist_id" != "$BUNDLE_ID" ]; then
        die "Unexpected bundle identifier '$plist_id' (expected '$BUNDLE_ID')"
    fi
    codesign --verify --deep --strict "$staged_app" \
        || die "Code signature verification failed for $staged_app"

    mkdir -p "$APP_DIR"
    APP_DIR="$(cd "$APP_DIR" && pwd)"
    local dest_app="$APP_DIR/$APP_NAME"
    if [ -d "$dest_app" ]; then
        info "Moving existing $dest_app to Trash..."
        if ! osascript -e "tell application \"Finder\" to delete POSIX file \"$dest_app\"" >/dev/null 2>&1; then
            rm -rf "$dest_app"
        fi
    fi

    mv "$staged_app" "$dest_app"
    # Clear quarantine only on the checksum- and signature-verified bundle.
    xattr -dr com.apple.quarantine "$dest_app" 2>/dev/null || true

    local lsregister="/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister"
    if [ -x "$lsregister" ]; then
        "$lsregister" -f "$dest_app" >/dev/null 2>&1 || true
    fi
    success "Installed $dest_app"

    if [ "$INSTALL_CLI" -eq 1 ]; then
        mkdir -p "$BIN_DIR"
        BIN_DIR="$(cd "$BIN_DIR" && pwd)"
        ln -sf "$dest_app/Contents/MacOS/$CLI_NAME" "$BIN_DIR/$CLI_NAME"
        success "Linked CLI: $BIN_DIR/$CLI_NAME -> $dest_app/Contents/MacOS/$CLI_NAME"
        case ":$PATH:" in
            *":$BIN_DIR:"*) ;;
            *) warn "$BIN_DIR is not on your PATH. Add: export PATH=\"$BIN_DIR:\$PATH\"" ;;
        esac
    fi
}

install_linux() {
    local asset
    asset="$(find_manifest_asset "^video-player-.*-linux-${ARCH_NORM}\\.AppImage$")"
    if [ -z "$asset" ]; then
        die "Release $LATEST_TAG does not include a prebuilt Linux ($ARCH_NORM) asset yet. Linux support lands in M4; build from source in the meantime."
    fi

    local dl_path="$TMP_DIR/$asset"
    info "Downloading $asset..."
    fetch_asset "$asset" "$dl_path"
    verify_asset "$asset" "$dl_path"

    local app_dir="${APP_DIR:-$HOME/Applications}"
    mkdir -p "$app_dir"
    app_dir="$(cd "$app_dir" && pwd)"
    local dest="$app_dir/video-player.AppImage"
    mv "$dl_path" "$dest"
    chmod +x "$dest"
    success "Installed $dest"

    if [ "$INSTALL_CLI" -eq 1 ]; then
        mkdir -p "$BIN_DIR"
        BIN_DIR="$(cd "$BIN_DIR" && pwd)"
        ln -sf "$dest" "$BIN_DIR/$CLI_NAME"
        success "Linked CLI: $BIN_DIR/$CLI_NAME -> $dest"
        case ":$PATH:" in
            *":$BIN_DIR:"*) ;;
            *) warn "$BIN_DIR is not on your PATH. Add: export PATH=\"$BIN_DIR:\$PATH\"" ;;
        esac
    fi
}

if [ "$PLATFORM" = "macos" ]; then
    install_macos
else
    install_linux
fi

success "Done! Run '$CLI_NAME doctor --json' to verify."
