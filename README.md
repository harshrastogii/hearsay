<p align="center">
  <img src="src-tauri/icons/128x128@2x.png" width="96" alt="Hearsay icon" />
</p>

<h1 align="center">Hearsay</h1>

<p align="center">
  <b>One Mac app for every speech-to-text provider.</b><br />
  Bring your own API key, check it works in five seconds, and get the same clean transcript, charts and exports whichever service you use.
</p>

<p align="center">
  <img src="docs/screenshots/results.png" alt="Hearsay showing a transcript with speaker activity, talk time and accuracy" />
</p>

## Why Hearsay

Every transcription service has its own website, its own settings and its own output format. Comparing them, or just using the one that suits each recording, means juggling several dashboards.

Hearsay puts eight providers behind one interface. You paste a key once; the app keeps it in your Mac's Keychain and talks to the provider directly. There's no Hearsay server, account or subscription: you pay each provider only for what you use.

## Features

- **Eight providers:** Deepgram, Speechmatics, AssemblyAI, Gladia, ElevenLabs Scribe, Groq (Whisper large‑v3), Azure AI Speech and Google Cloud Speech‑to‑Text.
- **Settings that match each provider:** language, speaker labels and custom words work everywhere; each provider adds its own options (models, regions, speaker counts and more). The app warns you about combinations a provider won't accept.
- **Check connection:** a real five-second test with live progress: key found, server reached, key accepted, clip transcribed, words compared. Turn the test clip off for a free key-only check.
- **A readable result:** speaker activity over time, talk time per speaker, confidence, and a transcript you can search, play back word by word, and click to jump to.
- **Exports:** plain text, text with speakers, timestamped text, SRT and VTT subtitles, and JSON.
- **History and cache:** every transcript is saved locally. The same file with the same settings opens from history instead of being paid for twice.
- **Long recordings:** for providers with size or length limits, Hearsay converts and splits the audio with ffmpeg and stitches the parts back together.

<table>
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
| [Groq](https://console.groq.com/keys) | API key | No | Whisper large‑v3; files over 25 MB need ffmpeg |
| [Azure AI Speech](https://portal.azure.com/) | Key + region of your Speech resource | Yes | Optional LLM-enhanced model in some regions |
| [Google Cloud STT](https://console.cloud.google.com/apis/library/speech.googleapis.com) | API key or service-account JSON | Yes | Needs ffmpeg for most files |

Keys can also be read from environment variables (`DEEPGRAM_API_KEY`, `SPEECHMATICS_API_KEY`, `ASSEMBLYAI_API_KEY`, `GLADIA_API_KEY`, `ELEVENLABS_API_KEY`, `GROQ_API_KEY`, `AZURE_SPEECH_KEY`, `GOOGLE_SPEECH_API_KEY`) when you run the app from a terminal. The app offers to copy them into the Keychain.

## Install

Download the latest `.dmg` from [Releases](../../releases), open it and drag Hearsay to Applications.

> [!NOTE]
> Hearsay isn't notarised by Apple yet, so the first time you open it macOS will say it can't check the app. Open **System Settings → Privacy & Security**, scroll down and click **Open Anyway**. You only need to do this once.

For Groq, Azure and Google with large files, install ffmpeg:

```bash
brew install ffmpeg
```

## Privacy

- Your recordings stay on your Mac. Audio is sent only to the provider you choose, and only when you press **Transcribe** or **Check connection**.
- Keys are stored in the macOS Keychain and read only by the app's Rust backend. The interface never sees them; it shows a masked hint.
- Transcripts are saved in `~/Library/Application Support/com.hearsay.desktop/transcripts/`.
- Hearsay has no analytics and makes no network calls of its own.

## Build from source

You need macOS, [Node.js](https://nodejs.org/) 20 or newer, [Rust](https://rustup.rs/), and Xcode's command-line tools (`xcode-select --install`).

```bash
npm install
npm run tauri dev                          # run with live reload
npm run tauri build -- --bundles app,dmg   # build Hearsay.app and a .dmg
```

`npm run dev` on its own opens a browser preview with a simulated backend and sample data, useful for working on the design. It never calls a provider. Add `?demo=results`, `?demo=providers` or `?demo=history` to the URL to open a screen with sample data.

Tests:

```bash
cd src-tauri
cargo test                                         # parsing, formats, audio splitting
cargo test live_deepgram -- --ignored --nocapture  # real Deepgram call (needs DEEPGRAM_API_KEY)
```

## How it works

Hearsay is a [Tauri 2](https://tauri.app/) app: a Rust backend that talks to the providers, and a React, Tailwind and Motion interface.

Each provider is one adapter file in [`src-tauri/src/providers/`](src-tauri/src/providers/). An adapter describes its settings, sends the audio its own way, and converts the answer into one shared transcript format. Charts, playback, history, caching and exports work the same for every provider. Adding one is usually a single file; see [CONTRIBUTING.md](CONTRIBUTING.md).

## Roadmap

- Signed and notarised releases
- A text-to-speech mode using the same keys (ElevenLabs, Azure, Google, Deepgram and Groq all offer it)
- Side-by-side comparison of two providers on the same recording
- On-device transcription with Whisper

Ideas and pull requests are welcome.

## License

[MIT](LICENSE)
