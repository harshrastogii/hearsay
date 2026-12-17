//! Gladia — upload the file, start a pre-recorded job, poll until done.

use super::*;
use serde_json::{json, Value};
use std::time::Duration;

const API: &str = "https://api.gladia.io/v2";
const NAME: &str = "Gladia";

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "gladia".into(),
        name: NAME.into(),
        tagline: "Fast, multilingual, code-switching".into(),
        monogram: "G".into(),
        color: "#6D5DF6".into(),
        available: true,
        key_url: "https://app.gladia.io/apikeys".into(),
        env_var: "GLADIA_API_KEY".into(),
        flow: "Uploads the file, then checks back until it's done".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Spoken language. Auto-detect identifies it from the audio.".into(),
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
                    opt_hint("switch", "Mixed languages", "Detects per sentence"),
                ],
                default: json!("en"),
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
                help: "Names, places or jargon to recognise (custom vocabulary).".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "model".into(),
                label: "Model".into(),
                help: "Solaria-1 handles any language. Solaria-3 needs one fixed language (EN, FR, DE, ES, IT).".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint("solaria-1", "Solaria-1", "Default, all languages"),
                    opt_hint("solaria-3", "Solaria-3", "Newest, 5 languages"),
                ],
                default: json!("solaria-1"),
            },
            SettingDef {
                key: "speakers".into(),
                label: "Number of speakers".into(),
                help: "Tell it how many people speak, if you know.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("auto", "Work it out"), opt("2", "2"), opt("3", "3"), opt("4", "4"), opt("5", "5"), opt("6", "6")],
                default: json!("auto"),
            },
            SettingDef {
                key: "punctuation_enhanced".into(),
                label: "Better punctuation".into(),
                help: "Gladia's enhanced punctuation (alpha).".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(false),
            },
        ],
    }
}

pub async fn check_key(key: &str) -> Result<(), String> {
    let resp = client()
        .get(format!("{API}/pre-recorded"))
        .query(&[("limit", "1")])
        .header("x-gladia-key", key)
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if resp.status().is_success() { Ok(()) } else { Err(api_err(NAME, resp).await) }
}

fn request(audio_url: &str, s: &Settings) -> Value {
    let lang = s_str(s, "language", "en");
    let mut body = json!({
        "audio_url": audio_url,
        "model": s_str(s, "model", "solaria-1"),
        "diarization": s_bool(s, "diarize", true),
        "punctuation_enhanced": s_bool(s, "punctuation_enhanced", false),
    });
    body["language_config"] = match lang.as_str() {
        "auto" => json!({ "languages": [], "code_switching": false }),
        "switch" => json!({ "languages": [], "code_switching": true }),
        l => json!({ "languages": [l], "code_switching": false }),
    };
    if s_bool(s, "diarize", true) {
        if let Ok(n) = s_str(s, "speakers", "auto").parse::<u32>() {
            body["diarization_config"] = json!({ "number_of_speakers": n });
        }
    }
    let terms = s_terms(s, "keyterms");
    if !terms.is_empty() {
        body["custom_vocabulary"] = json!(true);
        body["custom_vocabulary_config"] = json!({ "vocabulary": terms });
    }
    body
}

pub async fn transcribe(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    let http = client();
    let len = audio.len() as u64;
    let part = reqwest::multipart::Part::stream_with_length(progress_body(audio, rep), len)
        .file_name(if file_name.is_empty() { "audio".to_string() } else { file_name.to_string() });
    let up = http
        .post(format!("{API}/upload"))
        .header("x-gladia-key", key)
        .multipart(reqwest::multipart::Form::new().part("audio", part))
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if !up.status().is_success() {
        return Err(api_err(NAME, up).await);
    }
    let up: Value = up.json().await.map_err(|e| e.to_string())?;
    let url = up["audio_url"].as_str().ok_or("Gladia didn't return an audio URL")?;

    let created = http
        .post(format!("{API}/pre-recorded"))
        .header("x-gladia-key", key)
        .json(&request(url, s))
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if !created.status().is_success() {
        return Err(api_err(NAME, created).await);
    }
    let created: Value = created.json().await.map_err(|e| e.to_string())?;
    let id = created["id"].as_str().ok_or("Gladia didn't return a job id")?.to_string();

    let poll = async {
        loop {
            tokio::time::sleep(Duration::from_secs(2)).await;
            let r = http.get(format!("{API}/pre-recorded/{id}")).header("x-gladia-key", key).send().await.map_err(|e| net_err(NAME, e))?;
            if !r.status().is_success() {
                return Err(api_err(NAME, r).await);
            }
            let j: Value = r.json().await.map_err(|e| e.to_string())?;
            match j["status"].as_str().unwrap_or("") {
                "done" => return Ok(j),
                "error" => return Err(format!("Gladia couldn't transcribe this file (error {}).", j["error_code"])),
                _ => continue,
            }
        }
    };
    let j = rep.tick_while("Transcribing", poll).await?;
    Ok(parse(&j, s))
}

fn parse(j: &Value, s: &Settings) -> RawResult {
    let diarize = s_bool(s, "diarize", true);
    let tr = &j["result"]["transcription"];
    let spk = |u: &Value| if diarize { u["speaker"].as_u64().map(|n| (n + 1).to_string()) } else { None };
    let mut words = vec![];
    let mut segments = vec![];
    for u in tr["utterances"].as_array().into_iter().flatten() {
        let sp = spk(u);
        for w in u["words"].as_array().into_iter().flatten() {
            words.push(Word {
                text: w["word"].as_str().unwrap_or("").trim().to_string(),
                start: w["start"].as_f64().unwrap_or(0.0),
                end: w["end"].as_f64().unwrap_or(0.0),
                confidence: w["confidence"].as_f64(),
                speaker: sp.clone(),
            });
        }
        let text = u["text"].as_str().unwrap_or("").trim().to_string();
        if !text.is_empty() {
            segments.push(Segment {
                start: u["start"].as_f64().unwrap_or(0.0),
                end: u["end"].as_f64().unwrap_or(0.0),
                speaker: sp,
                text,
                confidence: u["confidence"].as_f64(),
            });
        }
    }
    words.retain(|w| !w.text.is_empty());
    let last_end = words.last().map(|w| w.end).unwrap_or(0.0);
    RawResult {
        model: s_str(s, "model", "solaria-1"),
        duration: j["result"]["metadata"]["audio_duration"].as_f64().or(j["file"]["audio_duration"].as_f64()).unwrap_or(0.0).max(last_end),
        language: tr["languages"][0].as_str().map(String::from),
        confidence: avg_conf(&words),
        plain: None,
        segments,
        words,
    }
}
