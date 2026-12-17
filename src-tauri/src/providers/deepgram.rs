//! Deepgram — one request: POST the audio, the transcript comes back.

use super::*;
use serde_json::{json, Value};

const API: &str = "https://api.deepgram.com/v1";
const NAME: &str = "Deepgram";

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "deepgram".into(),
        name: NAME.into(),
        tagline: "Fastest results, great English accuracy".into(),
        monogram: "Dg".into(),
        color: "#13EF93".into(),
        available: true,
        key_url: "https://console.deepgram.com/".into(),
        env_var: "DEEPGRAM_API_KEY".into(),
        flow: "Sends the file and waits for the answer".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Spoken language. Auto-detect picks one language for the whole file.".into(),
                kind: Kind::Select,
                group: "common".into(),
                options: vec![
                    opt("en-AU", "English (Australia)"),
                    opt("en-US", "English (US)"),
                    opt("en-GB", "English (UK)"),
                    opt("en-IN", "English (India)"),
                    opt("en", "English (any accent)"),
                    opt("hi", "Hindi"),
                    opt("es", "Spanish"),
                    opt("fr", "French"),
                    opt("de", "German"),
                    opt_hint("multi", "Multilingual", "Code-switching, Nova-3 only"),
                    opt("auto", "Auto-detect"),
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
                help: "Names, places or acronyms to get right. Nova-3 only.".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "model".into(),
                label: "Model".into(),
                help: "Nova-3 is the most accurate and supports custom words.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint("nova-3", "Nova-3", "Best accuracy"),
                    opt("nova-2", "Nova-2"),
                    opt("enhanced", "Enhanced"),
                    opt("base", "Base"),
                    opt_hint("whisper", "Whisper (hosted)", "No speaker labels"),
                ],
                default: json!("nova-3"),
            },
            SettingDef {
                key: "smart_format".into(),
                label: "Smart formatting".into(),
                help: "Punctuation, dates, numbers and currency.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(true),
            },
            SettingDef {
                key: "filler_words".into(),
                label: "Keep filler words".into(),
                help: "Include “um” and “uh”.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(false),
            },
            SettingDef {
                key: "profanity_filter".into(),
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

pub async fn check_key(key: &str) -> Result<(), String> {
    let resp = client()
        .get(format!("{API}/projects"))
        .header("Authorization", format!("Token {key}"))
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if resp.status().is_success() { Ok(()) } else { Err(api_err(NAME, resp).await) }
}

fn query(s: &Settings) -> Vec<(String, String)> {
    let model = s_str(s, "model", "nova-3");
    let mut q: Vec<(String, String)> = vec![
        ("model".into(), model.clone()),
        ("diarize".into(), s_bool(s, "diarize", true).to_string()),
        ("smart_format".into(), s_bool(s, "smart_format", true).to_string()),
        ("punctuate".into(), "true".into()),
        ("utterances".into(), "true".into()),
        ("paragraphs".into(), "true".into()),
    ];
    match s_str(s, "language", "en-AU").as_str() {
        "auto" => q.push(("detect_language".into(), "true".into())),
        l => q.push(("language".into(), l.into())),
    }
    if s_bool(s, "filler_words", false) {
        q.push(("filler_words".into(), "true".into()));
    }
    if s_bool(s, "profanity_filter", false) {
        q.push(("profanity_filter".into(), "true".into()));
    }
    if model.starts_with("nova-3") {
        for t in s_terms(s, "keyterms") {
            q.push(("keyterm".into(), t));
        }
    }
    q
}

fn spk(v: &Value) -> Option<String> {
    v.get("speaker").and_then(|x| x.as_u64()).map(|n| (n + 1).to_string())
}

pub async fn transcribe(key: &str, audio: Bytes, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    let body = progress_body(audio, rep);
    let send = client()
        .post(format!("{API}/listen"))
        .query(&query(s))
        .header("Authorization", format!("Token {key}"))
        .header("Content-Type", "application/octet-stream")
        .body(body)
        .send();
    // The upload streams first; once it's done Deepgram transcribes and answers.
    let resp = rep.tick_while("Transcribing", send).await.map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        return Err(api_err(NAME, resp).await);
    }
    let j: Value = rep
        .tick_while("Transcribing", resp.json())
        .await
        .map_err(|e| format!("Unexpected answer from Deepgram: {e}"))?;
    parse(&j, s)
}

fn parse(j: &Value, s: &Settings) -> Result<RawResult, String> {
    let ch = &j["results"]["channels"][0];
    let alt = &ch["alternatives"][0];
    let words: Vec<Word> = alt["words"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|w| Word {
                    text: w["punctuated_word"].as_str().or(w["word"].as_str()).unwrap_or("").to_string(),
                    start: w["start"].as_f64().unwrap_or(0.0),
                    end: w["end"].as_f64().unwrap_or(0.0),
                    confidence: w["confidence"].as_f64(),
                    speaker: spk(w),
                })
                .collect()
        })
        .unwrap_or_default();

    let mut segments: Vec<Segment> = j["results"]["utterances"]
        .as_array()
        .map(|a| {
            a.iter()
                .map(|u| Segment {
                    start: u["start"].as_f64().unwrap_or(0.0),
                    end: u["end"].as_f64().unwrap_or(0.0),
                    speaker: if s_bool(s, "diarize", true) { spk(u) } else { None },
                    text: u["transcript"].as_str().unwrap_or("").trim().to_string(),
                    confidence: u["confidence"].as_f64(),
                })
                .filter(|s| !s.text.is_empty())
                .collect()
        })
        .unwrap_or_default();
    if segments.is_empty() {
        segments = group_words(&words);
    }

    // Deepgram's paragraph breaks are good, but its flattened text prefixes
    // "Speaker 0:" — rebuild from sentences so all providers look the same.
    let paras: Vec<String> = alt["paragraphs"]["paragraphs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|p| {
            p["sentences"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s["text"].as_str())
                .collect::<Vec<_>>()
                .join(" ")
        })
        .filter(|p| !p.trim().is_empty())
        .collect();
    let plain = if paras.is_empty() { Some(plain_from_segments(&segments)) } else { Some(paras.join("\n\n")) };

    Ok(RawResult {
        model: s_str(s, "model", "nova-3"),
        duration: j["metadata"]["duration"].as_f64().unwrap_or(0.0),
        language: ch["detected_language"].as_str().map(String::from).or_else(|| {
            let l = s_str(s, "language", "en-AU");
            (l != "auto").then_some(l)
        }),
        confidence: alt["confidence"].as_f64(),
        segments,
        words,
        plain,
    })
}
