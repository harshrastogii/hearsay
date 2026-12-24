mod edit;
mod formats;
mod keys;
mod migrate;
mod model;
mod providers;
mod record;

use bytes::Bytes;
use model::*;
use providers::Reporter;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tokio_util::sync::CancellationToken;

/// The bundled 5-second clip used by "Check connection".
const TEST_CLIP: &[u8] = include_bytes!("../assets/test-clip.wav");
const TEST_PHRASE: &str = "Testing one, two, three. The quick brown fox jumps over the lazy dog.";

#[derive(Default)]
struct AppState {
    /// Transcriptions under way, by the name the interface gave each one.
    cancel: Mutex<HashMap<String, CancellationToken>>,
    recording: Mutex<Option<record::Session>>,
    /// Held while a transcript is being changed, so fast clicks can't overwrite
    /// each other. Keeps what to go back to, oldest first.
    editing: Mutex<Vec<edit::Before>>,
    /// Goes up to call off a noise reduction that's still running.
    cleaning: Arc<AtomicU64>,
}

fn store_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let dir = base.join("transcripts");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn safe_id(id: &str) -> Result<&str, String> {
    if !id.is_empty() && id.chars().all(|c| c.is_ascii_hexdigit()) { Ok(id) } else { Err("Bad transcript id".into()) }
}

fn cache_key(audio: &[u8], provider: &str, s: &Settings) -> String {
    let canonical: BTreeMap<_, _> = s.iter().collect();
    let mut h = Sha256::new();
    h.update(audio);
    h.update(provider.as_bytes());
    h.update(serde_json::to_vec(&canonical).unwrap_or_default());
    hex::encode(h.finalize())[..32].to_string()
}

// ------------------------------------------------------------------ commands

#[tauri::command]
fn providers() -> Vec<ProviderInfo> {
    providers::all()
}

// Keys are read away from the main thread: macOS may stop to ask the person
// something, and the window has to keep working meanwhile.

#[tauri::command]
async fn key_status() -> Result<HashMap<String, keys::KeyStatus>, String> {
    off_main(|| {
        let all: Vec<_> = providers::all().into_iter().filter(|p| p.available).collect();
        let found = keys::statuses(all.iter().map(|p| (p.id.as_str(), p.env_var.as_str())));
        Ok(all.iter().map(|p| p.id.clone()).zip(found).collect())
    })
    .await
}

/// Change a saved key, then say how it stands.
async fn change_key(provider: String, change: impl FnOnce(&ProviderInfo) -> Result<(), String> + Send + 'static) -> Result<keys::KeyStatus, String> {
    let info = providers::find(&provider)?;
    off_main(move || {
        change(&info)?;
        Ok(keys::status(&info.id, &info.env_var))
    })
    .await
}

#[tauri::command]
async fn save_key(provider: String, key: String) -> Result<keys::KeyStatus, String> {
    change_key(provider, move |p| keys::save(&p.id, &key)).await
}

#[tauri::command]
async fn save_key_file(provider: String, path: String) -> Result<keys::KeyStatus, String> {
    change_key(provider, move |p| keys::save_file(&p.id, &path)).await
}

#[tauri::command]
async fn import_env_key(provider: String) -> Result<keys::KeyStatus, String> {
    change_key(provider, |p| keys::import_env(&p.id, &p.env_var)).await
}

#[tauri::command]
async fn delete_key(provider: String) -> Result<keys::KeyStatus, String> {
    change_key(provider, |p| keys::delete(&p.id)).await
}

/// Called once the interface has explained the macOS password box.
#[tauri::command]
async fn unlock_keys(provider: String) -> Result<keys::KeyStatus, String> {
    change_key(provider, |p| keys::unlock(&p.id)).await
}

/// The key for a service, or `missing` if there's none.
async fn key_for(info: &ProviderInfo, missing: String) -> Result<String, String> {
    let (id, env) = (info.id.clone(), info.env_var.clone());
    off_main(move || keys::get(&id, &env)).await?.ok_or(missing)
}

fn normalise(text: &str) -> Vec<String> {
    text.to_lowercase()
        .replace(['.', ',', '!', '?', '-'], " ")
        .split_whitespace()
        .map(|w| match w {
            "1" => "one".into(),
            "2" => "two".into(),
            "3" => "three".into(),
            w => w.to_string(),
        })
        .collect()
}

