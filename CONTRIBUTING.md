# Contributing to Saymoth

Thanks for helping. Bug reports, provider requests and pull requests are all welcome.

## Getting set up

```bash
npm install
npm run tauri dev
```

Run the checks before opening a pull request:

```bash
npx tsc --noEmit
cd src-tauri && cargo test
```

Please don't commit API keys, real recordings or transcripts. Tests use made-up provider responses and the bundled five-second clip (`src-tauri/assets/test-clip.wav`, generated with Deepgram Aura text-to-speech).

## Adding a provider

Each provider lives in one file in `src-tauri/src/providers/`. `gladia.rs` (upload, start a job, poll) and `elevenlabs.rs` (one request) are good ones to copy.

An adapter has four parts:

1. **`info()`** returns the provider's name, colour, key URL, environment variable and its list of settings. The settings panel in the app is built from this list, so a new dropdown or toggle needs no interface code.
   - Use the `common` group for `language`, `diarize` and `keyterms`, so the shared settings look the same everywhere.
   - Use `provider` for the provider's own options and `connection` for things like a region.
   - Name the model setting `model` (or add it to `model_key()` in `mod.rs`).
2. **`check_key()`** makes the cheapest authenticated request the provider offers, such as listing models or jobs.
3. **`transcribe()`** sends the audio and returns a `RawResult`. Use the shared helpers:
   - `progress_body()` streams an upload and reports its progress.
   - `Reporter::tick_while()` shows an estimated progress while you wait for the provider.
   - `audio::opus_parts()` converts and splits a file with ffmpeg when the provider has size, length or format limits.
4. **`parse()`** converts the provider's answer into words (seconds, optional confidence 0–1, speaker labels from `"1"`) and segments. If the provider only gives words, `group_words()` builds the segments.

Then register it in `providers/mod.rs` (`all()`, `check_key()`, `transcribe()` and `estimate_secs()`), add it to the browser preview in `src/lib/mock.ts`, and add a parsing test with a small sample response.

If a provider rejects some combinations of settings, add a warning in `warnings()` in `src/components/SettingsPanel.tsx` so people find out before they pay for a run.

## Design

The interface follows a few rules: real progress rather than spinners, short ease-out animations, `scale(0.97)` on press, and respect for reduced motion. Keep new screens in the same calm, light style.

## Releasing

1. Set the new version in `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml` and `package.json`, and replace what's new at the top of `.github/release-notes.md`. Its first line shows on the app's update card.
2. Commit, then tag and push: `git tag v0.3.0 && git push origin v0.3.0`.
3. The **Release** workflow builds every platform and attaches the files to a draft release. Its last job checks that `latest.json` lists all five platforms; if it fails, re-run the failed build job.
4. Check the draft and publish it. Installed copies of Saymoth see the update within a few hours, or straight away with **Check for updates**.

Updates are signed with a private key kept outside the repo (as the `TAURI_SIGNING_PRIVATE_KEY` secret); the public half is in `tauri.conf.json`. Installed apps only accept updates signed with that key, so a lost key means people have to reinstall by hand to get new versions.

To try the update card in the browser preview, add `?update=1` to the URL.
