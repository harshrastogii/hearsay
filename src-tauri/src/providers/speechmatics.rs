//! Speechmatics — start a job, poll until it's done, fetch the json-v2 transcript.

use super::*;
use serde_json::{json, Value};
use std::time::Duration;

const NAME: &str = "Speechmatics";

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "speechmatics".into(),
        name: NAME.into(),
        tagline: "Strong on accents and many languages".into(),
        monogram: "Sm".into(),
        color: "#3B5BFD".into(),
        available: true,
        key_url: "https://portal.speechmatics.com/settings/api-keys".into(),
        env_var: "SPEECHMATICS_API_KEY".into(),
        flow: "Starts a job and checks back until it's done".into(),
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
                    opt("ar", "Arabic"),
                    opt("cmn", "Mandarin"),
                    opt("ja", "Japanese"),
                    opt("auto", "Auto-detect"),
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
                help: "Names, places or jargon to recognise (sent as additional vocabulary).".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "region".into(),
                label: "Region".into(),
                help: "Where your audio is processed. Use the region your account is in.".into(),
                kind: Kind::Select,
                group: "connection".into(),
                options: vec![opt("eu1", "Europe (EU1)"), opt("us1", "United States (US1)"), opt("au1", "Australia (AU1)")],
                default: json!("eu1"),
            },
            SettingDef {
                key: "operating_point".into(),
                label: "Accuracy".into(),
                help: "Enhanced is slower and more accurate than Standard.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint("enhanced", "Enhanced", "Most accurate"),
                    opt_hint("standard", "Standard", "Faster, cheaper"),
                    opt_hint("melia-1", "Melia 1", "Newer model, no auto-detect"),
                    opt_hint("oak-1", "Oak 1", "Newer model, no auto-detect"),
                ],
                default: json!("enhanced"),
            },
            SettingDef {
                key: "output_locale".into(),
                label: "English spelling".into(),
                help: "Spelling variant for English transcripts.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("", "Default"), opt("en-AU", "Australian"), opt("en-GB", "British"), opt("en-US", "American")],
                default: json!(""),
            },
            SettingDef {
                key: "speaker_sensitivity".into(),
                label: "Speaker sensitivity".into(),
                help: "Higher finds more distinct speakers.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("0.3", "Low"), opt("0.5", "Normal"), opt("0.7", "High")],
                default: json!("0.5"),
            },
            SettingDef {
                key: "enable_entities".into(),
                label: "Smart formatting".into(),
                help: "Write dates, numbers and currency in written form.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(true),
            },
            SettingDef {
                key: "remove_disfluencies".into(),
                label: "Remove filler words".into(),
                help: "Drop “um” and “uh” (English).".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(true),
            },
        ],
    }
}

fn host(s: &Settings) -> String {
    let r = s_str(s, "region", "eu1");
    let r = if ["eu1", "us1", "au1"].contains(&r.as_str()) { r } else { "eu1".into() };
    format!("https://{r}.asr.api.speechmatics.com/v2")
}

pub async fn check_key(key: &str, s: &Settings) -> Result<(), String> {
    let resp = client()
        .get(format!("{}/jobs", host(s)))
        .query(&[("limit", "1")])
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if resp.status().is_success() { Ok(()) } else { Err(api_err(NAME, resp).await) }
}

fn config(s: &Settings) -> Value {
    let mut tc = json!({
        "language": s_str(s, "language", "en"),
        "operating_point": s_str(s, "operating_point", "enhanced"),
        "enable_entities": s_bool(s, "enable_entities", true),
    });
    if s_bool(s, "diarize", true) {
        tc["diarization"] = json!("speaker");
        let sens: f64 = s_str(s, "speaker_sensitivity", "0.5").parse().unwrap_or(0.5);
        tc["speaker_diarization_config"] = json!({ "speaker_sensitivity": sens });
    }
    let terms = s_terms(s, "keyterms");
    if !terms.is_empty() {
        tc["additional_vocab"] = Value::Array(terms.into_iter().map(|t| json!({ "content": t })).collect());
    }
    let loc = s_str(s, "output_locale", "");
    if !loc.is_empty() && s_str(s, "language", "en") == "en" {
        tc["output_locale"] = json!(loc);
    }
    if s_bool(s, "remove_disfluencies", true) && s_str(s, "language", "en") == "en" {
        tc["transcript_filtering_config"] = json!({ "remove_disfluencies": true });
    }
    json!({ "type": "transcription", "transcription_config": tc })
}