/// Real, step-by-step connection check:
/// key found → provider reached → key accepted → (test clip sent → transcribed → words compared).
#[tauri::command]
async fn check_provider(provider: String, settings: Settings, full: bool, on_progress: Channel<Progress>) -> Result<CheckResult, String> {
    let info = providers::find(&provider)?;
    let s = providers::with_defaults(&info, &settings);
    let mut rep = Reporter::new(Some(on_progress));
    let started = Instant::now();

    rep.emit("key", "Looking for your API key", 4.0, None);
    let key = key_for(&info, "No API key saved for this provider yet.".into()).await?;
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    rep.emit("key", "API key found", 12.0, Some("Stored in your Keychain".into()));

    rep.emit("reach", &format!("Reaching {}", info.name), 18.0, None);
    rep.process_range = (18.0, 38.0);
    rep.est_secs = 1.5;
    providers::check_key(&provider, &key, &s).await?;
    rep.emit("auth", "Key accepted", 40.0, None);

    if !full {
        rep.emit("done", "Connected", 100.0, None);
        return Ok(CheckResult {
            ok: true,
            full: false,
            heard: None,
            expected: TEST_PHRASE.into(),
            match_pct: None,
            latency_ms: started.elapsed().as_millis() as u64,
            model: None,
            message: format!("{} accepted your key.", info.name),
        });
    }

    rep.upload_range = (42.0, 60.0);
    rep.process_range = (60.0, 92.0);
    rep.est_secs = providers::estimate_secs(&provider, 5.0);
    rep.emit("upload", "Sending a 5-second test clip", 42.0, None);
    let raw = providers::transcribe(&provider, &key, Bytes::from_static(TEST_CLIP), "test-clip.wav", &s, &rep).await?;

    rep.emit("verify", "Checking what it heard", 96.0, None);
    let heard = raw.plain.clone().unwrap_or_else(|| providers::plain_from_segments(&raw.segments));
    let expected = normalise(TEST_PHRASE);
    let got = normalise(&heard);
    let hits = expected.iter().filter(|w| got.contains(w)).count();
    let pct = hits as f64 / expected.len() as f64 * 100.0;
    let ok = pct >= 60.0;
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    rep.emit("done", if ok { "Model is working" } else { "Heard something unexpected" }, 100.0, None);

    Ok(CheckResult {
        ok,
        full: true,
        heard: Some(heard.trim().to_string()),
        expected: TEST_PHRASE.into(),
        match_pct: Some(pct.round()),
        latency_ms: started.elapsed().as_millis() as u64,
        model: Some(providers::model_label(&info, &s, providers::model_key(&provider))),
        message: if ok {
            format!("{} transcribed the test clip correctly.", info.name)
        } else {
            "The key works, but the test clip came back different from expected. Check the language setting.".into()
        },
    })
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct FileInfo {
    name: String,
    path: String,
    size: u64,
    ext: String,
}

const AUDIO: [&str; 14] = ["m4a", "mp3", "wav", "flac", "ogg", "oga", "opus", "webm", "mp4", "aac", "mov", "wma", "aiff", "aif"];

#[derive(Default, serde::Serialize)]
struct Found {
    files: Vec<FileInfo>,
    /// Names of files that aren't audio or video, or can't be read.
    skipped: Vec<String>,
}

/// The recordings among these files and folders. Folders are looked into, but
/// not the folders inside them.
fn find_audio(paths: &[String]) -> Found {
    let mut found = Found::default();
    let named = |p: &Path| p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    for path in paths.iter().map(PathBuf::from) {
        let inside = path.is_dir();
        let files = if inside { std::fs::read_dir(&path).map(|d| d.flatten().map(|e| e.path()).collect()).unwrap_or_default() } else { vec![path] };
        for p in files {
            let (name, ext) = (named(&p), p.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default());
            match std::fs::metadata(&p) {
                // Hidden files include the "._" ones macOS leaves on other drives.
                Ok(m) if m.is_file() && AUDIO.contains(&ext.as_str()) && !name.starts_with('.') => {
                    found.files.push(FileInfo { name, path: p.to_string_lossy().to_string(), size: m.len(), ext });
                }
                _ if !inside => found.skipped.push(name),
                _ => {}
            }
        }
    }
    found
}

#[tauri::command]
async fn audio_files(app: AppHandle, paths: Vec<String>) -> Result<Found, String> {
    let found = off_main(move || Ok(find_audio(&paths))).await?;
    for f in &found.files {
        // Let the player read just these files (nothing else on disk is exposed).
        let _ = app.asset_protocol_scope().allow_file(&f.path);
    }
    Ok(found)
}

/// Keeps a Mac from going to sleep in the middle of a transcription. The screen
/// can still turn off. Ends by itself if the app does.
struct Awake(Option<std::process::Child>);

impl Awake {
    fn new() -> Self {
        let mac = cfg!(target_os = "macos");
        Self(mac.then(|| std::process::Command::new("/usr/bin/caffeinate").args(["-i", "-w", &std::process::id().to_string()]).spawn().ok()).flatten())
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        if let Some(c) = &mut self.0 {
            let _ = c.kill();
            let _ = c.wait();
        }
    }
}

#[tauri::command]
async fn transcribe(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
    provider: String,
    settings: Settings,
    use_cache: bool,
    duration_hint: Option<f64>,
    job: String,
    on_progress: Channel<Progress>,
) -> Result<Transcript, String> {
    let info = providers::find(&provider)?;
    let s = providers::with_defaults(&info, &settings);
    let mut rep = Reporter::new(Some(on_progress));
    rep.est_secs = providers::estimate_secs(&provider, duration_hint.unwrap_or(60.0));

    // Ready before the file is read, so Cancel works from the first moment.
    let token = CancellationToken::new();
    state.cancel.lock().unwrap().insert(job.clone(), token.clone());

    rep.emit("read", "Reading file", 1.0, None);
    let audio = tokio::fs::read(&path).await.map_err(|e| format!("Can't read the file: {e}"))?;
    if audio.is_empty() {
        return Err("The file is empty.".into());
    }
    let id = cache_key(&audio, &provider, &s);
    let dir = store_dir(&app)?;
    let file = dir.join(format!("{id}.json"));
    if use_cache && file.exists() {
        if let Ok(txt) = std::fs::read_to_string(&file) {
            if let Ok(mut t) = serde_json::from_str::<Transcript>(&txt) {
                t.cached = true;
                rep.emit("done", "Loaded from history — no credit used", 100.0, None);
                return Ok(t);
            }
        }
    }
    let key = key_for(&info, format!("Add your {} API key in Providers first.", info.name)).await?;
    rep.emit("read", "Starting upload", 4.0, None);

    let _awake = Awake::new();
    let file_name = Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let size = audio.len() as u64;
    let started = Instant::now();
    let work = providers::transcribe(&provider, &key, Bytes::from(audio), &file_name, &s, &rep);
    let raw = tokio::select! {
        biased;
        _ = token.cancelled() => Err("Cancelled.".into()),
        r = work => r,
    };
    state.cancel.lock().unwrap().remove(&job);
    let raw = raw?;

    rep.emit("save", "Saving to history", 97.0, None);
    let mut speakers: Vec<String> = raw.segments.iter().filter_map(|s| s.speaker.clone()).collect();
    speakers.sort_by_key(|s| s.parse::<u32>().unwrap_or(u32::MAX));
    speakers.dedup();
    let plain = raw.plain.clone().unwrap_or_else(|| providers::plain_from_segments(&raw.segments));
    let mut label = providers::model_label(&info, &s, providers::model_key(&provider));
    if label.is_empty() {
        label = raw.model.clone();
    }
    let t = Transcript {
        id: id.clone(),
        provider: provider.clone(),
        provider_name: info.name.clone(),
        model: label,
        file_name,
        file_path: path.clone(),
        file_size: size,
        created_at: chrono::Local::now().to_rfc3339(),
        duration: raw.duration,
        language: raw.language,
        confidence: raw.confidence,
        speakers,
        segments: raw.segments,
        words: raw.words,
        plain,
        elapsed: (started.elapsed().as_secs_f64() * 10.0).round() / 10.0,
        cached: false,
        settings: s,
        names: Default::default(),
        edited: false,
    };
    {
        let mut undo = state.editing.lock().unwrap();
        undo.retain(|b| b.id != id);
        keep_edited(&dir, &id)?;
        write_whole(&file, &t)?;
    }
    rep.emit("done", "Done", 100.0, None);
    Ok(t)
}

#[tauri::command]
fn cancel(state: State<'_, AppState>, job: String) {
    if let Some(t) = state.cancel.lock().unwrap().remove(&job) {
        t.cancel();
    }
}

#[tauri::command]
fn history(app: AppHandle) -> Result<Vec<HistoryItem>, String> {
    let dir = store_dir(&app)?;
    let mut items: Vec<HistoryItem> = std::fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "json"))
        .filter_map(|e| std::fs::read_to_string(e.path()).ok())
        .filter_map(|txt| serde_json::from_str::<Transcript>(&txt).ok())
        .map(|t| HistoryItem {
            preview: t.plain.chars().take(160).collect(),
            words: t.words.len(),
            speakers: t.speakers.iter().map(|s| edit::label(&t.names, s)).collect::<std::collections::HashSet<_>>().len(),
            id: t.id,
            provider: t.provider,
            provider_name: t.provider_name,
            model: t.model,
            file_name: t.file_name,
            file_path: t.file_path,
            created_at: t.created_at,
            duration: t.duration,
            confidence: t.confidence,
        })
        .collect();
    items.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(items)
}

