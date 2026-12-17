//! Google Cloud Speech-to-Text (v1, long-running recognition).
//!
//! Google takes at most ~10 MB per request and no MP3/M4A in v1, so anything
//! but a small WAV/FLAC is converted to 16 kHz Ogg Opus in 25-minute parts
//! (~4.5 MB each). Parts are submitted together, polled, and stitched back.
//!
//! The key can be an API key, or a service-account JSON file, which is
//! exchanged for a short-lived OAuth token.

use super::audio::{is_wav_or_flac, opus_parts};
use super::*;
use futures_util::future::try_join_all;
use serde_json::{json, Value};

const API: &str = "https://speech.googleapis.com/v1";
const NAME: &str = "Google";
const DIRECT_LIMIT: usize = 7 * 1024 * 1024; // base64 grows ~33%; stay under 10 MB
const CHUNK_SECS: f64 = 1500.0;

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "google".into(),
        name: "Google Cloud STT".into(),
        tagline: "Google's speech models; API key or service account".into(),
        monogram: "Go".into(),
        color: "#1A73E8".into(),
        available: true,
        key_url: "https://console.cloud.google.com/apis/library/speech.googleapis.com".into(),
        env_var: "GOOGLE_SPEECH_API_KEY".into(),
        flow: "Converts the audio, sends it, then checks back until it's done".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Spoken language. Google needs one; it can't auto-detect here.".into(),
                kind: Kind::Select,
                group: "common".into(),
                options: vec![
                    opt("en-AU", "English (Australia)"),
                    opt("en-US", "English (US)"),
                    opt("en-GB", "English (UK)"),
                    opt("en-IN", "English (India)"),
                    opt("hi-IN", "Hindi"),
                    opt("es-ES", "Spanish"),
                    opt("fr-FR", "French"),
                    opt("de-DE", "German"),
                ],
                default: json!("en-AU"),
            },
            SettingDef {
                key: "diarize".into(),
                label: "Speaker labels".into(),
                help: "Work out who is speaking.".into(),
                kind: Kind::Toggle,
                group: "common".into(),
                options: vec![],
                default: json!(true),
            },
            SettingDef {
                key: "keyterms".into(),
                label: "Custom words".into(),
                help: "Names, places or jargon to recognise (up to 100 characters each).".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "model".into(),
                label: "Model".into(),
                help: "Latest long suits meetings and recordings. Video is a premium model for multi-speaker media.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint("latest_long", "Latest long", "Recordings, meetings"),
                    opt_hint("video", "Video", "Premium, many speakers"),
                    opt_hint("phone_call", "Phone call", "Phone-quality audio"),
                    opt_hint("default", "Default", "Older general model"),
                ],
                default: json!("latest_long"),
            },
            SettingDef {
                key: "speakers".into(),
                label: "Most speakers".into(),
                help: "The most people who might speak.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("2", "2"), opt("3", "3"), opt("4", "4"), opt("6", "6"), opt("8", "8")],
                default: json!("6"),
            },
            SettingDef {
                key: "punctuate".into(),
                label: "Punctuation".into(),
                help: "Add full stops, commas and question marks.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(true),
            },
            SettingDef {
                key: "profanity_filter".into(),
                label: "Mask swear words".into(),
                help: "Replace profanity with asterisks.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(false),
            },
        ],
    }
}

// --------------------------------------------------------------------- auth

enum Auth {
    ApiKey(String),
    Bearer(String),
}

impl Auth {
    fn apply(&self, rb: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        match self {
            Auth::ApiKey(k) => rb.header("x-goog-api-key", k),
            Auth::Bearer(t) => rb.bearer_auth(t),
        }
    }
}

/// Checks that a pasted key is either a plain API key or a service-account JSON.
pub fn validate_service_account(raw: &str) -> Result<(), String> {
    let j: Value = serde_json::from_str(raw).map_err(|_| "That isn't valid JSON. Paste the whole service-account file.".to_string())?;
    if j["type"].as_str() != Some("service_account") || j["private_key"].as_str().is_none() || j["client_email"].as_str().is_none() {
        return Err("That JSON isn't a Google service-account key. In Google Cloud, create a key for a service account and choose JSON.".into());
    }
    Ok(())
}

