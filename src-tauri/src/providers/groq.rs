//! Groq — Whisper large-v3 via the OpenAI-compatible endpoint. One request
//! per file; files over Groq's 25 MB cap are compressed (and, for very long
//! recordings, split into parts) with ffmpeg first, then stitched back.

use super::*;
use serde_json::{json, Value};
use super::audio::{find_ffmpeg, split};

const API: &str = "https://api.groq.com/openai/v1";
const NAME: &str = "Groq";
const LIMIT: usize = 24 * 1024 * 1024; // stay under the 25 MB free-tier cap
const CHUNK_SECS: f64 = 1800.0;

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "groq".into(),
        name: "Groq".into(),
        tagline: "Whisper large-v3, very fast, no speaker labels".into(),
        monogram: "Gq".into(),
        color: "#F55036".into(),
        available: true,
        key_url: "https://console.groq.com/keys".into(),
        env_var: "GROQ_API_KEY".into(),
        flow: "Sends the file and waits; big files are compressed first".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Setting it is faster and more accurate than auto-detect.".into(),
                kind: Kind::Select,
                group: "common".into(),
                options: vec![
                    opt("en", "English"),
                    opt("hi", "Hindi"),
                    opt("es", "Spanish"),
                    opt("fr", "French"),
                    opt("de", "German"),
                    opt("it", "Italian"),
                    opt("pt", "Portuguese"),
                    opt("auto", "Auto-detect"),
                ],
                default: json!("en"),
            },
            SettingDef {
                key: "keyterms".into(),
                label: "Custom words".into(),
                help: "Sent to Whisper as a spelling hint (short lists work best).".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "model".into(),
                label: "Model".into(),
                help: "Turbo is faster and cheaper, with slightly lower accuracy.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint("whisper-large-v3", "Whisper large-v3", "Most accurate"),
                    opt_hint("whisper-large-v3-turbo", "Whisper large-v3 Turbo", "Faster"),
                ],
                default: json!("whisper-large-v3"),
            },
        ],
    }
}

pub async fn check_key(key: &str) -> Result<(), String> {
    let resp = client().get(format!("{API}/models")).bearer_auth(key).send().await.map_err(|e| net_err(NAME, e))?;
    if resp.status().is_success() { Ok(()) } else { Err(api_err(NAME, resp).await) }
}

fn prompt(s: &Settings) -> Option<String> {
    let terms = s_terms(s, "keyterms");
    if terms.is_empty() {
        return None;
    }
    let mut p = String::from("Glossary: ");
    for (i, t) in terms.iter().enumerate() {
        if p.len() + t.len() > 600 {
            break;
        }
        if i > 0 {
            p.push_str(", ");
        }
        p.push_str(t);
    }
    p.push('.');
    Some(p)
}

async fn request(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter, label: &str) -> Result<Value, String> {
    let len = audio.len() as u64;
    let part = reqwest::multipart::Part::stream_with_length(progress_body(audio, rep), len).file_name(file_name.to_string());
    let mut form = reqwest::multipart::Form::new()
        .text("model", s_str(s, "model", "whisper-large-v3"))
        .text("response_format", "verbose_json")
        .text("timestamp_granularities[]", "word")
        .text("timestamp_granularities[]", "segment")
        .text("temperature", "0")
        .part("file", part);
    let lang = s_str(s, "language", "en");
    if lang != "auto" {
        form = form.text("language", lang);
    }
    if let Some(p) = prompt(s) {
        form = form.text("prompt", p);
    }
    let send = client().post(format!("{API}/audio/transcriptions")).bearer_auth(key).multipart(form).send();
    let resp = rep.tick_while(label, send).await.map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        let code = resp.status().as_u16();
        let msg = api_err(NAME, resp).await;
        return Err(if code == 413 { format!("{msg} The file is too large for your Groq plan.") } else { msg });
    }
    rep.tick_while(label, resp.json::<Value>()).await.map_err(|e| format!("Unexpected answer from Groq: {e}"))
}

