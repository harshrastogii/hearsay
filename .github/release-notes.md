You can now see roughly what a transcription will cost before you press Transcribe.

- **Cost before you start:** the estimate is next to the Transcribe button, for one file or a whole list. It covers all eight providers and changes with the model and settings you pick.
- **See how it's worked out:** click the price for the hourly rate, any extras and a link to the provider's current prices.
- **Also fixed:** in small windows, buttons on the Transcribe page could cover the text. A file whose length couldn't be read said "reading length…" forever.

It's an estimate, not a quote. It uses each provider's public prices from 25 December 2026, before tax. Free credit or a plan can make it less, and the provider charges your account directly.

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