fn load(app: &AppHandle, id: &str) -> Result<Transcript, String> {
    load_from(&store_dir(app)?, id)
}

/// Write to a spare file first, so a crash can't leave half a transcript.
fn write_whole(file: &Path, value: &impl serde::Serialize) -> Result<(), String> {
    let spare = file.with_extension("part");
    std::fs::write(&spare, serde_json::to_vec(value).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    std::fs::rename(&spare, file).map_err(|e| e.to_string())
}

fn load_from(dir: &Path, id: &str) -> Result<Transcript, String> {
    let file = dir.join(format!("{}.json", safe_id(id)?));
    let txt = std::fs::read_to_string(file).map_err(|_| "That transcript is no longer in history.".to_string())?;
    serde_json::from_str(&txt).map_err(|e| e.to_string())
}

#[tauri::command]
fn load_transcript(app: AppHandle, id: String) -> Result<Transcript, String> {
    let mut t = load(&app, &id)?;
    t.cached = true;
    if Path::new(&t.file_path).is_file() {
        let _ = app.asset_protocol_scope().allow_file(&t.file_path);
    }
    Ok(t)
}

#[tauri::command]
fn delete_transcript(app: AppHandle, id: String) -> Result<(), String> {
    let file = store_dir(&app)?.join(format!("{}.json", safe_id(&id)?));
    std::fs::remove_file(file).map_err(|e| e.to_string())
}

// ------------------------------------------------------------ fixing by hand

/// How many changes can be undone.
const UNDO: usize = 30;

/// Change what a line says. `was` is the line as the person saw it.
#[tauri::command]
async fn edit_line(app: AppHandle, id: String, line: usize, was: String, text: String) -> Result<Transcript, String> {
    off_main(move || {
        let state = app.state::<AppState>();
        let mut undo = state.editing.lock().unwrap();
        rewrite(&store_dir(&app)?, &mut undo, &id, |t| {
            let new = edit::tidy(t, line, &was, &text)?;
            edit::line(t, line, &new);
            Ok(())
        })
    })
    .await
}

#[tauri::command]
async fn name_speaker(app: AppHandle, id: String, speakers: Vec<String>, name: String) -> Result<Transcript, String> {
    off_main(move || {
        let state = app.state::<AppState>();
        let mut undo = state.editing.lock().unwrap();
        rewrite(&store_dir(&app)?, &mut undo, &id, |t| {
            edit::name(t, &speakers, &name);
            Ok(())
        })
    })
    .await
}

/// Take back the last change made by `edit_line` or `name_speaker`.
#[tauri::command]
async fn undo_edit(app: AppHandle, id: String) -> Result<Transcript, String> {
    off_main(move || {
        let state = app.state::<AppState>();
        let mut undo = state.editing.lock().unwrap();
        take_back(&store_dir(&app)?, &mut undo, &id)
    })
    .await
}

fn rewrite(dir: &Path, undo: &mut Vec<edit::Before>, id: &str, change: impl FnOnce(&mut Transcript) -> Result<(), String>) -> Result<Transcript, String> {
    let mut t = load_from(dir, id)?;
    let before = edit::Before::new(&t);
    change(&mut t)?;
    t.edited = true;
    write_whole(&dir.join(format!("{}.json", safe_id(id)?)), &t)?;
    undo.push(before);
    if undo.len() > UNDO {
        undo.remove(0);
    }
    Ok(t)
}

fn take_back(dir: &Path, undo: &mut Vec<edit::Before>, id: &str) -> Result<Transcript, String> {
    let mut t = load_from(dir, id)?;
    let at = undo.iter().rposition(|b| b.id == id).ok_or("There's nothing left to undo.")?;
    undo.remove(at).put_back(&mut t);
    write_whole(&dir.join(format!("{}.json", safe_id(id)?)), &t)?;
    Ok(t)
}

/// Before a fresh transcript takes an edited one's place, keep the edited one
/// in History under an id of its own.
fn keep_edited(dir: &Path, id: &str) -> Result<(), String> {
    let Ok(mut t) = load_from(dir, id) else { return Ok(()) };
    if !t.edited {
        return Ok(());
    }
    t.id = hex::encode(Sha256::digest(format!("{id} {}", t.created_at)))[..32].to_string();
    write_whole(&dir.join(format!("{}.json", t.id)), &t)
}

#[tauri::command]
fn render_export(app: AppHandle, id: String, format: String) -> Result<String, String> {
    Ok(formats::render(&load(&app, &id)?, &format)?.0)
}

#[tauri::command]
fn save_export(app: AppHandle, id: String, format: String, dest: String) -> Result<(), String> {
    let (text, _) = formats::render(&load(&app, &id)?, &format)?;
    std::fs::write(&dest, text).map_err(|e| format!("Couldn't save: {e}"))
}

/// Save several transcripts into a folder, named after their recordings.
/// Returns how many were saved; ones since deleted from History are passed over.
#[tauri::command]
async fn save_exports(app: AppHandle, ids: Vec<String>, format: String, suffix: String, folder: String) -> Result<usize, String> {
    off_main(move || export_all(&store_dir(&app)?, &ids, &format, &suffix, Path::new(&folder))).await
}

fn export_all(transcripts: &Path, ids: &[String], format: &str, suffix: &str, folder: &Path) -> Result<usize, String> {
    use std::io::Write;
    let mut saved = 0;
    for t in ids.iter().filter_map(|id| load_from(transcripts, id).ok()) {
        let (text, ext) = formats::render(&t, format)?;
        let stem = Path::new(&t.file_name).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
        // Never writes over a file: the next free name is used, like "Call (2).txt".
        let mut n = 1;
        let mut file = loop {
            let again = if n > 1 { format!(" ({n})") } else { String::new() };
            match std::fs::File::create_new(folder.join(format!("{stem}{suffix}{again}.{ext}"))) {
                Ok(f) => break f,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(format!("Couldn't save in that folder: {e}")),
            }
        };
        file.write_all(text.as_bytes()).map_err(|e| format!("Couldn't save: {e}"))?;
        saved += 1;
    }
    Ok(saved)
}

// ----------------------------------------------------------------- recording

fn recordings_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("recordings");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

/// Run something slow (disk, audio) away from the interface.
async fn off_main<T: Send + 'static>(f: impl FnOnce() -> Result<T, String> + Send + 'static) -> Result<T, String> {
    tokio::task::spawn_blocking(f).await.map_err(|e| e.to_string())?
}