pub async fn transcribe(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    if audio.len() <= LIMIT {
        let name = if file_name.is_empty() { "audio.wav" } else { file_name };
        let j = request(key, audio, name, s, rep, "Transcribing").await?;
        let mut out = Merge::default();
        out.add(&j, 0.0);
        return Ok(out.finish(s));
    }

    // Too big for one request: compress to 16 kHz mono Opus (~11 MB/hour)
    // in 30-minute parts, transcribe each, and shift their timestamps.
    let ffmpeg = find_ffmpeg().ok_or_else(|| {
        format!(
            "This file is {:.0} MB and Groq accepts up to 25 MB. Install ffmpeg (brew install ffmpeg) so the app can compress it automatically, or use another provider.",
            audio.len() as f64 / 1_048_576.0
        )
    })?;
    rep.emit("upload", "Compressing audio for Groq", rep.upload_range.0, Some("Using ffmpeg".into()));
    let dir = std::env::temp_dir().join(format!("hearsay-groq-{}", std::process::id() as u128 * 1_000_000 + chrono::Utc::now().timestamp_subsec_micros() as u128));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let result = async {
        let input = dir.join("input");
        std::fs::write(&input, &audio).map_err(|e| e.to_string())?;
        drop(audio);
        let parts = tokio::task::spawn_blocking({
            let (ffmpeg, dir, input) = (ffmpeg.clone(), dir.clone(), input.clone());
            move || split(&ffmpeg, &input, &dir, CHUNK_SECS)
        })
        .await
        .map_err(|e| e.to_string())??;

        let n = parts.len();
        let (lo, hi) = (rep.upload_range.0 + 3.0, rep.process_range.1);
        let mut merge = Merge::default();
        let mut offset = 0.0;
        for (i, p) in parts.iter().enumerate() {
            let a = lo + (hi - lo) * i as f64 / n as f64;
            let b = lo + (hi - lo) * (i + 1) as f64 / n as f64;
            let mut r = rep.clone();
            r.upload_range = (a, a + (b - a) * 0.4);
            r.process_range = (a + (b - a) * 0.4, b);
            r.est_secs = 4.0 + CHUNK_SECS / 120.0;
            let bytes = Bytes::from(std::fs::read(p).map_err(|e| e.to_string())?);
            let label = if n > 1 { format!("Transcribing part {} of {n}", i + 1) } else { "Transcribing".into() };
            let j = request(key, bytes, "part.ogg", s, &r, &label).await?;
            let d = j["duration"].as_f64().unwrap_or(CHUNK_SECS);
            merge.add(&j, offset);
            offset += d;
        }
        Ok::<_, String>(merge.finish(s))
    }
    .await;
    let _ = std::fs::remove_dir_all(&dir);
    result
}

/// Collects Whisper segments and words from one or more parts.
#[derive(Default)]
struct Merge {
    segments: Vec<Segment>,
    words: Vec<Word>,
    duration: f64,
    language: Option<String>,
}

impl Merge {
    fn add(&mut self, j: &Value, offset: f64) {
        let segs = j["segments"].as_array().cloned().unwrap_or_default();
        let words = j["words"].as_array().cloned().unwrap_or_default();
        let mut wi = 0;
        for sg in &segs {
            let (st, en) = (sg["start"].as_f64().unwrap_or(0.0), sg["end"].as_f64().unwrap_or(0.0));
            let conf = sg["avg_logprob"].as_f64().map(|lp| lp.exp().clamp(0.0, 1.0));
            let text = sg["text"].as_str().unwrap_or("").trim().to_string();
            // Whisper's word list is unpunctuated; borrow the punctuated
            // tokens from the segment text when the counts line up.
            let mut seg_words = vec![];
            while wi < words.len() && words[wi]["start"].as_f64().unwrap_or(0.0) < en + 0.01 {
                seg_words.push(&words[wi]);
                wi += 1;
            }
            let tokens: Vec<&str> = text.split_whitespace().collect();
            let aligned = tokens.len() == seg_words.len();
            for (k, w) in seg_words.iter().enumerate() {
                self.words.push(Word {
                    text: if aligned { tokens[k].to_string() } else { w["word"].as_str().unwrap_or("").trim().to_string() },
                    start: w["start"].as_f64().unwrap_or(0.0) + offset,
                    end: w["end"].as_f64().unwrap_or(0.0) + offset,
                    confidence: conf,
                    speaker: None,
                });
            }
            if !text.is_empty() {
                self.segments.push(Segment { start: st + offset, end: en + offset, speaker: None, text, confidence: conf });
            }
        }
        if segs.is_empty() {
            if let Some(t) = j["text"].as_str().filter(|t| !t.trim().is_empty()) {
                let d = j["duration"].as_f64().unwrap_or(0.0);
                self.segments.push(Segment { start: offset, end: offset + d, speaker: None, text: t.trim().into(), confidence: None });
            }
        }
        self.duration = self.duration.max(offset + j["duration"].as_f64().unwrap_or(0.0));
        if self.language.is_none() {
            self.language = j["language"].as_str().map(String::from);
        }
    }

    fn finish(self, s: &Settings) -> RawResult {
        let last_end = self.segments.last().map(|x| x.end).unwrap_or(0.0);
        let confidence = {
            let c: Vec<f64> = self.segments.iter().filter_map(|x| x.confidence).collect();
            if c.is_empty() { None } else { Some(c.iter().sum::<f64>() / c.len() as f64) }
        };
        RawResult {
            model: s_str(s, "model", "whisper-large-v3"),
            duration: self.duration.max(last_end),
            language: self.language,
            confidence,
            plain: None,
            segments: self.segments,
            words: self.words,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stitches_parts_and_keeps_punctuation() {
        let part = json!({
            "duration": 10.0, "language": "english",
            "segments": [{"start": 0.0, "end": 2.0, "text": " Hello, world.", "avg_logprob": -0.1}],
            "words": [{"word": "Hello", "start": 0.0, "end": 0.5}, {"word": "world", "start": 0.6, "end": 1.2}]
        });
        let mut m = Merge::default();
        m.add(&part, 0.0);
        m.add(&part, 10.0);
        let r = m.finish(&Settings::new());
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.words[0].text, "Hello,");
        assert_eq!(r.words[1].text, "world.");
        assert!((r.words[2].start - 10.0).abs() < 1e-9);
        assert!((r.duration - 20.0).abs() < 1e-9);
    }

}
