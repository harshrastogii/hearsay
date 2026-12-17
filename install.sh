#!/bin/sh
# Installs the latest Hearsay on macOS or Linux.
#
#   curl -fsSL https://raw.githubusercontent.com/harshrastogii/hearsay/main/install.sh | sh
#
# macOS: puts Hearsay.app in /Applications (or ~/Applications).
# Linux: puts the AppImage in ~/.local/bin/hearsay and adds a menu entry.
# Hearsay keeps itself up to date after that.
set -eu

REPO="harshrastogii/hearsay"
BASE="https://github.com/$REPO/releases/latest/download"

say() { printf '\033[1m%s\033[0m\n' "$*"; }
fail() { printf '\033[31mError:\033[0m %s\n' "$*" >&2; exit 1; }

command -v curl >/dev/null 2>&1 || fail "curl is needed to download Hearsay."

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

case "$(uname -m)" in
  arm64 | aarch64) arch=aarch64 ;;
  x86_64 | amd64) arch=x64 ;;
  *) fail "Hearsay doesn't have a build for $(uname -m) yet." ;;
esac

case "$(uname -s)" in
  Darwin)
    say "Downloading Hearsay for macOS ($arch)…"
    curl -fL --progress-bar "$BASE/Hearsay_mac_$arch.dmg" -o "$tmp/Hearsay.dmg"
    mnt="$tmp/mnt"
    mkdir -p "$mnt"
    hdiutil attach -nobrowse -quiet -mountpoint "$mnt" "$tmp/Hearsay.dmg"
    dest=/Applications
    [ -w "$dest" ] || { dest="$HOME/Applications"; mkdir -p "$dest"; }
    if [ -d "$dest/Hearsay.app" ]; then
      osascript -e 'quit app "Hearsay"' >/dev/null 2>&1 || true
      rm -rf "$dest/Hearsay.app"
    fi
    cp -R "$mnt/Hearsay.app" "$dest/"
    hdiutil detach -quiet "$mnt"
    say "Hearsay is installed in $dest."
    echo "Open it from Launchpad or Spotlight, or run: open -a Hearsay"
    command -v ffmpeg >/dev/null 2>&1 || echo "Optional: 'brew install ffmpeg' lets Groq, Azure and Google take large files."
    ;;

  Linux)
    say "Downloading Hearsay for Linux ($arch)…"
    bin="$HOME/.local/bin"
    apps="$HOME/.local/share/applications"
    icons="$HOME/.local/share/icons/hicolor/128x128/apps"
    mkdir -p "$bin" "$apps" "$icons"
    curl -fL --progress-bar "$BASE/Hearsay_linux_$arch.AppImage" -o "$tmp/hearsay"
    chmod +x "$tmp/hearsay"
    mv -f "$tmp/hearsay" "$bin/hearsay"
    curl -fsSL "https://raw.githubusercontent.com/$REPO/main/src-tauri/icons/128x128.png" -o "$icons/hearsay.png" || true
    cat > "$apps/hearsay.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Hearsay
Comment=Speech-to-text with the provider you choose
Exec=$bin/hearsay %F
Icon=hearsay
Categories=AudioVideo;Audio;Utility;
Terminal=false
DESKTOP
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$apps" >/dev/null 2>&1 || true
    say "Hearsay is installed at $bin/hearsay and in your app menu."
    case ":$PATH:" in *":$bin:"*) ;; *) echo "Add $bin to your PATH to run 'hearsay' from a terminal." ;; esac
    if ! ldconfig -p 2>/dev/null | grep -q 'libfuse.so.2'; then
      echo "AppImages need FUSE 2. On Ubuntu or Debian: sudo apt install libfuse2   (Ubuntu 24.04+: libfuse2t64)"
    fi
    command -v ffmpeg >/dev/null 2>&1 || echo "Optional: install ffmpeg so Groq, Azure and Google can take large files."
    ;;

  *) fail "This script is for macOS and Linux. On Windows, see https://github.com/$REPO#install" ;;
esac