#[derive(serde::Serialize)]
struct Claims<'a> {
    iss: &'a str,
    scope: &'a str,
    aud: &'a str,
    iat: i64,
    exp: i64,
}

async fn auth(key: &str) -> Result<Auth, String> {
    let key = key.trim();
    if !key.starts_with('{') {
        return Ok(Auth::ApiKey(key.to_string()));
    }
    validate_service_account(key)?;
    let sa: Value = serde_json::from_str(key).map_err(|e| e.to_string())?;
    let token_uri = sa["token_uri"].as_str().unwrap_or("https://oauth2.googleapis.com/token");
    let now = chrono::Utc::now().timestamp();
    let claims = Claims {
        iss: sa["client_email"].as_str().unwrap_or_default(),
        scope: "https://www.googleapis.com/auth/cloud-platform",
        aud: token_uri,
        iat: now,
        exp: now + 3600,
    };
    let pem = sa["private_key"].as_str().unwrap_or_default();
    let enc = jsonwebtoken::EncodingKey::from_rsa_pem(pem.as_bytes()).map_err(|_| "The service account's private key couldn't be read.".to_string())?;
    let jwt = jsonwebtoken::encode(&jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256), &claims, &enc).map_err(|e| e.to_string())?;
    let resp = client()
        .post(token_uri)
        .form(&[("grant_type", "urn:ietf:params:oauth:grant-type:jwt-bearer"), ("assertion", jwt.as_str())])
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        let body: Value = resp.json().await.unwrap_or_default();
        let why = body["error_description"].as_str().or(body["error"].as_str()).unwrap_or("unknown error");
        return Err(format!("Google didn't accept the service account: {why}"));
    }
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    body["access_token"].as_str().map(|t| Auth::Bearer(t.to_string())).ok_or_else(|| "Google didn't return an access token.".into())
}

pub async fn check_key(key: &str) -> Result<(), String> {
    let a = auth(key).await?;
    let resp = a.apply(client().get(format!("{API}/operations")).query(&[("pageSize", "1")])).send().await.map_err(|e| net_err(NAME, e))?;
    // Anything past authentication (including "nothing to list") means the key works.
    match resp.status().as_u16() {
        200..=299 | 404 => Ok(()),
        _ => Err(api_err(NAME, resp).await),
    }
}

// ----------------------------------------------------------------- request

fn config(s: &Settings, opus: bool) -> Value {
    let mut c = json!({
        "languageCode": s_str(s, "language", "en-AU"),
        "model": s_str(s, "model", "latest_long"),
        "enableAutomaticPunctuation": s_bool(s, "punctuate", true),
        "enableWordTimeOffsets": true,
        "enableWordConfidence": true,
        "profanityFilter": s_bool(s, "profanity_filter", false),
    });
    if opus {
        c["encoding"] = json!("OGG_OPUS");
        c["sampleRateHertz"] = json!(16000);
    }
    if s_bool(s, "diarize", true) {
        let max = s_str(s, "speakers", "6").parse::<u32>().unwrap_or(6);
        c["diarizationConfig"] = json!({ "enableSpeakerDiarization": true, "minSpeakerCount": 1, "maxSpeakerCount": max });
    }
    let terms: Vec<String> = s_terms(s, "keyterms").into_iter().filter(|t| t.len() <= 100).collect();
    if !terms.is_empty() {
        c["speechContexts"] = json!([{ "phrases": terms, "boost": 10 }]);
    }
    c
}

async fn run_part(a: &Auth, audio: Bytes, opus: bool, s: &Settings) -> Result<Value, String> {
    use base64_lite::encode;
    let http = client();
    let body = json!({ "config": config(s, opus), "audio": { "content": encode(&audio) } });
    let resp = a.apply(http.post(format!("{API}/speech:longrunningrecognize"))).json(&body).send().await.map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        return Err(api_err(NAME, resp).await);
    }
    let op: Value = resp.json().await.map_err(|e| e.to_string())?;
    let name = op["name"].as_str().ok_or("Google didn't return an operation id")?.to_string();
    loop {
        tokio::time::sleep(Duration::from_secs(3)).await;
        let r = a.apply(http.get(format!("{API}/operations/{name}"))).send().await.map_err(|e| net_err(NAME, e))?;
        if r.status().as_u16() == 429 {
            tokio::time::sleep(Duration::from_secs(5)).await;
            continue;
        }
        if !r.status().is_success() {
            return Err(api_err(NAME, r).await);
        }
        let j: Value = r.json().await.map_err(|e| e.to_string())?;
        if j["done"].as_bool() == Some(true) {
            if let Some(msg) = j["error"]["message"].as_str() {
                return Err(format!("Google couldn't transcribe this audio: {msg}"));
            }
            return Ok(j["response"].clone());
        }
    }
}

