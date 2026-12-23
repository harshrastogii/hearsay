//! Recording from the microphone.
//!
//! Built the way established recorders such as Audacity are:
//!   microphone callback → lock-free ring buffer → writer thread → disk
//! The callback runs on the system's audio thread and only copies samples, so
//! a slow disk or busy screen can't cause gaps. The writer thread owns the
//! file and keeps it readable at all times (see `wav`), so a crash costs about
//! a second. Cleaning (see `clean`) makes a second file afterwards and never
//! changes the original.

pub mod clean;
pub mod permission;
pub mod wav;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{ErrorKind, FromSample, SampleFormat, SizedSample};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Room for this much audio while the disk is busy.
const BUFFER_SECS: usize = 10;
const TICK: Duration = Duration::from_millis(40);
/// An unfinished recording. Renamed to .wav once it's complete.
const PART: &str = "part";

#[derive(Serialize, Clone)]
pub struct Mic {
    pub id: String,
    pub name: String,
    pub default: bool,
}

/// Sent about 25 times a second while recording.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Tick {
    pub seconds: f64,
    /// Loudest sample since the last tick, 0..=1.
    pub peak: f32,
    pub paused: bool,
    /// Set once if recording had to stop by itself. What was heard is saved.
    pub stopped: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Recording {
    pub name: String,
    pub path: String,
    pub created_at: String,
    pub duration: f64,
    pub size: u64,
}

/// What the microphone callback shares with the writer thread.
struct Shared {
    paused: AtomicBool,
    dropped: AtomicU64,
    fault: Mutex<Option<String>>,
}

/// The callback's side: mix to mono and push. No locks, no allocation, no disk.
struct Feed {
    ring: HeapProd<f32>,
    shared: Arc<Shared>,
    channels: usize,
}

impl Feed {
    fn push<T: Copy>(&mut self, data: &[T])
    where
        f32: FromSample<T>,
    {
        if self.shared.paused.load(Ordering::Relaxed) {
            return;
        }
        // Interfaces can offer many inputs; a voice is on the first one or two.
        let used = self.channels.min(2);
        let frames = data.chunks_exact(self.channels).map(|f| f[..used].iter().map(|s| f32::from_sample_(*s)).sum::<f32>() / used as f32);
        let want = data.len() / self.channels;
        let took = self.ring.push_iter(frames);
        if took < want {
            self.shared.dropped.fetch_add((want - took) as u64, Ordering::Relaxed);
        }
    }
}

enum Cmd {
    Pause(bool),
    Stop,
}

pub struct Session {
    cmd: Sender<Cmd>,
    thread: std::thread::JoinHandle<Result<PathBuf, String>>,
}

impl Session {
    pub fn pause(&self, on: bool) {
        let _ = self.cmd.send(Cmd::Pause(on));
    }

    /// Finish the file and return where it is (still named .part).
    fn stop(self) -> Result<PathBuf, String> {
        let _ = self.cmd.send(Cmd::Stop);
        self.thread.join().map_err(|_| "The recorder stopped unexpectedly.".to_string())?
    }
}

/// Writer thread. Runs until told to stop, even after the microphone is lost,
/// so the interface always gets its answer the same way.
fn write_loop(mut ring: HeapCons<f32>, shared: Arc<Shared>, cmd: Receiver<Cmd>, mut out: wav::Writer, mut on_tick: impl FnMut(Tick), mut mic: impl FnMut(bool)) -> Result<(), String> {
    let mut buf = vec![0f32; 16 * 1024];
    let mut saved = Instant::now();
    let mut failed = false;
    loop {
        let stop = match cmd.recv_timeout(TICK) {
            Ok(Cmd::Pause(on)) => {
                shared.paused.store(on, Ordering::Relaxed);
                mic(!on);
                false
            }
            Ok(Cmd::Stop) | Err(RecvTimeoutError::Disconnected) => {
                mic(false);
                shared.paused.store(true, Ordering::Relaxed);
                true
            }
            Err(RecvTimeoutError::Timeout) => false,
        };

        let mut peak = 0f32;
        let mut fault = shared.fault.lock().unwrap().take();
        while !ring.is_empty() {
            let n = ring.pop_slice(&mut buf);
            peak = buf[..n].iter().fold(peak, |m, s| m.max(s.abs()));
            if !failed && let Err(e) = out.write(&buf[..n]) {
                fault = Some(format!("Couldn't keep saving: {e}"));
                failed = true;
            }
        }
        // Keep the length true to the clock if the buffer ever overflowed.
        let lost = shared.dropped.swap(0, Ordering::Relaxed);
        if lost > 0 && !failed {
            let _ = out.write(&vec![0.0; lost as usize]);
        }
        if saved.elapsed() > Duration::from_secs(1) {
            saved = Instant::now();
            if !failed && let Err(e) = out.checkpoint() {
                fault = Some(format!("Couldn't keep saving: {e}"));
                failed = true;
            }
        }
        if fault.is_some() {
            mic(false);
            shared.paused.store(true, Ordering::Relaxed);
        }
        on_tick(Tick { seconds: out.seconds(), peak, paused: shared.paused.load(Ordering::Relaxed), stopped: fault });
        if stop {
            // If the disk filled up, the header from the last checkpoint is still good.
            return out.finish().or_else(|e| if failed { Ok(()) } else { Err(format!("Couldn't finish the recording: {e}")) });
        }
    }
}

