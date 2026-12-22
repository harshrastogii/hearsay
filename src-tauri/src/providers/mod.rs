//! Provider adapters. Each one: (1) maps shared + own settings to its API,
//! (2) sends the audio its own way, (3) converts the answer to `RawResult`.

pub mod assemblyai;
pub mod audio;
pub mod azure;
pub mod deepgram;
pub mod elevenlabs;
pub mod gladia;
pub mod google;
pub mod groq;
pub mod speechmatics;

use crate::model::*;
use bytes::Bytes;
use futures_util::stream;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::ipc::Channel;

// ----------------------------------------------------------------- registry

pub fn all() -> Vec<ProviderInfo> {
    vec![
        deepgram::info(),
        speechmatics::info(),
        assemblyai::info(),
        gladia::info(),
        elevenlabs::info(),
        groq::info(),
        azure::info(),
        google::info(),
    ]
}

pub fn find(id: &str) -> Result<ProviderInfo, String> {
    all()
        .into_iter()
        .find(|p| p.id == id && p.available)
        .ok_or_else(|| format!("Unknown provider “{id}”"))
}

/// Fill in defaults for any setting the UI didn't send.
pub fn with_defaults(info: &ProviderInfo, s: &Settings) -> Settings {
    let mut out = Settings::new();
    for d in &info.settings {
        let v = s.get(&d.key).cloned().unwrap_or_else(|| d.default.clone());
        out.insert(d.key.clone(), v);
    }
    out
}

/// Which setting holds each provider's model choice.
pub fn model_key(id: &str) -> &'static str {
    match id {
        "speechmatics" => "operating_point",
        "assemblyai" => "speech_model",
        "elevenlabs" => "model_id",
        _ => "model",
    }
}

pub fn model_label(info: &ProviderInfo, s: &Settings, key: &str) -> String {
    let val = s.get(key).cloned();
    info.settings
        .iter()
        .find(|d| d.key == key)
        .and_then(|d| d.options.iter().find(|o| Some(&o.value) == val.as_ref()))
        .map(|o| o.label.clone())
        .unwrap_or_default()
}

pub async fn check_key(id: &str, key: &str, s: &Settings) -> Result<(), String> {
    match id {
        "deepgram" => deepgram::check_key(key).await,
        "speechmatics" => speechmatics::check_key(key, s).await,
        "assemblyai" => assemblyai::check_key(key, s).await,
        "gladia" => gladia::check_key(key).await,
        "elevenlabs" => elevenlabs::check_key(key).await,
        "groq" => groq::check_key(key).await,
        "azure" => azure::check_key(key, s).await,
        "google" => google::check_key(key).await,
        _ => Err("Provider not available yet".into()),
    }
}

pub async fn transcribe(
    id: &str,
    key: &str,
    audio: Bytes,
    file_name: &str,
    s: &Settings,
    rep: &Reporter,
) -> Result<RawResult, String> {
    match id {
        "deepgram" => deepgram::transcribe(key, audio, s, rep).await,
        "speechmatics" => speechmatics::transcribe(key, audio, file_name, s, rep).await,
        "assemblyai" => assemblyai::transcribe(key, audio, s, rep).await,
        "gladia" => gladia::transcribe(key, audio, file_name, s, rep).await,
        "elevenlabs" => elevenlabs::transcribe(key, audio, file_name, s, rep).await,
        "groq" => groq::transcribe(key, audio, file_name, s, rep).await,
        "azure" => azure::transcribe(key, audio, file_name, s, rep).await,
        "google" => google::transcribe(key, audio, s, rep).await,
        _ => Err("Provider not available yet".into()),
    }
}

// -------------------------------------------------------------------- http

pub fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(60 * 60 * 2))
        .user_agent(concat!("saymoth/", env!("CARGO_PKG_VERSION")))
        .build()
        .expect("http client")
}