pub async fn transcribe(key: &str, audio: Bytes, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    rep.emit("upload", "Signing in to Google", rep.upload_range.0, None);
    let a = auth(key).await?;
    let (parts, opus) = if is_wav_or_flac(&audio) && audio.len() <= DIRECT_LIMIT {
        (vec![audio], false)
    } else {
        let why = "Google needs this file converted (it accepts at most 10 MB per request, and no MP3 or M4A).";
        (opus_parts(audio, CHUNK_SECS, rep, why).await?, true)
    };
    let n = parts.len();
    rep.emit("upload", if n > 1 { "Sending parts to Google" } else { "Sending audio to Google" }, rep.upload_range.1, Some(format!("{n} part{}", if n == 1 { "" } else { "s" })));
    let jobs = parts.into_iter().map(|p| run_part(&a, p, opus, s));
    let label = if n > 1 { format!("Transcribing {n} parts") } else { "Transcribing".into() };
    let results = rep.tick_while(&label, try_join_all(jobs)).await?;
    let mut out = Merge::default();
    for (i, r) in results.iter().enumerate() {
        out.add(r, i as f64 * CHUNK_SECS, s_bool(s, "diarize", true), i);
    }
    Ok(out.finish(s, n > 1))
}

// ------------------------------------------------------------------- parse

fn secs(v: &Value) -> f64 {
    v.as_str().and_then(|t| t.trim_end_matches('s').parse().ok()).unwrap_or(0.0)
}

fn word(w: &Value, offset: f64) -> Word {
    let tag = w["speakerLabel"]
        .as_str()
        .filter(|l| !l.is_empty())
        .map(String::from)
        .or_else(|| w["speakerTag"].as_i64().filter(|t| *t > 0).map(|t| t.to_string()));
    Word {
        text: w["word"].as_str().unwrap_or("").trim().to_string(),
        start: offset + secs(&w["startTime"]),
        end: offset + secs(&w["endTime"]),
        confidence: w["confidence"].as_f64().filter(|c| *c > 0.0),
        speaker: tag,
    }
}

#[derive(Default)]
struct Merge {
    words: Vec<Word>,
    segments: Vec<Segment>,
    duration: f64,
    language: Option<String>,
    diarized: bool,
}

impl Merge {
    fn add(&mut self, resp: &Value, offset: f64, diarize: bool, part: usize) {
        let results: Vec<&Value> = resp["results"].as_array().into_iter().flatten().filter(|r| r["alternatives"][0].is_object()).collect();
        let words_of = |r: &Value| -> Vec<Word> {
            r["alternatives"][0]["words"].as_array().into_iter().flatten().map(|w| word(w, offset)).filter(|w| !w.text.is_empty()).collect()
        };
        // With diarization, Google repeats every word, with speaker labels, in
        // the top alternative of the final result.
        let last_words = results.last().map(|r| words_of(r)).unwrap_or_default();
        let earlier: usize = results.iter().take(results.len().saturating_sub(1)).map(|r| words_of(r).len()).sum();
        let labelled = diarize && !last_words.is_empty() && last_words.iter().any(|w| w.speaker.is_some()) && last_words.len() >= earlier;

        if labelled {
            self.diarized = true;
            // Speaker numbers restart in each part; keep them apart.
            let mut ws = last_words;
            if part > 0 {
                for w in &mut ws {
                    w.speaker = w.speaker.take().map(|sp| format!("{}·{sp}", part + 1));
                }
            }
            self.words.extend(ws);
        } else {
            for r in &results {
                let ws = words_of(r);
                let text = r["alternatives"][0]["transcript"].as_str().unwrap_or("").trim().to_string();
                if text.is_empty() {
                    continue;
                }
                let start = ws.first().map(|w| w.start).unwrap_or(offset);
                let end = r.get("resultEndTime").map(|v| offset + secs(v)).or(ws.last().map(|w| w.end)).unwrap_or(start);
                let conf = r["alternatives"][0]["confidence"].as_f64().filter(|c| *c > 0.0);
                self.segments.push(Segment { start, end, speaker: None, text, confidence: conf });
                self.words.extend(ws.into_iter().map(|mut w| {
                    w.speaker = None;
                    w
                }));
            }
        }
        let end = results.iter().filter_map(|r| r.get("resultEndTime")).map(|v| offset + secs(v)).fold(0.0, f64::max);
        self.duration = self.duration.max(end).max(self.words.last().map(|w| w.end).unwrap_or(0.0));
        if self.language.is_none() {
            self.language = results.iter().find_map(|r| r["languageCode"].as_str()).map(String::from);
        }
    }