#[tauri::command]
async fn microphones() -> Result<Vec<record::Mic>, String> {
    off_main(|| Ok(record::mics())).await
}

/// "granted", "ask" or "denied". With `ask`, shows the system's question if it hasn't been answered.
#[tauri::command]
async fn mic_access(ask: bool) -> Result<&'static str, String> {
    off_main(move || Ok(if ask { record::permission::ask() } else { record::permission::state() })).await
}

#[tauri::command]
async fn start_recording(app: AppHandle, mic: Option<String>, on_tick: Channel<record::Tick>) -> Result<(), String> {
    let dir = recordings_dir(&app)?;
    off_main(move || {
        let state = app.state::<AppState>();
        let mut slot = state.recording.lock().unwrap();
        if slot.is_some() {
            return Err("Already recording.".into());
        }
        *slot = Some(record::start(&dir, mic, move |t| {
            let _ = on_tick.send(t);
        })?);
        Ok(())
    })
    .await
}

#[tauri::command]
fn pause_recording(state: State<'_, AppState>, paused: bool) {
    if let Some(s) = state.recording.lock().unwrap().as_ref() {
        s.pause(paused);
    }
}

#[tauri::command]
async fn stop_recording(app: AppHandle, keep: bool) -> Result<Option<record::Recording>, String> {
    off_main(move || {
        let s = app.state::<AppState>().recording.lock().unwrap().take().ok_or("Nothing is being recorded.")?;
        record::finish(s, keep)
    })
    .await
}

