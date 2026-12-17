//! Azure AI Speech — fast transcription: one multipart request per file.
//! Long or very large files are converted to Opus and sent in parts.

use super::audio::{find_ffmpeg, opus_parts, part_reporter};
use super::*;
use serde_json::{json, Value};

const NAME: &str = "Azure";
const API_VERSION: &str = "2025-10-15";
const DIRECT_LIMIT: usize = 20 * 1024 * 1024;
const HARD_LIMIT: usize = 240 * 1024 * 1024;
const CHUNK_SECS: f64 = 6000.0; // 100 minutes, under the 2-hour cap

const REGIONS: [(&str, &str); 22] = [
    ("eastus", "East US"),
    ("eastus2", "East US 2"),
    ("westus", "West US"),
    ("westus2", "West US 2"),
    ("westus3", "West US 3"),
    ("northcentralus", "North Central US"),
    ("southcentralus", "South Central US"),
    ("canadacentral", "Canada Central"),
    ("brazilsouth", "Brazil South"),
    ("uksouth", "UK South"),
    ("northeurope", "North Europe"),
    ("westeurope", "West Europe"),
    ("francecentral", "France Central"),
    ("germanywestcentral", "Germany West Central"),
    ("italynorth", "Italy North"),
    ("swedencentral", "Sweden Central"),
    ("centralindia", "Central India"),
    ("southeastasia", "Southeast Asia"),
    ("australiaeast", "Australia East"),
    ("japaneast", "Japan East"),
    ("japanwest", "Japan West"),
    ("koreacentral", "Korea Central"),
];


pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "azure".into(),
        name: "Azure AI Speech".into(),
        tagline: "Microsoft's fast transcription, many languages".into(),
        monogram: "Az".into(),
        color: "#0A7CD6".into(),
        available: true,
        key_url: "https://portal.azure.com/#create/Microsoft.CognitiveServicesSpeechServices".into(),
        env_var: "AZURE_SPEECH_KEY".into(),
        flow: "Sends the file and waits for the answer".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Spoken language. Auto-detect identifies it from the audio.".into(),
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
                help: "Names, places or jargon to recognise (phrase list).".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "region".into(),
                label: "Region".into(),
                help: "Must match the region of your Speech resource in Azure.".into(),
                kind: Kind::Select,
                group: "connection".into(),
                options: REGIONS.iter().map(|&(v, l)| opt(v, l)).collect(),
                default: json!("eastus"),
            },
            SettingDef {
                key: "model".into(),
                label: "Model".into(),
                help: "Enhanced uses Azure's LLM speech model. It's only offered in some regions.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![
                    opt_hint("standard", "Standard", "Fast transcription"),
                    opt_hint("llm", "Enhanced (LLM)", "Higher accuracy"),
                ],
                default: json!("standard"),
            },
            SettingDef {
                key: "max_speakers".into(),
                label: "Most speakers".into(),
                help: "The most people who might speak.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("auto", "Work it out"), opt("2", "2"), opt("3", "3"), opt("4", "4"), opt("6", "6"), opt("8", "8"), opt("10", "10")],
                default: json!("auto"),
            },
            SettingDef {
                key: "profanity".into(),
                label: "Swear words".into(),
                help: "What to do with profanity.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("None", "Keep as said"), opt("Masked", "Mask with ***"), opt("Removed", "Remove")],
                default: json!("None"),
            },
        ],
    }
}

fn host(s: &Settings) -> String {
    format!("https://{}.api.cognitive.microsoft.com", s_str(s, "region", "eastus"))
}

pub async fn check_key(key: &str, s: &Settings) -> Result<(), String> {
    let resp = client()
        .post(format!("{}/sts/v1.0/issueToken", host(s)))
        .header("Ocp-Apim-Subscription-Key", key)
        .body(Vec::<u8>::new())
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    match resp.status().as_u16() {
        200..=299 => Ok(()),
        401 | 403 => Err(format!(
            "Azure rejected this key for region “{}”. Check the key, and that the region matches your Speech resource.",
            s_str(s, "region", "eastus")
        )),
        _ => Err(api_err(NAME, resp).await),
    }
}

fn definition(s: &Settings) -> Value {
    let lang = s_str(s, "language", "en-AU");
    let terms = s_terms(s, "keyterms");
    let llm = s_str(s, "model", "standard") == "llm";
    let mut d = json!({
        "locales": if lang == "auto" { json!([]) } else { json!([lang]) },
        "profanityFilterMode": s_str(s, "profanity", "None"),
    });
    if s_bool(s, "diarize", true) {
        let mut dz = json!({ "enabled": true });
        if let Ok(n) = s_str(s, "max_speakers", "auto").parse::<u32>() {
            dz["maxSpeakers"] = json!(n);
        }
        d["diarization"] = dz;
    }
    if llm {
        let mut em = json!({ "enabled": true, "task": "transcribe" });
        if !terms.is_empty() {
            em["prompt"] = json!([format!("Spell these terms exactly as written: {}.", terms.join(", "))]);
        }
        d["enhancedMode"] = em;
    } else if !terms.is_empty() {
        d["phraseList"] = json!({ "phrases": terms });
    }
    d
}

async fn request(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter, label: &str) -> Result<Value, String> {
    let len = audio.len() as u64;
    let part = reqwest::multipart::Part::stream_with_length(progress_body(audio, rep), len).file_name(file_name.to_string());
    let form = reqwest::multipart::Form::new().text("definition", definition(s).to_string()).part("audio", part);
    let send = client()
        .post(format!("{}/speechtotext/transcriptions:transcribe", host(s)))
        .query(&[("api-version", API_VERSION)])
        .header("Ocp-Apim-Subscription-Key", key)
        .multipart(form)
        .send();
    let resp = rep.tick_while(label, send).await.map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        return Err(api_err(NAME, resp).await);
    }
    rep.tick_while(label, resp.json::<Value>()).await.map_err(|e| format!("Unexpected answer from Azure: {e}"))
}

