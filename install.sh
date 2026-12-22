#!/bin/sh
# Installs the latest Saymoth on macOS or Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/harshrastogii/saymoth/main/install.sh | sh
#
# macOS: puts Saymoth.app in /Applications (or ~/Applications).
# Linux: puts the AppImage in ~/.local/bin/saymoth and adds a menu entry.
# Saymoth keeps itself up to date after that.
set -eu

REPO="harshrastogii/saymoth"
BASE="https://github.com/$REPO/releases/latest/download"

say() { printf '\033[1m%s\033[0m\n' "$*"; }
fail() { printf '\033[31mError:\033[0m %s\n' "$*" >&2; exit 1; }

command -v curl >/dev/null 2>&1 || fail "curl is needed to download Saymoth."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

case "$(uname -m)" in
  arm64 | aarch64) arch=aarch64 ;;
  x86_64 | amd64) arch=x64 ;;
  *) fail "Saymoth doesn't have a build for $(uname -m) yet." ;;
esac

case "$(uname -s)" in
  Darwin)
    say "Downloading Saymoth for macOS ($arch)…"
    curl -fL --progress-bar "$BASE/Saymoth_mac_$arch.dmg" -o "$tmp/Saymoth.dmg"
    mnt="$tmp/mnt"
    mkdir -p "$mnt"
    hdiutil attach -nobrowse -quiet -mountpoint "$mnt" "$tmp/Saymoth.dmg"
    dest=/Applications
    [ -w "$dest" ] || { dest="$HOME/Applications"; mkdir -p "$dest"; }
    if [ -d "$dest/Saymoth.app" ]; then
      osascript -e 'quit app "Saymoth"' >/dev/null 2>&1 || true
      rm -rf "$dest/Saymoth.app"
    fi
    cp -R "$mnt/Saymoth.app" "$dest/"
    hdiutil detach -quiet "$mnt"
    say "Saymoth is installed in $dest."
    echo "Open it from Launchpad or Spotlight, or run: open -a Saymoth"
    command -v ffmpeg >/dev/null 2>&1 || echo "Optional: 'brew install ffmpeg' lets Groq, Azure and Google take large files."
    ;;

  Linux)
    say "Downloading Saymoth for Linux ($arch)…"
    bin="$HOME/.local/bin"
    apps="$HOME/.local/share/applications"
    icons="$HOME/.local/share/icons/hicolor/128x128/apps"
    mkdir -p "$bin" "$apps" "$icons"
    curl -fL --progress-bar "$BASE/Saymoth_linux_$arch.AppImage" -o "$tmp/saymoth"
    chmod +x "$tmp/saymoth"
    mv -f "$tmp/saymoth" "$bin/saymoth"
    curl -fsSL "https://raw.githubusercontent.com/$REPO/main/src-tauri/icons/128x128.png" -o "$icons/saymoth.png" || true
    cat > "$apps/saymoth.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Saymoth
Comment=Speech-to-text with the provider you choose
Exec=$bin/saymoth %F
Icon=saymoth
Categories=AudioVideo;Audio;Utility;
Terminal=false
DESKTOP
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true
    say "Saymoth is installed at $bin/saymoth and in your app menu."
    case ":$PATH:" in *":$bin:"*) ;; *) echo "Add $bin to your PATH to run 'saymoth' from a terminal." ;; esac
    if ! ldconfig -p 2>/dev/null | grep -q 'libfuse.so.2'; then
      echo "AppImages need FUSE 2. On Ubuntu or Debian: sudo apt install libfuse2   (Ubuntu 24.04+: libfuse2t64)"
    fi
    command -v ffmpeg >/dev/null 2>&1 || echo "Optional: install ffmpeg so Groq, Azure and Google can take large files."
    ;;

  *) fail "This script is for macOS and Linux. On Windows, see https://github.com/$REPO#install" ;;
esac
