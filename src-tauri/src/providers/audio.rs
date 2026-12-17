//! Shared audio preparation. Providers with size, length or format limits get
//! the file re-encoded by ffmpeg into 16 kHz mono Ogg Opus parts of a fixed
//! length, so part `i` starts at `i * chunk_secs` in the original.

use super::Reporter;
use bytes::Bytes;
use std::path::{Path, PathBuf};

pub fn find_ffmpeg() -> Option<PathBuf> {
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    // Apps opened from the Dock/Finder get a minimal PATH, so check the usual
    // install places too (Homebrew, MacPorts, Linux packages).
    let mut c: Vec<PathBuf> = if cfg!(windows) {
        vec![]
    } else {
        ["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin", "/usr/bin", "/snap/bin"].iter().map(|d| Path::new(d).join(exe)).collect()
    };
    if let Some(path) = std::env::var_os("PATH") {
        c.extend(std::env::split_paths(&path).map(|d| d.join(exe)));
    }
    c.into_iter().find(|p| p.is_file())
}

pub fn split(ffmpeg: &Path, input: &Path, dir: &Path, chunk_secs: f64) -> Result<Vec<PathBuf>, String> {
    let pattern = dir.join("part_%03d.ogg");
    let mut cmd = std::process::Command::new(ffmpeg);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW: no console flash
    }
    let out = cmd
        .args(["-hide_banner", "-loglevel", "error", "-y", "-i"])
        .arg(input)
        .args(["-vn", "-ac", "1", "-ar", "16000", "-c:a", "libopus", "-b:a", "24k", "-f", "segment", "-segment_time"])
        .arg(format!("{chunk_secs}"))
        .args(["-reset_timestamps", "1"])
        .arg(&pattern)
        .output()
        .map_err(|e| format!("Couldn't run ffmpeg: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "ffmpeg couldn't convert this file: {}",
            String::from_utf8_lossy(&out.stderr).lines().last().unwrap_or("unknown error")
        ));
    }
    let mut parts: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| e.to_string())?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("part_")))
        .collect();
    parts.sort();
    if parts.is_empty() {
        return Err("ffmpeg produced no audio. Is this file audio or video?".into());
    }
    Ok(parts)
}

/// Re-encode `audio` into Opus parts of `chunk_secs` each. `why` tells the
/// user why conversion is needed if ffmpeg isn't installed.
pub async fn opus_parts(audio: Bytes, chunk_secs: f64, rep: &Reporter, why: &str) -> Result<Vec<Bytes>, String> {
    let ffmpeg = find_ffmpeg().ok_or_else(|| {
        format!("{why} Install ffmpeg (brew install ffmpeg) so the app can convert it automatically, or use another provider.")
    })?;
    rep.emit("upload", "Preparing audio", rep.upload_range.0, Some("Converting with ffmpeg".into()));
    let stamp = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("hearsay-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let out = async {
        let input = dir.join("input");
        tokio::fs::write(&input, &audio).await.map_err(|e| e.to_string())?;
        drop(audio);
        let paths = tokio::task::spawn_blocking({
            let (f, d, i) = (ffmpeg.clone(), dir.clone(), input.clone());
            move || split(&f, &i, &d, chunk_secs)
        })
        .await
        .map_err(|e| e.to_string())??;
        let mut v = Vec::with_capacity(paths.len());
        for p in paths {
            v.push(Bytes::from(tokio::fs::read(&p).await.map_err(|e| e.to_string())?));
        }
        Ok(v)
    }
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// A reporter whose upload and processing ranges cover part `i` of `n`.
pub fn part_reporter(rep: &Reporter, i: usize, n: usize, est_secs: f64) -> Reporter {
    let (lo, hi) = (rep.upload_range.0 + 3.0, rep.process_range.1);
    let a = lo + (hi - lo) * i as f64 / n as f64;
    let b = lo + (hi - lo) * (i + 1) as f64 / n as f64;
    let mut r = rep.clone();
    r.upload_range = (a, a + (b - a) * 0.4);
    r.process_range = (a + (b - a) * 0.4, b);
    r.est_secs = est_secs;
    r
}

/// WAV or FLAC, judged by the file's first bytes.
pub fn is_wav_or_flac(audio: &[u8]) -> bool {
    audio.starts_with(b"RIFF") || audio.starts_with(b"fLaC")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_splits_audio() {
        let Some(ff) = find_ffmpeg() else { return };
        let dir = std::env::temp_dir().join("hearsay-audio-test");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let input = dir.join("input");
        std::fs::write(&input, include_bytes!("../../assets/test-clip.wav")).unwrap();
        let parts = split(&ff, &input, &dir, 2.0).expect("split");
        assert_eq!(parts.len(), 3, "5 s clip in 2 s parts");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
