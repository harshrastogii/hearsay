The progress bar no longer jumps back and forth while a recording uploads.

- With Deepgram, ElevenLabs, Groq and Azure, the bar moved between "Uploading" and "Transcribing" for the whole upload. It now uploads, then transcribes, and only moves forward.
- The bar fills before the results appear.
- Hearsay builds from source on exFAT drives.

## Install

**macOS** (Homebrew)

```bash
brew install --cask harshrastogii/tap/hearsay
```

**macOS or Linux** (install script)

```bash
curl -fsSL https://raw.githubusercontent.com/harshrastogii/hearsay/main/install.sh | sh
```

**Windows** (PowerShell)

```powershell
irm https://raw.githubusercontent.com/harshrastogii/hearsay/main/install.ps1 | iex
```

Or download a file below: `.dmg` for macOS (`aarch64` = Apple Silicon, `x64` = Intel), `-setup.exe` for Windows, `.AppImage`, `.deb` or `.rpm` for Linux.

Hearsay checks for updates by itself and offers to install them.

Hearsay isn't signed by Apple or Microsoft yet. On macOS, if it says it can't check the app, open System Settings → Privacy & Security and click Open Anyway. On Windows, if SmartScreen appears, click More info → Run anyway.