#[tauri::command]
async fn recordings(app: AppHandle) -> Result<Vec<record::Recording>, String> {
    let dir = recordings_dir(&app)?;
    off_main(move || Ok(record::list(&dir))).await
}

/// Save recordings a crash cut off. Called once when the app opens.
#[tauri::command]
async fn recover_recordings(app: AppHandle) -> Result<Vec<record::Recording>, String> {
    let dir = recordings_dir(&app)?;
    off_main(move || Ok(record::recover(&dir))).await
}

#[tauri::command]
async fn waveform(app: AppHandle, name: String, bars: usize) -> Result<Vec<f32>, String> {
    let dir = recordings_dir(&app)?;
    off_main(move || record::wav::peaks(&record::find(&dir, &name)?, bars)).await
}

/// Path of the version to play or transcribe, made first if it needs to be.
#[tauri::command]
async fn clean_recording(app: AppHandle, name: String, level: String, even: bool, on_progress: Channel<f64>) -> Result<String, String> {
    let dir = recordings_dir(&app)?;
    let turn = app.state::<AppState>().cleaning.clone();
    let mine = turn.fetch_add(1, Ordering::SeqCst) + 1;
    off_main(move || {
        let path = record::cleaned(&dir, &name, &level, even, |p| {
            let _ = on_progress.send(p);
            turn.load(Ordering::SeqCst) == mine
        })?;
        let _ = app.asset_protocol_scope().allow_file(&path);
        Ok(path.to_string_lossy().to_string())
    })
    .await
}

