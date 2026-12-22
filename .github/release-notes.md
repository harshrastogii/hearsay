Hearsay is now called Saymoth, with a new icon.

- Several other apps already use the name Hearsay, so this one has a name and logo of its own.
- Your API keys, transcripts, presets and settings move across the first time you open it. macOS may ask you to allow access to each saved key.
- If you update from inside Hearsay on a Mac, the app itself changes but its file in Applications keeps the old name. You can rename it to Saymoth in Finder.
- On Windows, Saymoth installs next to Hearsay. Open Saymoth once, then uninstall Hearsay.

## Install

**macOS** (Homebrew)

```bash
brew install --cask harshrastogii/tap/saymoth
```

**macOS or Linux** (install script)

```bash
curl -fsSL https://raw.githubusercontent.com/harshrastogii/saymoth/main/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://raw.githubusercontent.com/harshrastogii/saymoth/main/install.ps1 | iex
```

Or download a file below: `.dmg` for macOS (`aarch64` = Apple Silicon, `x64` = Intel), `-setup.exe` for Windows, `.AppImage`, `.deb` or `.rpm` for Linux.

Saymoth checks for updates by itself and offers to install them.

Saymoth isn't signed by Apple or Microsoft yet. On macOS, if it says it can't check the app, open System Settings → Privacy & Security and click Open Anyway. On Windows, if SmartScreen appears, click More info → Run anyway.
