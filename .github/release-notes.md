You can now fix words and name the speakers in a transcript, and your changes show up in every export.

- **Fix a word:** press Edit and click any word to correct it. Tab saves and moves to the next line, and Listen plays the line you're on.
- **Name the speakers:** click "Speaker 1", type a name, and it changes everywhere. If one person was split into two speakers, give both the same name to join them.
- **Undo:** take back your last changes with the Undo button, or Cmd+Z (Ctrl+Z on Windows and Linux).
- **Still in time:** words you didn't touch keep their timing, so playback and subtitles stay in step with the recording.
- **Your fixes are kept:** transcribing the same file again leaves your edited transcript in History.
- **Also fixed:** the first word of a line could show at the end of the line before it.

SRT subtitles don't show speaker names, but VTT subtitles and the text exports with speakers do. Editing has been tried on a Mac. On Windows and Linux it passes automatic tests but hasn't been tried on a real computer, so please [report any problems](https://github.com/harshrastogii/saymoth/issues).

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