pub fn net_err(provider: &str, e: reqwest::Error) -> String {
    if e.is_connect() || e.is_timeout() {
        format!("Couldn't reach {provider} — check your internet connection.")
    } else {
        format!("Network error talking to {provider}: {e}")
    }
}

/// Turn a non-2xx response into a friendly message.
pub async fn api_err(provider: &str, resp: reqwest::Response) -> String {
    let code = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|j| {
            ["err_msg", "detail", "error", "message", "reason"]
                .iter()
                .find_map(|k| j.get(*k).and_then(|v| v.as_str()).map(String::from))
                // Google, Azure and OpenAI-style APIs nest it: {"error": {"message": …}}
                .or_else(|| j["error"]["message"].as_str().map(String::from))
        })
        .unwrap_or_else(|| body.chars().take(240).collect());
    match code {
        401 | 403 => format!("{provider} rejected the API key ({code}). {detail}"),
        402 => format!("{provider} says the account is out of credit ({code}). {detail}"),
        429 => format!("{provider} is rate-limiting requests ({code}). Try again in a minute. {detail}"),
        _ => format!("{provider} error {code}: {detail}"),
    }
}

/// A request body that reports upload progress as it streams.
pub fn progress_body(audio: Bytes, rep: &Reporter) -> reqwest::Body {
    const CHUNK: usize = 256 * 1024;
    let total = audio.len() as u64;
    let rep = rep.clone();
    let chunks: Vec<Bytes> = (0..audio.len())
        .step_by(CHUNK)
        .map(|i| audio.slice(i..(i + CHUNK).min(audio.len())))
        .collect();
    let mut sent = 0u64;
    let mut last_report: Option<Instant> = None;
    rep.upload_started();
    let s = stream::iter(chunks.into_iter().map(move |c| {
        sent += c.len() as u64;
        let finished = sent >= total;
        // A fast connection sends hundreds of chunks a second; the bar only
        // needs a handful of updates, plus the last one.
        if finished || last_report.is_none_or(|t| t.elapsed() >= UPLOAD_REPORT_EVERY) {
            last_report = Some(Instant::now());
            rep.upload(sent, total);
        }
        if finished {
            rep.upload_finished();
        }
        Ok::<Bytes, std::io::Error>(c)
    }));
    reqwest::Body::wrap_stream(s)
}

// ---------------------------------------------------------------- progress

const UPLOAD_REPORT_EVERY: Duration = Duration::from_millis(80);

/// Where one request is: still sending audio, or waiting on the provider.
#[derive(Default)]
struct Flow {
    uploading: bool,
    processing_since: Option<Instant>,
}

/// Maps each step of a run onto a 0–100 bar and streams it to the UI.
/// The bar never moves backwards within a run.
#[derive(Clone)]
pub struct Reporter {
    ch: Option<Arc<Channel<Progress>>>,
    pub upload_range: (f64, f64),
    pub process_range: (f64, f64),
    /// expected processing seconds, for the eased estimate
    pub est_secs: f64,
    /// highest percentage shown so far, shared by every part of a run
    peak: Arc<Mutex<f64>>,
    flow: Arc<Mutex<Flow>>,
}

impl Reporter {
    pub fn new(ch: Option<Channel<Progress>>) -> Self {
        Self {
            ch: ch.map(Arc::new),
            upload_range: (5.0, 55.0),
            process_range: (55.0, 95.0),
            est_secs: 20.0,
            peak: Arc::default(),
            flow: Arc::default(),
        }
    }

    /// A reporter for the next request of the same run (one part of a long
    /// file): its own upload and timer, but the same bar.
    pub fn next_part(&self, upload_range: (f64, f64), process_range: (f64, f64), est_secs: f64) -> Self {
        Self { upload_range, process_range, est_secs, flow: Arc::default(), ..self.clone() }
    }

    fn upload_started(&self) {
        *self.flow.lock().unwrap() = Flow { uploading: true, processing_since: None };
    }

    /// The provider has all the audio, so its processing time starts now.
    fn upload_finished(&self) {
        let mut flow = self.flow.lock().unwrap();
        flow.uploading = false;
        flow.processing_since.get_or_insert_with(Instant::now);
    }