pub async fn transcribe(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    let name = if file_name.is_empty() { "audio.wav" } else { file_name };
    let convert = audio.len() > HARD_LIMIT || (audio.len() > DIRECT_LIMIT && find_ffmpeg().is_some());
    if !convert {
        let j = request(key, audio, name, s, rep, "Transcribing").await?;
        let mut m = Merge::default();
        m.add(&j, 0.0);
        return Ok(m.finish(s));
    }
    let why = format!("This file is {:.0} MB and Azure accepts up to 250 MB.", audio.len() as f64 / 1_048_576.0);
    let parts = opus_parts(audio, CHUNK_SECS, rep, &why).await?;
    let n = parts.len();
    let mut m = Merge::default();
    for (i, bytes) in parts.into_iter().enumerate() {
        let r = part_reporter(rep, i, n, 5.0 + CHUNK_SECS / 40.0);
        let label = if n > 1 { format!("Transcribing part {} of {n}", i + 1) } else { "Transcribing".into() };
        let j = request(key, bytes, "part.ogg", s, &r, &label).await?;
        m.add(&j, i as f64 * CHUNK_SECS);
    }
    Ok(m.finish(s))
}

#[derive(Default)]
struct Merge {
    phrases: Vec<(f64, f64, Option<i64>, String, Option<f64>, Vec<Word>)>,
    duration: f64,
    language: Option<String>,
}

impl Merge {
    fn add(&mut self, j: &Value, offset: f64) {
        let ms = |v: &Value| v.as_f64().unwrap_or(0.0) / 1000.0;
        for p in j["phrases"].as_array().into_iter().flatten() {
            let start = offset + ms(&p["offsetMilliseconds"]);
            let end = start + ms(&p["durationMilliseconds"]);
            let conf = p["confidence"].as_f64().filter(|c| *c > 0.0);
            let words = p["words"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|w| {
                    let ws = offset + ms(&w["offsetMilliseconds"]);
                    Word { text: w["text"].as_str().unwrap_or("").trim().to_string(), start: ws, end: ws + ms(&w["durationMilliseconds"]), confidence: conf, speaker: None }
                })
                .filter(|w| !w.text.is_empty())
                .collect();
            let text = p["text"].as_str().unwrap_or("").trim().to_string();
            if !text.is_empty() {
                self.phrases.push((start, end, p["speaker"].as_i64(), text, conf, words));
            }
            if self.language.is_none() {
                self.language = p["locale"].as_str().map(String::from);
            }
        }
        self.duration = self.duration.max(offset + ms(&j["durationMilliseconds"]));
    }

    fn finish(self, s: &Settings) -> RawResult {
        let diarize = s_bool(s, "diarize", true);
        // Azure doesn't promise where speaker numbering starts; show them from 1.
        let base = self.phrases.iter().filter_map(|p| p.2).min().unwrap_or(0);
        let label = |n: Option<i64>| if diarize { n.map(|n| (n - base + 1).to_string()) } else { None };
        let mut words = vec![];
        let mut segments = vec![];
        for (start, end, spk, text, conf, ws) in self.phrases {
            let sp = label(spk);
            words.extend(ws.into_iter().map(|mut w| {
                w.speaker = sp.clone();
                w
            }));
            segments.push(Segment { start, end, speaker: sp, text, confidence: conf });
        }
        let last_end = segments.last().map(|x| x.end).unwrap_or(0.0);
        RawResult {
            model: s_str(s, "model", "standard"),
            duration: self.duration.max(last_end),
            language: self.language,
            confidence: avg_conf(&words),
            plain: None,
            segments,
            words,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_phrases_and_numbers_speakers_from_one() {
        let j = json!({
            "durationMilliseconds": 4000,
            "phrases": [
                {"offsetMilliseconds": 0, "durationMilliseconds": 1500, "text": "Hello there.", "speaker": 0, "locale": "en-AU", "confidence": 0.9,
                 "words": [{"text": "Hello", "offsetMilliseconds": 0, "durationMilliseconds": 500}, {"text": "there.", "offsetMilliseconds": 600, "durationMilliseconds": 700}]},
                {"offsetMilliseconds": 2000, "durationMilliseconds": 1000, "text": "Hi.", "speaker": 1, "locale": "en-AU", "confidence": 0.8,
                 "words": [{"text": "Hi.", "offsetMilliseconds": 2000, "durationMilliseconds": 400}]}
            ]
        });
        let mut m = Merge::default();
        m.add(&j, 0.0);
        m.add(&j, 6000.0);
        let r = m.finish(&Settings::new());
        assert_eq!(r.segments.len(), 4);
        assert_eq!(r.segments[0].speaker.as_deref(), Some("1"));
        assert_eq!(r.segments[1].speaker.as_deref(), Some("2"));
        assert!((r.words[3].start - 6000.0).abs() < 1e-9);
        assert_eq!(r.language.as_deref(), Some("en-AU"));
        assert!((r.duration - 6004.0).abs() < 1e-9);
    }

    #[test]
    fn definition_uses_phrase_list_or_prompt() {
        let mut s = Settings::new();
        s.insert("keyterms".into(), json!(["Harsh", "Deepgram"]));
        assert_eq!(definition(&s)["phraseList"]["phrases"][1], "Deepgram");
        s.insert("model".into(), json!("llm"));
        s.insert("language".into(), json!("auto"));
        let d = definition(&s);
        assert!(d.get("phraseList").is_none());
        assert_eq!(d["enhancedMode"]["task"], "transcribe");
        assert_eq!(d["locales"], json!([]));
    }
}