    fn finish(self, s: &Settings, _multi: bool) -> RawResult {
        let segments = if self.diarized { group_words(&self.words) } else { self.segments };
        RawResult {
            model: s_str(s, "model", "latest_long"),
            duration: self.duration,
            language: self.language.or_else(|| Some(s_str(s, "language", "en-AU"))),
            confidence: avg_conf(&self.words),
            plain: None,
            segments,
            words: self.words,
        }
    }
}

/// Minimal standard base64 (the request body needs it; no extra crate).
mod base64_lite {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    pub fn encode(b: &[u8]) -> String {
        let mut out = String::with_capacity(b.len().div_ceil(3) * 4);
        for c in b.chunks(3) {
            let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
            out.push(T[(n >> 18) as usize & 63] as char);
            out.push(T[(n >> 12) as usize & 63] as char);
            out.push(if c.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
            out.push(if c.len() > 2 { T[n as usize & 63] as char } else { '=' });
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_reference() {
        assert_eq!(base64_lite::encode(b""), "");
        assert_eq!(base64_lite::encode(b"f"), "Zg==");
        assert_eq!(base64_lite::encode(b"fo"), "Zm8=");
        assert_eq!(base64_lite::encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn uses_final_result_for_speakers() {
        let resp = json!({"results": [
            {"alternatives": [{"transcript": "Hello there.", "confidence": 0.9, "words": [
                {"word": "Hello", "startTime": "0s", "endTime": "0.5s"}, {"word": "there.", "startTime": "0.6s", "endTime": "1.1s"}]}], "resultEndTime": "1.2s", "languageCode": "en-au"},
            {"alternatives": [{"transcript": "", "words": [
                {"word": "Hello", "startTime": "0s", "endTime": "0.5s", "speakerTag": 1},
                {"word": "there.", "startTime": "0.6s", "endTime": "1.1s", "speakerTag": 2}]}], "resultEndTime": "1.2s"}
        ]});
        let mut m = Merge::default();
        m.add(&resp, 0.0, true, 0);
        m.add(&resp, 1500.0, true, 1);
        let r = m.finish(&Settings::new(), true);
        assert_eq!(r.words.len(), 4);
        assert_eq!(r.words[1].speaker.as_deref(), Some("2"));
        assert_eq!(r.words[2].speaker.as_deref(), Some("2·1"));
        assert!((r.words[2].start - 1500.0).abs() < 1e-9);
        assert_eq!(r.language.as_deref(), Some("en-au"));
    }

    #[test]
    fn plain_results_become_segments() {
        let resp = json!({"results": [
            {"alternatives": [{"transcript": "One.", "words": [{"word": "One.", "startTime": "0.1s", "endTime": "0.4s"}]}], "resultEndTime": "0.5s"},
            {"alternatives": [{"transcript": "Two.", "words": [{"word": "Two.", "startTime": "1s", "endTime": "1.3s"}]}], "resultEndTime": "1.4s"}
        ]});
        let mut m = Merge::default();
        m.add(&resp, 0.0, false, 0);
        let r = m.finish(&Settings::new(), false);
        assert_eq!(r.segments.len(), 2);
        assert_eq!(r.segments[1].text, "Two.");
        assert!((r.duration - 1.4).abs() < 1e-9);
    }

    #[test]
    fn rejects_non_service_account_json() {
        assert!(validate_service_account(r#"{"type":"authorized_user"}"#).is_err());
        assert!(validate_service_account(r#"{"type":"service_account","private_key":"x","client_email":"a@b"}"#).is_ok());
    }
}