#[tauri::command]
async fn rename_recording(app: AppHandle, name: String, to: String) -> Result<record::Recording, String> {
    let (dir, transcripts) = (recordings_dir(&app)?, store_dir(&app)?);
    off_main(move || {
        let (rec, moved) = record::rename(&dir, &name, &to)?;
        relink(&transcripts, &moved);
        Ok(rec)
    })
    .await
}

/// Point saved transcripts at files that were renamed, so they can still play them.
fn relink(transcripts: &Path, moved: &[(PathBuf, PathBuf)]) {
    for e in std::fs::read_dir(transcripts).into_iter().flatten().flatten() {
        let Some(mut t) = std::fs::read_to_string(e.path()).ok().and_then(|s| serde_json::from_str::<Transcript>(&s).ok()) else { continue };
        if let Some((_, new)) = moved.iter().find(|(old, _)| old.as_path() == Path::new(&t.file_path)) {
            t.file_path = new.to_string_lossy().to_string();
            t.file_name = new.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            if let Ok(s) = serde_json::to_string(&t) {
                let _ = std::fs::write(e.path(), s);
            }
        }
    }
}

#[tauri::command]
async fn delete_recording(app: AppHandle, name: String) -> Result<(), String> {
    let dir = recordings_dir(&app)?;
    off_main(move || record::delete(&dir, &name)).await
}

