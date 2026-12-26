<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" alt="Saymoth icon" />
</p>

<h1 align="center">Saymoth</h1>

<p align="center">
  <b>One desktop app for every speech-to-text provider.</b><br />
  Bring your own API key, check it works in five seconds, and get the same clean transcript, charts and exports whichever service you use.
</p>

<p align="center">
  <img src="docs/screenshots/results.png" alt="Saymoth showing a transcript with speaker activity, talk time and accuracy" />
</p>

## Why Saymoth

Every transcription service has its own website, its own settings and its own output format. Comparing them, or just using the one that suits each recording, means juggling several dashboards.

Saymoth puts eight providers behind one interface. You paste a key once; the app keeps it in your system's secure key store and talks to the provider directly. There's no Saymoth server, account or subscription: you pay each provider only for what you use.

## Features

- **Eight providers:** Deepgram, Speechmatics, AssemblyAI, Gladia, ElevenLabs Scribe, Groq (Whisper large‑v3), Azure AI Speech and Google Cloud Speech‑to‑Text.
- **Settings that match each provider:** language, speaker labels and custom words work everywhere; each provider adds its own options (models, regions, speaker counts and more). The app warns you about combinations a provider won't accept.
- **Check connection:** a real five-second test with live progress: key found, server reached, key accepted, clip transcribed, words compared. Turn the test clip off for a free key-only check.
- **A readable result:** speaker activity over time, talk time per speaker, confidence, and a transcript you can search, play back word by word, and click to jump to.
- **Many files at once:** drop up to 3 recordings. They're transcribed one after another while you do something else, a file that fails doesn't stop the rest, and you can save all the transcripts into one folder.
- **Cost before you start:** see roughly what your files will cost with the provider and settings you picked, using each provider's public prices.
- **Fix it yourself:** press Edit and click any word to correct it, or click a speaker's name to change "Speaker 1" to "Priya" everywhere. Changes show up in every export, words you didn't touch keep their timing, and you can undo.
- **Built-in recorder:** record from any microphone, pause and resume, and send it straight to a transcript. It's written to disk as you speak, so a crash costs about a second. Noise reduction (Low, Medium, High) and volume evening make a separate copy you can compare with the original as it plays; the original is never changed.
- **Exports:** plain text, text with speakers, timestamped text, SRT and VTT subtitles, and JSON.
- **History and cache:** every transcript is saved locally. The same file with the same settings opens from history instead of being paid for twice.
- **Long recordings:** for providers with size or length limits, Saymoth converts and splits the audio and stitches the parts back together. Everything it needs comes with the app.

<table>
  <tr>
    <td colspan="2"><img src="docs/screenshots/record.png" alt="Record page with a finished recording, noise reduction settings and a list of recordings" /></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/providers.png" alt="Providers and keys page" /></td>
    <td><img src="docs/screenshots/history.png" alt="History page" /></td>
  </tr>
</table>

## Providers