pub fn mics() -> Vec<Mic> {
    let host = cpal::default_host();
    let default = host.default_input_device().and_then(|d| d.id().ok()).map(|i| i.to_string());
    let Ok(all) = host.input_devices() else { return vec![] };
    let mut out: Vec<Mic> = all
        .filter_map(|d| {
            let id = d.id().ok()?.to_string();
            let name = d.description().ok()?.name().to_string();
            Some(Mic { default: Some(&id) == default.as_ref(), id, name })
        })
        .collect();
    out.sort_by_key(|m| !m.default);
    out
}

fn explain(e: cpal::Error) -> String {
    match e.kind() {
        ErrorKind::PermissionDenied => "Saymoth isn't allowed to use the microphone.".into(),
        ErrorKind::DeviceNotAvailable => "The microphone was disconnected.".into(),
        ErrorKind::DeviceBusy => "Another app is using that microphone.".into(),
        _ => format!("The microphone stopped working: {e}"),
    }
}

fn open_mic(id: Option<&str>) -> Result<(cpal::Device, cpal::SupportedStreamConfig), String> {
    let host = cpal::default_host();
    // An unplugged favourite falls back to the default microphone.
    let device = id
        .and_then(|want| host.input_devices().ok()?.find(|d| d.id().is_ok_and(|i| i.to_string() == want)))
        .or_else(|| host.default_input_device())
        .ok_or("No microphone found. Connect one and try again.")?;
    let config = device.default_input_config().map_err(explain)?;
    Ok((device, config))
}

fn build(device: &cpal::Device, config: &cpal::SupportedStreamConfig, feed: Feed, shared: Arc<Shared>) -> Result<cpal::Stream, String> {
    fn go<T: SizedSample + Send + 'static>(d: &cpal::Device, c: cpal::StreamConfig, mut feed: Feed, shared: Arc<Shared>) -> Result<cpal::Stream, cpal::Error>
    where
        f32: FromSample<T>,
    {
        d.build_input_stream(
            c,
            move |data: &[T], _: &_| feed.push(data),
            move |e: cpal::Error| {
                // These three are notices; the stream carries on.
                if !matches!(e.kind(), ErrorKind::DeviceChanged | ErrorKind::Xrun | ErrorKind::RealtimeDenied) {
                    *shared.fault.lock().unwrap() = Some(explain(e));
                }
            },
            Some(Duration::from_secs(5)),
        )
    }
    let c = config.config();
    match config.sample_format() {
        SampleFormat::F32 => go::<f32>(device, c, feed, shared),
        SampleFormat::F64 => go::<f64>(device, c, feed, shared),
        SampleFormat::I8 => go::<i8>(device, c, feed, shared),
        SampleFormat::I16 => go::<i16>(device, c, feed, shared),
        SampleFormat::I24 => go::<cpal::I24>(device, c, feed, shared),
        SampleFormat::I32 => go::<i32>(device, c, feed, shared),
        SampleFormat::U8 => go::<u8>(device, c, feed, shared),
        SampleFormat::U16 => go::<u16>(device, c, feed, shared),
        SampleFormat::U32 => go::<u32>(device, c, feed, shared),
        other => return Err(format!("This microphone uses a format Saymoth can't read ({other}).")),
    }
    .map_err(explain)
}