pub async fn transcribe(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    let base = host(s);
    let http = client();
    let len = audio.len() as u64;
    let part = reqwest::multipart::Part::stream_with_length(progress_body(audio, rep), len)
        .file_name(if file_name.is_empty() { "audio".to_string() } else { file_name.to_string() });
    let form = reqwest::multipart::Form::new()
        .text("config", config(s).to_string())
        .part("data_file", part);

    let resp = http.post(format!("{base}/jobs")).bearer_auth(key).multipart(form).send().await.map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        return Err(api_err(NAME, resp).await);
    }
    let created: Value = resp.json().await.map_err(|e| e.to_string())?;
    let id = created["id"].as_str().ok_or("Speechmatics didn't return a job id")?.to_string();

    let poll = async {
        loop {
            tokio::time::sleep(Duration::from_secs(3)).await;
            let r = http.get(format!("{base}/jobs/{id}")).bearer_auth(key).send().await.map_err(|e| net_err(NAME, e))?;
            if !r.status().is_success() {
                return Err(api_err(NAME, r).await);
            }
            let j: Value = r.json().await.map_err(|e| e.to_string())?;
            match j["job"]["status"].as_str().unwrap_or("") {
                "done" => return Ok(()),
                "rejected" => {
                    let why = j["job"]["errors"].to_string();
                    return Err(format!("Speechmatics rejected the job: {why}"));
                }
                "deleted" | "expired" => return Err("The Speechmatics job was deleted or expired.".into()),
                _ => continue,
            }
        }
    };
    rep.tick_while("Transcribing", poll).await?;

    let r = http
        .get(format!("{base}/jobs/{id}/transcript"))
        .query(&[("format", "json-v2")])
        .bearer_auth(key)
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if !r.status().is_success() {
        return Err(api_err(NAME, r).await);
    }
    let j: Value = r.json().await.map_err(|e| e.to_string())?;
    Ok(parse(&j, s))
}

fn speaker(label: Option<&str>) -> Option<String> {
    let l = label?;
    let n = l.trim_start_matches('S');
    if n.chars().all(|c| c.is_ascii_digit()) && !n.is_empty() { Some(n.to_string()) } else { None }
}

fn parse(j: &Value, s: &Settings) -> RawResult {
    let diarize = s_bool(s, "diarize", true);
    let mut words: Vec<Word> = vec![];
    let mut pending_prefix = String::new();
    for r in j["results"].as_array().into_iter().flatten() {
        let alt = &r["alternatives"][0];
        let content = alt["content"].as_str().unwrap_or("");
        match r["type"].as_str().unwrap_or("word") {
            "punctuation" => {
                let attaches = r["attaches_to"].as_str().unwrap_or("previous");
                if attaches == "next" {
                    pending_prefix.push_str(content);
                } else if let Some(last) = words.last_mut() {
                    last.text.push_str(content);
                }
            }
            _ => {
                let text = format!("{pending_prefix}{content}");
                pending_prefix.clear();
                words.push(Word {
                    text,
                    start: r["start_time"].as_f64().unwrap_or(0.0),
                    end: r["end_time"].as_f64().unwrap_or(0.0),
                    confidence: alt["confidence"].as_f64(),
                    speaker: if diarize { speaker(alt["speaker"].as_str()) } else { None },
                });
            }
        }
    }
    let segments = group_words(&words);
    let last_end = words.last().map(|w| w.end).unwrap_or(0.0);
    let lang = j["metadata"]["language_identification"]["results"][0]["alternatives"][0]["language"]
        .as_str()
        .map(String::from)
        .or_else(|| j["metadata"]["transcription_config"]["language"].as_str().map(String::from));
    RawResult {
        model: s_str(s, "operating_point", "enhanced"),
        duration: j["job"]["duration"].as_f64().unwrap_or(0.0).max(last_end),
        language: lang.filter(|l| l != "auto"),
        confidence: avg_conf(&words),
        plain: None,
        segments,
        words,
    }
}