    pub fn emit(&self, stage: &str, label: &str, pct: f64, detail: Option<String>) {
        if let Some(ch) = &self.ch {
            // Held while sending, so messages also arrive in order.
            let mut peak = self.peak.lock().unwrap();
            *peak = peak.max(pct.clamp(0.0, 100.0));
            let _ = ch.send(Progress {
                pct: *peak,
                stage: stage.into(),
                label: label.into(),
                detail,
            });
        }
    }

    pub fn upload(&self, sent: u64, total: u64) {
        let (a, b) = self.upload_range;
        let f = if total == 0 { 1.0 } else { sent as f64 / total as f64 };
        let mb = |n: u64| n as f64 / 1_048_576.0;
        self.emit(
            "upload",
            "Uploading audio",
            a + (b - a) * f,
            Some(format!("{:.1} of {:.1} MB", mb(sent), mb(total))),
        );
    }

    /// Eased estimate while the provider works: climbs quickly, then slows,
    /// approaching (never reaching) the top of the range until it's done.
    pub fn processing(&self, label: &str, elapsed: f64) {
        let (a, b) = self.process_range;
        let f = 1.0 - (-elapsed / self.est_secs.max(1.0)).exp();
        self.emit("process", label, a + (b - a) * f, Some(format!("{elapsed:.0}s")));
    }

    /// Run `fut`, ticking the processing estimate every 250 ms meanwhile.
    /// Some providers take the audio and answer in a single request, so this
    /// stays quiet while that request is still uploading. The timer carries on
    /// across calls, because reading the answer is part of the same wait.
    pub async fn tick_while<T>(&self, label: &str, fut: impl Future<Output = T>) -> T {
        tokio::pin!(fut);
        let mut iv = tokio::time::interval(Duration::from_millis(250));
        loop {
            tokio::select! {
                out = &mut fut => return out,
                _ = iv.tick() => {
                    let since = {
                        let mut flow = self.flow.lock().unwrap();
                        if flow.uploading { None } else { Some(*flow.processing_since.get_or_insert_with(Instant::now)) }
                    };
                    if let Some(since) = since {
                        self.processing(label, since.elapsed().as_secs_f64());
                    }
                }
            }
        }
    }
}

// -------------------------------------------------------- shared shaping

/// Group words into readable segments: new segment on speaker change, a
/// long pause, or a sentence end once the segment is already long.
pub fn group_words(words: &[Word]) -> Vec<Segment> {
    let mut out: Vec<Segment> = vec![];
    let mut cur: Vec<&Word> = vec![];
    let flush = |cur: &mut Vec<&Word>, out: &mut Vec<Segment>| {
        if cur.is_empty() {
            return;
        }
        let confs: Vec<f64> = cur.iter().filter_map(|w| w.confidence).collect();
        out.push(Segment {
            start: cur[0].start,
            end: cur[cur.len() - 1].end,
            speaker: cur[0].speaker.clone(),
            text: cur.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
            confidence: if confs.is_empty() { None } else { Some(confs.iter().sum::<f64>() / confs.len() as f64) },
        });
        cur.clear();
    };
    for w in words {
        if let Some(last) = cur.last() {
            let dur = w.end - cur[0].start;
            let sentence_end = last.text.ends_with(['.', '?', '!']);
            if w.speaker != last.speaker || w.start - last.end > 1.5 || (sentence_end && dur > 18.0) || dur > 45.0 {
                flush(&mut cur, &mut out);
            }
        }
        cur.push(w);
    }
    flush(&mut cur, &mut out);
    out
}