fn channel(rate: u32, channels: usize) -> (Feed, HeapCons<f32>, Arc<Shared>) {
    let (ring, out) = HeapRb::<f32>::new(rate as usize * BUFFER_SECS).split();
    let shared = Arc::new(Shared { paused: AtomicBool::new(false), dropped: AtomicU64::new(0), fault: Mutex::new(None) });
    (Feed { ring, shared: shared.clone(), channels }, out, shared)
}

/// Start recording into `dir`. Returns once the microphone is running.
pub fn start(dir: &Path, mic: Option<String>, on_tick: impl FnMut(Tick) + Send + 'static) -> Result<Session, String> {
    let (cmd, cmds) = mpsc::channel();
    let (ready, is_ready) = mpsc::channel::<Result<(), String>>();
    let part = free_path(dir, &format!("Recording {}", chrono::Local::now().format("%Y-%m-%d at %H.%M.%S")), PART);
    // The stream is made and kept on this thread; some systems don't allow moving it.
    let thread = std::thread::Builder::new()
        .name("recorder".into())
        .spawn(move || {
            let begun = (|| {
                let (device, config) = open_mic(mic.as_deref())?;
                let rate = config.sample_rate();
                let (feed, ring, shared) = channel(rate, config.channels().max(1) as usize);
                let stream = build(&device, &config, feed, shared.clone())?;
                let out = wav::Writer::create(&part, rate).map_err(|e| format!("Can't save recordings: {e}"))?;
                if let Err(e) = stream.play() {
                    drop(out);
                    let _ = std::fs::remove_file(&part);
                    return Err(explain(e));
                }
                Ok((stream, ring, shared, out))
            })();
            match begun {
                Err(e) => {
                    let _ = ready.send(Err(e.clone()));
                    Err(e)
                }
                Ok((stream, ring, shared, out)) => {
                    let _ = ready.send(Ok(()));
                    let mic = |on: bool| {
                        let _ = if on { stream.play() } else { stream.pause() };
                    };
                    write_loop(ring, shared, cmds, out, on_tick, mic).map(|_| part)
                }
            }
        })
        .map_err(|e| e.to_string())?;
    is_ready.recv().map_err(|_| "The recorder couldn't start.".to_string())??;
    Ok(Session { cmd, thread })
}

/// Stop, and either keep the recording or throw it away.
pub fn finish(s: Session, keep: bool) -> Result<Option<Recording>, String> {
    let part = s.stop()?;
    if !keep {
        std::fs::remove_file(&part).map_err(|e| format!("Couldn't discard it: {e}"))?;
        return Ok(None);
    }
    complete(&part).map(Some)
}

fn complete(part: &Path) -> Result<Recording, String> {
    let dir = part.parent().ok_or("bad path")?;
    let to = free_path(dir, &stem(part), "wav");
    std::fs::rename(part, &to).map_err(|e| format!("Couldn't name the recording: {e}"))?;
    describe(&to)
}

/// Finish recordings that were cut off by a crash or power cut.
pub fn recover(dir: &Path) -> Vec<Recording> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == PART) && !hidden(p))
        // A live recording (in another window) is touched every second.
        .filter(|p| p.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(10))))
        .filter_map(|p| match wav::repair(&p) {
            Ok(secs) if secs >= 0.5 => complete(&p).ok(),
            // Nothing was captured: only a header.
            Ok(_) => std::fs::remove_file(&p).ok().and(None),
            Err(_) => None,
        })
        .collect()
}

// ------------------------------------------------------------------- library

fn hidden(p: &Path) -> bool {
    p.file_name().is_some_and(|n| n.to_string_lossy().starts_with('.'))
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default()
}

/// `dir/name.ext`, or `dir/name 2.ext` and so on if that's taken.
fn free_path(dir: &Path, name: &str, ext: &str) -> PathBuf {
    (1..)
        .map(|i| dir.join(if i == 1 { format!("{name}.{ext}") } else { format!("{name} {i}.{ext}") }))
        .find(|p| !p.exists())
        .unwrap()
}

fn describe(p: &Path) -> Result<Recording, String> {
    let r = wav::Reader::open(p)?;
    let m = p.metadata().map_err(|e| e.to_string())?;
    let when: chrono::DateTime<chrono::Local> = m.modified().map_err(|e| e.to_string())?.into();
    Ok(Recording { name: stem(p), path: p.to_string_lossy().to_string(), created_at: when.to_rfc3339(), duration: r.seconds(), size: m.len() })
}

