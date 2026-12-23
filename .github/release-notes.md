You can now record audio in Saymoth, clean up background noise and send it straight to a transcript.

- **Record page:** pick a microphone, pause and resume, and keep recording while you use other pages. The sound is saved to your computer as you speak, so a crash loses about a second.
- **Noise reduction:** Low, Medium or High, plus an option to even out quiet and loud speakers. It runs on your computer and makes a separate copy, so you can compare it with the original as it plays.
- **Transcripts use the original by default,** because cleaning can remove parts of words. You can choose the cleaned version instead.
- Saymoth asks for your microphone the first time you record. On a Mac it may ask again after an update, because the app isn't signed by Apple yet.
- Recording has been tried on a Mac. On Windows and Linux it passes automatic tests but hasn't been tried on a real computer, so please [report any problems](https://github.com/harshrastogii/saymoth/issues).
- It records your microphone only, not the sound your computer is playing.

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