/// Paragraphs: break on speaker change; without speakers, on long pauses
/// or once a paragraph gets long.
pub fn plain_from_segments(segs: &[Segment]) -> String {
    let mut out = String::new();
    let mut para_len = 0usize;
    for (i, s) in segs.iter().enumerate() {
        if i > 0 {
            let prev = &segs[i - 1];
            let new_para = if s.speaker.is_some() || prev.speaker.is_some() {
                s.speaker != prev.speaker
            } else {
                s.start - prev.end > 1.5 || (para_len > 600 && prev.text.ends_with(['.', '?', '!']))
            };
            if new_para {
                out.push_str("\n\n");
                para_len = 0;
            } else {
                out.push(' ');
            }
        }
        out.push_str(s.text.trim());
        para_len += s.text.len();
    }
    out
}

pub fn avg_conf(words: &[Word]) -> Option<f64> {
    let c: Vec<f64> = words.iter().filter_map(|w| w.confidence).collect();
    if c.is_empty() { None } else { Some(c.iter().sum::<f64>() / c.len() as f64) }
}

/// Expected processing time, used only for the progress estimate.
pub fn estimate_secs(provider: &str, audio_secs: f64) -> f64 {
    let d = audio_secs.max(5.0);
    match provider {
        "deepgram" => 2.0 + d / 60.0,
        "speechmatics" => 15.0 + d / 6.0,
        "assemblyai" => 10.0 + d / 8.0,
        "gladia" => 8.0 + d / 10.0,
        "elevenlabs" => 3.0 + d / 30.0,
        "groq" => 2.0 + d / 150.0,
        "azure" => 4.0 + d / 40.0,
        "google" => 15.0 + d / 4.0,
        _ => 10.0 + d / 10.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// A slow server that reads the whole upload, "transcribes" for a moment,
    /// sends its headers, then takes a little longer over the answer.
    fn slow_provider() -> String {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", listener.local_addr().unwrap());
        std::thread::spawn(move || {
            let (mut sock, _) = listener.accept().unwrap();
            let mut buf = vec![0u8; 256 * 1024];
            let mut tail: Vec<u8> = vec![];
            while !tail.ends_with(b"0\r\n\r\n") {
                let n = sock.read(&mut buf).unwrap();
                tail.extend_from_slice(&buf[..n]);
                tail.drain(..tail.len().saturating_sub(5));
                std::thread::sleep(Duration::from_millis(20));
            }
            std::thread::sleep(Duration::from_millis(900));
            sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 2\r\n\r\n").unwrap();
            std::thread::sleep(Duration::from_millis(700));
            sock.write_all(b"{}").unwrap();
        });
        url
    }

    #[test]
    fn one_request_progress_only_moves_forward() {
        let seen: Arc<Mutex<Vec<(String, f64)>>> = Arc::default();
        let sink = seen.clone();
        let ch: Channel<Progress> = Channel::new(move |body| {
            if let tauri::ipc::InvokeResponseBody::Json(j) = body {
                let v: serde_json::Value = serde_json::from_str(&j).unwrap();
                sink.lock().unwrap().push((v["stage"].as_str().unwrap().into(), v["pct"].as_f64().unwrap()));
            }
            Ok(())
        });
        let mut rep = Reporter::new(Some(ch));
        rep.est_secs = 2.0;
        let url = slow_provider();
        tauri::async_runtime::block_on(async {
            let body = progress_body(Bytes::from(vec![7u8; 24 * 1024 * 1024]), &rep);
            let send = reqwest::Client::new().post(url).body(body).send();
            let resp = rep.tick_while("Transcribing", send).await.unwrap();
            let _: serde_json::Value = rep.tick_while("Transcribing", resp.json()).await.unwrap();
        });

        let seen = seen.lock().unwrap();
        for (stage, pct) in seen.iter() {
            println!("{stage:8} {pct:5.1}");
        }
        let backwards = seen.windows(2).filter(|w| w[1].1 < w[0].1).count();
        let flips = seen.windows(2).filter(|w| w[1].0 != w[0].0).count();
        println!("messages {} backwards {backwards} stage changes {flips}", seen.len());
        assert_eq!(backwards, 0, "the bar moved backwards");
        assert_eq!(flips, 1, "upload should hand over to processing exactly once");
    }
}