| Provider | What you need | Speaker labels | Notes |
|---|---|---|---|
| [Deepgram](https://console.deepgram.com/) | API key | Yes | Fastest; Nova‑3 supports custom words |
| [Speechmatics](https://portal.speechmatics.com/) | API key + region (EU, US, AU) | Yes | Strong on accents |
| [AssemblyAI](https://www.assemblyai.com/dashboard) | API key (US or EU) | Yes | |
| [Gladia](https://app.gladia.io/) | API key | Yes | Handles mixed-language recordings |
| [ElevenLabs Scribe](https://elevenlabs.io/app/settings/api-keys) | API key | Yes | Can tag sounds like (laughter) |
| [Groq](https://console.groq.com/keys) | API key | No | Whisper large‑v3; files over 25 MB are made smaller first |
| [Azure AI Speech](https://portal.azure.com/) | Key + region of your Speech resource | Yes | Optional LLM-enhanced model in some regions |
| [Google Cloud STT](https://console.cloud.google.com/apis/library/speech.googleapis.com) | API key or service-account JSON | Yes | Most files are converted first |

Keys can also be read from environment variables (`DEEPGRAM_API_KEY`, `SPEECHMATICS_API_KEY`, `ASSEMBLYAI_API_KEY`, `GLADIA_API_KEY`, `ELEVENLABS_API_KEY`, `GROQ_API_KEY`, `AZURE_SPEECH_KEY`, `GOOGLE_SPEECH_API_KEY`) when you run the app from a terminal. The app offers to copy them into the key store.

## Install

Saymoth runs on macOS (Apple Silicon and Intel), Windows 10 and 11, and Linux (x64 and ARM). Once installed it checks for new versions by itself and offers to install them; updates are signed, and the app refuses one that isn't.

**macOS**

```bash
brew install --cask harshrastogii/tap/saymoth
```

**macOS or Linux**, without Homebrew

```bash
curl -fsSL https://raw.githubusercontent.com/harshrastogii/saymoth/main/install.sh | sh
```

On Linux this installs the AppImage to `~/.local/bin/saymoth` and adds Saymoth to your app menu.

**Windows** (PowerShell)

```powershell
irm https://raw.githubusercontent.com/harshrastogii/saymoth/main/install.ps1 | iex
```

Or download a file from [Releases](../../releases): `.dmg` for macOS (`aarch64` is Apple Silicon, `x64` is Intel), `-setup.exe` or `.msi` for Windows, and `.AppImage`, `.deb` or `.rpm` for Linux. All of them update themselves.

> [!NOTE]
> Saymoth isn't signed by Apple or Microsoft yet. On macOS, if it says it can't check the app the first time you open it, open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**. On Windows, if SmartScreen appears, click **More info → Run anyway**. You only need to do this once. The install commands above avoid both prompts.

## Privacy

- Your recordings stay on your computer. Audio is sent only to the provider you choose, and only when you press **Transcribe** or **Check connection**.
- Keys are stored in the system's key store (Keychain on macOS, Credential Manager on Windows, the Secret Service keyring such as GNOME Keyring or KWallet on Linux) and read only by the app's Rust backend. The interface never sees them; it shows a masked hint.
- On macOS, your Mac may ask for your login password the first time Saymoth opens your saved keys after an update. That question comes from macOS, which sees each update as a new app until Saymoth is signed by Apple. Your password goes to macOS and never to Saymoth, and Saymoth explains this before it appears.
- Transcripts are saved in the app's data folder: `~/Library/Application Support/com.saymoth.desktop/transcripts/` on macOS, `%APPDATA%\\com.saymoth.desktop\\transcripts` on Windows, `~/.local/share/com.saymoth.desktop/transcripts/` on Linux.
- Saymoth has no analytics. Its only network call of its own is the update check, which downloads a small file from this repo's GitHub releases.

## Build from source

You need [Node.js](https://nodejs.org/) 20 or newer, [Rust](https://rustup.rs/), and your system's [Tauri prerequisites](https://tauri.app/start/prerequisites/): Xcode's command-line tools on macOS (`xcode-select --install`), the WebView2 runtime and C++ build tools on Windows, and the WebKitGTK packages on Linux.

```bash
npm install
npm run tauri dev                          # run with live reload
npm run tauri build                        # build installers for this system
```

That build uses the ffmpeg installed on your computer. To put one inside the app, as the releases do:

```bash
bash scripts/build-ffmpeg.sh
npm run tauri build -- --config src-tauri/bundled.conf.json
```

`npm run dev` on its own opens a browser preview with a simulated backend and sample data, useful for working on the design. It never calls a provider. Add `?demo=results`, `?demo=providers` or `?demo=history` to the URL to open a screen with sample data, and `&locked` to see what comes before the macOS password box.

Tests:

```bash
cd src-tauri
cargo test                                         # parsing, formats, audio splitting
cargo test live_deepgram -- --ignored --nocapture  # real Deepgram call (needs DEEPGRAM_API_KEY)
```

## How it works

Saymoth is a [Tauri 2](https://tauri.app/) app: a Rust backend that talks to the providers, and a React, Tailwind and Motion interface.

Each provider is one adapter file in [`src-tauri/src/providers/`](src-tauri/src/providers/). An adapter describes its settings, sends the audio its own way, and converts the answer into one shared transcript format. Charts, playback, history, caching and exports work the same for every provider. Adding one is usually a single file; see [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

- Releases signed by Apple and Microsoft
- Winget package
- A text-to-speech mode using the same keys (ElevenLabs, Azure, Google, Deepgram and Groq all offer it)
- Side-by-side comparison of two providers on the same recording
- On-device transcription with Whisper

Ideas and pull requests are welcome.

## License

[MIT](LICENSE). Noise reduction uses RNNoise; see [third-party notices](THIRD-PARTY-NOTICES.md).
