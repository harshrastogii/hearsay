//! AssemblyAI — upload the file, create a transcript, poll until completed.

use super::*;
use serde_json::{json, Value};
use std::time::Duration;

const NAME: &str = "AssemblyAI";
const STT37: &str = "assemblyai-stt-3-7";

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "assemblyai".into(),
        name: NAME.into(),
        tagline: "Accurate, with prompting and many languages".into(),
        monogram: "Ai".into(),
        color: "#2545D3".into(),
        available: true,
        key_url: "https://www.assemblyai.com/dashboard/api-keys".into(),
        env_var: "ASSEMBLYAI_API_KEY".into(),
        flow: "Uploads the file, then checks back until it's done".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Spoken language. Auto-detect identifies it from the audio.".into(),
                kind: Kind::Select,
                group: "common".into(),
                options: vec![
                    opt("en_au", "English (Australia)"),
                    opt("en_us", "English (US)"),
                    opt("en_uk", "English (UK)"),
                    opt("en", "English (any accent)"),
                    opt("hi", "Hindi"),
                    opt("es", "Spanish"),
                    opt("fr", "French"),
                    opt("de", "German"),
                    opt("auto", "Auto-detect"),
                ],
                default: json!("en_au"),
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
                help: "Names, places or jargon to get right (up to 6 words each).".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "region".into(),
                label: "Region".into(),
                help: "EU keeps audio and transcripts in Europe.".into(),
                kind: Kind::Select,
                group: "connection".into(),
                options: vec![opt("us", "United States"), opt("eu", "Europe")],
                default: json!("us"),
            },
            SettingDef {
                key: "speech_model".into(),
                label: "Model".into(),
                help: "STT 3.7 is the recommended model.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint(STT37, "STT 3.7", "Recommended"),
                    opt_hint("universal-2", "Universal-2", "Widest language support"),
                ],
                default: json!(STT37),
            },
            SettingDef {
                key: "speakers_expected".into(),
                label: "Number of speakers".into(),
                help: "Tell it how many people speak, if you know.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("auto", "Work it out"), opt("2", "2"), opt("3", "3"), opt("4", "4"), opt("5", "5"), opt("6", "6")],
                default: json!("auto"),
            },
            SettingDef {
                key: "format_text".into(),
                label: "Smart formatting".into(),
                help: "Punctuation, casing and written-form numbers.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(true),
            },
            SettingDef {
                key: "disfluencies".into(),
                label: "Keep filler words".into(),
                help: "Include “um” and “uh”.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(false),
            },
            SettingDef {
                key: "filter_profanity".into(),
                label: "Profanity filter".into(),
                help: "Mask swear words.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(false),
            },
        ],
    }
}

fn host(s: &Settings) -> &'static str {
    if s_str(s, "region", "us") == "eu" { "https://api.eu.assemblyai.com/v2" } else { "https://api.assemblyai.com/v2" }
}

pub async fn check_key(key: &str, s: &Settings) -> Result<(), String> {
    let resp = client()
        .get(format!("{}/transcript", host(s)))
        .query(&[("limit", "1")])
        .header("authorization", key)
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if resp.status().is_success() { Ok(()) } else { Err(api_err(NAME, resp).await) }
}

fn request(audio_url: &str, s: &Settings) -> Value {
    let model = s_str(s, "speech_model", STT37);
    let lang = s_str(s, "language", "en_au");
    let mut models = vec![model.clone()];
    let mut body = json!({
        "audio_url": audio_url,
        "speaker_labels": s_bool(s, "diarize", true),
        "format_text": s_bool(s, "format_text", true),
        "punctuate": true,
        "disfluencies": s_bool(s, "disfluencies", false),
        "filter_profanity": s_bool(s, "filter_profanity", false),
    });
    if lang == "auto" {
        body["language_detection"] = json!(true);
        if model == STT37 {
            models.push("universal-2".into()); // fallback for languages 3.7 lacks
        }
    } else {
        body["language_code"] = json!(lang);
    }
    body["speech_models"] = json!(models);
    if s_bool(s, "diarize", true) {
        if let Ok(n) = s_str(s, "speakers_expected", "auto").parse::<u32>() {
            body["speakers_expected"] = json!(n);
        }
    }
    let terms = s_terms(s, "keyterms");
    if !terms.is_empty() {
        body["keyterms_prompt"] = json!(terms);
    }
    body
}

pub async fn transcribe(key: &str, audio: Bytes, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    let base = host(s);
    let http = client();

    let up = http
        .post(format!("{base}/upload"))
        .header("authorization", key)
        .header("Content-Type", "application/octet-stream")
        .body(progress_body(audio, rep))
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if !up.status().is_success() {
        return Err(api_err(NAME, up).await);
    }
    let up: Value = up.json().await.map_err(|e| e.to_string())?;
    let url = up["upload_url"].as_str().ok_or("AssemblyAI didn't return an upload URL")?;

    let created = http
        .post(format!("{base}/transcript"))
        .header("authorization", key)
        .json(&request(url, s))
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if !created.status().is_success() {
        return Err(api_err(NAME, created).await);
    }
    let created: Value = created.json().await.map_err(|e| e.to_string())?;
    let id = created["id"].as_str().ok_or("AssemblyAI didn't return a transcript id")?.to_string();

    let poll = async {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let r = http.get(format!("{base}/transcript/{id}")).header("authorization", key).send().await.map_err(|e| net_err(NAME, e))?;
            if r.status().as_u16() == 429 {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
            if !r.status().is_success() {
                return Err(api_err(NAME, r).await);
            }
            let j: Value = r.json().await.map_err(|e| e.to_string())?;
            match j["status"].as_str().unwrap_or("") {
                "completed" => return Ok(j),
                "error" => return Err(format!("AssemblyAI couldn't transcribe this file: {}", j["error"].as_str().unwrap_or("unknown error"))),
                _ => continue,
            }
        }
    };
    let j = rep.tick_while("Transcribing", poll).await?;
    Ok(parse(&j, s))
}

fn speaker(v: &Value) -> Option<String> {
    let l = v.as_str()?;
    let c = l.chars().next()?;
    if l.len() == 1 && c.is_ascii_uppercase() {
        Some(((c as u8 - b'A') as u32 + 1).to_string())
    } else {
        Some(l.to_string())
    }
}

fn parse(j: &Value, s: &Settings) -> RawResult {
    let ms = |v: &Value| v.as_f64().unwrap_or(0.0) / 1000.0;
    let words: Vec<Word> = j["words"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|w| Word {
            text: w["text"].as_str().unwrap_or("").to_string(),
            start: ms(&w["start"]),
            end: ms(&w["end"]),
            confidence: w["confidence"].as_f64(),
            speaker: speaker(&w["speaker"]),
        })
        .collect();
    let mut segments: Vec<Segment> = j["utterances"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|u| Segment {
            start: ms(&u["start"]),
            end: ms(&u["end"]),
            speaker: speaker(&u["speaker"]),
            text: u["text"].as_str().unwrap_or("").trim().to_string(),
            confidence: u["confidence"].as_f64(),
        })
        .collect();
    if segments.is_empty() {
        segments = group_words(&words);
    }
    let last_end = words.last().map(|w| w.end).unwrap_or(0.0);
    RawResult {
        model: j["speech_model_used"].as_str().map(String::from).unwrap_or_else(|| s_str(s, "speech_model", STT37)),
        duration: j["audio_duration"].as_f64().unwrap_or(0.0).max(last_end),
        language: j["language_code"].as_str().map(String::from),
        confidence: j["confidence"].as_f64(),
        plain: None,
        segments,
        words,
    }
}