pub fn list(dir: &Path) -> Vec<Recording> {
    let Ok(entries) = std::fs::read_dir(dir) else { return vec![] };
    let mut v: Vec<_> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "wav") && !hidden(p))
        .filter_map(|p| describe(&p).ok())
        .collect();
    v.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    v
}

/// The recording called `name`, making sure it really is one of ours.
pub fn find(dir: &Path, name: &str) -> Result<PathBuf, String> {
    if name.is_empty() || name.starts_with('.') || name.contains(['/', '\\', ':']) {
        return Err("Bad recording name".into());
    }
    let p = dir.join(format!("{name}.wav"));
    if p.is_file() { Ok(p) } else { Err("That recording is no longer there.".into()) }
}

fn cleaned_dir(dir: &Path) -> PathBuf {
    dir.join("cleaned")
}

fn cleaned_name(name: &str, level: &str, even: bool) -> String {
    let mut parts = vec![];
    if level != "off" {
        parts.push(format!("noise reduction {level}"));
    }
    if even {
        parts.push("even volume".into());
    }
    format!("{name} ({}).wav", parts.join(", "))
}

/// Make (or reuse) the cleaned copy of a recording.
pub fn cleaned(dir: &Path, name: &str, level: &str, even: bool, progress: impl FnMut(f64) -> bool) -> Result<PathBuf, String> {
    let src = find(dir, name)?;
    let lv = clean::Level::parse(level)?;
    if lv == clean::Level::Off && !even {
        return Ok(src);
    }
    let folder = cleaned_dir(dir);
    std::fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    let to = folder.join(cleaned_name(name, level, even));
    if to.is_file() {
        return Ok(to);
    }
    let tmp = to.with_extension(PART);
    match clean::clean(&src, &tmp, lv, even, progress) {
        Ok(()) => std::fs::rename(&tmp, &to).map(|_| to).map_err(|e| e.to_string()),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

fn cleaned_copies(dir: &Path, name: &str) -> Vec<PathBuf> {
    let prefix = format!("{name} (");
    std::fs::read_dir(cleaned_dir(dir))
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(&prefix))).collect())
        .unwrap_or_default()
}

/// Rename a recording and its cleaned copies. Returns (old path, new path) pairs.
pub fn rename(dir: &Path, name: &str, to: &str) -> Result<(Recording, Vec<(PathBuf, PathBuf)>), String> {
    let from = find(dir, name)?;
    let to: String = to.trim().chars().map(|c| if c.is_control() || r#"/\:*?"<>|"#.contains(c) { '-' } else { c }).take(120).collect();
    let to = to.trim_matches(['.', ' ']).to_string();
    if to.is_empty() {
        return Err("Give the recording a name.".into());
    }
    if to == name {
        return Ok((describe(&from)?, vec![]));
    }
    let dest = dir.join(format!("{to}.wav"));
    // Changing only capitals is fine on systems that treat them as the same file.
    if dest.exists() && to.to_lowercase() != name.to_lowercase() {
        return Err("Another recording already has that name.".into());
    }
    let copies = cleaned_copies(dir, name);
    std::fs::rename(&from, &dest).map_err(|e| format!("Couldn't rename it: {e}"))?;
    let mut moved = vec![(from, dest.clone())];
    for c in copies {
        let file = c.file_name().unwrap().to_string_lossy().to_string();
        let new = cleaned_dir(dir).join(format!("{to}{}", &file[name.len()..]));
        if std::fs::rename(&c, &new).is_ok() {
            moved.push((c, new));
        }
    }
    Ok((describe(&dest)?, moved))
}

/// Move a recording to the Trash, so a slip can be undone.
pub fn delete(dir: &Path, name: &str) -> Result<(), String> {
    let p = find(dir, name)?;
    #[allow(unused_mut)]
    let mut bin = trash::TrashContext::new();
    #[cfg(target_os = "macos")]
    {
        // The default asks Finder, which needs its own permission.
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        bin.set_delete_method(DeleteMethod::NsFileManager);
    }
    bin.delete(&p).map_err(|e| format!("Couldn't move it to the Trash: {e}"))?;
    // Cleaned copies can always be made again.
    for c in cleaned_copies(dir, name) {
        let _ = std::fs::remove_file(c);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
