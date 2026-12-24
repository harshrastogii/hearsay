You can now transcribe up to 3 files at once, and large files work without installing anything extra.

- **Several files at once:** drop up to 3 recordings, or choose them together. They're transcribed one after another while you use other pages. If one fails, the rest carry on.
- **Save all:** put all the finished transcripts into one folder, in the format you choose.
- **Nothing else to install:** Groq, Azure and Google need large files made smaller first. The tool for that, FFmpeg, now comes with Saymoth.
- **Fewer password questions on a Mac:** macOS can ask for your login password before Saymoth opens your saved API keys. Saymoth now explains this first, and doesn't open your keys until they're needed. You should see the question about once per update. This first time, it may appear once for each service you use. Saymoth never sees your password.
- **Also fixed:** on a Mac, removing a saved key could fail after an update.

This version has been tried on a Mac. On Windows and Linux it passes automatic tests but hasn't been tried on a real computer, so please [report any problems](https://github.com/harshrastogii/saymoth/issues).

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

Saymoth includes an unmodified, audio-only build of [FFmpeg](https://ffmpeg.org) (LGPL 2.1 or later). Its source code is attached below.