/// Copy a version of a recording to somewhere the user picked.
#[tauri::command]
async fn save_recording(app: AppHandle, path: String, dest: String) -> Result<(), String> {
    let dir = recordings_dir(&app)?;
    off_main(move || {
        let p = Path::new(&path).canonicalize().map_err(|e| e.to_string())?;
        if !p.starts_with(dir.canonicalize().map_err(|e| e.to_string())?) {
            return Err("That isn't a recording.".into());
        }
        std::fs::copy(&p, &dest).map(|_| ()).map_err(|e| format!("Couldn't save: {e}"))
    })
    .await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    migrate::run();
    tauri::Builder::default()
        .manage(AppState::default())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            app.handle().plugin(tauri_plugin_updater::Builder::new().build())?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            providers,
            key_status,
            save_key,
            save_key_file,
            import_env_key,
            delete_key,
            unlock_keys,
            check_provider,
            audio_files,
            transcribe,
            cancel,
            history,
            load_transcript,
            delete_transcript,
            edit_line,
            name_speaker,
            undo_edit,
            render_export,
            save_export,
            save_exports,
            microphones,
            mic_access,
            start_recording,
            pause_recording,
            stop_recording,
            recordings,
            recover_recordings,
            waveform,
            clean_recording,
            rename_recording,
            delete_recording,
            save_recording,
        ])
        .build(tauri::generate_context!())
        .expect("error while running tauri application")
        .run(|app, event| {
            // Quitting while recording keeps the recording.
            if let tauri::RunEvent::Exit = event
                && let Some(s) = app.state::<AppState>().recording.lock().unwrap().take()
            {
                let _ = record::finish(s, true);
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Transcript {
        let w = |t: &str, s: f64, sp: &str| Word { text: t.into(), start: s, end: s + 0.4, confidence: Some(0.9), speaker: Some(sp.into()) };
        let words = vec![w("Hello", 0.0, "1"), w("there.", 0.5, "1"), w("Hi!", 2.0, "2")];
        let segments = providers::group_words(&words);
        Transcript {
            id: "abc".into(),
            provider: "deepgram".into(),
            provider_name: "Deepgram".into(),
            model: "Nova-3".into(),
            file_name: "a.wav".into(),
            file_path: "/tmp/a.wav".into(),
            file_size: 1,
            created_at: "now".into(),
            duration: 2.4,
            language: None,
            confidence: Some(0.9),
            speakers: vec!["1".into(), "2".into()],
            plain: providers::plain_from_segments(&segments),
            segments,
            words,
            elapsed: 1.0,
            cached: false,
            settings: Settings::new(),
            names: Default::default(),
            edited: false,
        }
    }

    #[test]
    fn groups_and_formats() {
        let t = sample();
        assert_eq!(t.segments.len(), 2);
        assert_eq!(t.plain, "Hello there.\n\nHi!");
        assert!(formats::srt(&t).starts_with("1\n00:00:00,000 --> 00:00:00,900\nHello there."));
        assert!(formats::vtt(&t).contains("<v Speaker 2>Hi!"));
        assert_eq!(formats::plain_with_speakers(&t), "Speaker 1: Hello there.\n\nSpeaker 2: Hi!");
    }

    #[test]
    #[cfg(target_os = "macos")]
    fn keeps_the_mac_awake_only_while_working() {
        let running = |pid: u32| std::process::Command::new("/bin/kill").args(["-0", &pid.to_string()]).output().unwrap().status.success();
        let awake = Awake::new();
        let pid = awake.0.as_ref().unwrap().id();
        assert!(running(pid));
        drop(awake);
        assert!(!running(pid));
    }

    #[test]
    fn finds_recordings_in_files_and_folders() {
        let dir = std::env::temp_dir().join(format!("saymoth-find-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("folder/deeper")).unwrap();
        for f in ["one.MP3", "notes.txt", "folder/two.wav", "folder/._two.wav", "folder/list.pdf", "folder/deeper/three.wav"] {
            std::fs::write(dir.join(f), "x").unwrap();
        }
        let path = |f: &str| dir.join(f).to_string_lossy().to_string();
        let found = find_audio(&[path("one.MP3"), path("notes.txt"), path("folder"), path("gone.wav")]);
        assert_eq!(found.files.iter().map(|f| f.name.as_str()).collect::<Vec<_>>(), ["one.MP3", "two.wav"]);
        assert_eq!(found.skipped, ["notes.txt", "gone.wav"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn saving_several_never_writes_over_a_file() {
        let dir = std::env::temp_dir().join(format!("saymoth-all-{}", std::process::id()));
        let out = dir.join("out");
        std::fs::create_dir_all(&out).unwrap();
        let t = sample();
        for id in ["abc", "def"] {
            write_whole(&dir.join(format!("{id}.json")), &t).unwrap();
        }
        let stem = Path::new(&t.file_name).file_stem().unwrap().to_string_lossy().to_string();
        std::fs::write(out.join(format!("{stem}-speakers.txt")), "mine").unwrap();
        let ids = ["abc", "fff", "def"].map(String::from);
        assert_eq!(export_all(&dir, &ids, "speakers", "-speakers", &out), Ok(2));
        let read = |f: String| std::fs::read_to_string(out.join(f)).unwrap();
        assert_eq!(read(format!("{stem}-speakers.txt")), "mine");
        assert_eq!(read(format!("{stem}-speakers (2).txt")), formats::plain_with_speakers(&t));
        assert_eq!(read(format!("{stem}-speakers (3).txt")), formats::plain_with_speakers(&t));
        assert!(export_all(&dir, &ids, "txt", "", &dir.join("nowhere")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn fixes_and_names_reach_every_export_and_can_be_undone() {
        let dir = std::env::temp_dir().join(format!("saymoth-edit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // Transcripts saved before names existed still open.
        let mut old = serde_json::to_value(sample()).unwrap();
        old.as_object_mut().unwrap().retain(|k, _| k != "names" && k != "edited");
        std::fs::write(dir.join("abc.json"), old.to_string()).unwrap();
        let mut undo = vec![];
        let export = |f: &str| formats::render(&load_from(&dir, "abc").unwrap(), f).unwrap().0;
        let was = ["txt", "speakers", "timestamped", "srt", "vtt"].map(export);

        rewrite(&dir, &mut undo, "abc", |t| {
            let new = edit::tidy(t, 0, "Hello there.", " Hello  Tomasz. ")?;
            edit::line(t, 0, &new);
            Ok(())
        })
        .unwrap();
        rewrite(&dir, &mut undo, "abc", |t| {
            edit::name(t, &["2".into()], " Priya <R&D> ");
            Ok(())
        })
        .unwrap();
        assert_eq!(export("txt"), "Hello Tomasz.\n\nHi!");
        assert_eq!(export("speakers"), "Speaker 1: Hello Tomasz.\n\nPriya <R&D>: Hi!");
        assert!(export("timestamped").contains("[Priya <R&D>] Hi!"));
        assert!(export("srt").contains("00:00:00,000 --> 00:00:00,900\nHello Tomasz."));
        assert!(export("vtt").contains("<v Priya &lt;R&amp;D&gt;>Hi!"));
        assert!(load_from(&dir, "abc").unwrap().edited);

        // Transcribing it again keeps the fixed one as well.
        keep_edited(&dir, "abc").unwrap();
        let kept: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().len() > 30).collect();
        assert_eq!(kept.len(), 1);
        assert!(std::fs::read_to_string(kept[0].path()).unwrap().contains("Hello Tomasz."));

        take_back(&dir, &mut undo, "abc").unwrap();
        take_back(&dir, &mut undo, "abc").unwrap();
        assert_eq!(["txt", "speakers", "timestamped", "srt", "vtt"].map(export), was);
        assert!(!load_from(&dir, "abc").unwrap().edited);
        assert!(take_back(&dir, &mut undo, "abc").is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn normalises_numbers() {
        assert_eq!(normalise("Testing 1, 2, 3."), vec!["testing", "one", "two", "three"]);
    }

    /// Live check against Deepgram with the bundled clip. Run with:
    /// cargo test live_deepgram -- --ignored --nocapture
    #[tokio::test]
    #[ignore]
    async fn live_deepgram() {
        let key = std::env::var("DEEPGRAM_API_KEY").expect("DEEPGRAM_API_KEY");
        let info = providers::find("deepgram").unwrap();
        let s = providers::with_defaults(&info, &Settings::new());
        providers::check_key("deepgram", &key, &s).await.expect("key ok");
        let raw = providers::transcribe("deepgram", &key, Bytes::from_static(TEST_CLIP), "t.wav", &s, &Reporter::new(None)).await.expect("transcribe");
        let text = raw.plain.unwrap_or_default();
        println!("heard: {text} | segments {} | duration {}", raw.segments.len(), raw.duration);
        assert!(normalise(&text).contains(&"fox".to_string()));
    }
}
