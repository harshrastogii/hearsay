//! ElevenLabs Scribe — one request: POST the file, the transcript comes back.

use super::*;
use serde_json::{json, Value};

const API: &str = "https://api.elevenlabs.io/v1";
const NAME: &str = "ElevenLabs";

pub fn info() -> ProviderInfo {
    ProviderInfo {
        id: "elevenlabs".into(),
        name: "ElevenLabs Scribe".into(),
        tagline: "Speaker labels and audio events like (laughter)".into(),
        monogram: "11".into(),
        color: "#111111".into(),
        available: true,
        key_url: "https://elevenlabs.io/app/settings/api-keys".into(),
        env_var: "ELEVENLABS_API_KEY".into(),
        flow: "Sends the file and waits for the answer".into(),
        settings: vec![
            SettingDef {
                key: "language".into(),
                label: "Language".into(),
                help: "Spoken language. Auto-detect identifies it from the audio.".into(),
                kind: Kind::Select,
                group: "common".into(),
                options: vec![
                    opt("auto", "Auto-detect"),
                    opt("en", "English"),
                    opt("hi", "Hindi"),
                    opt("es", "Spanish"),
                    opt("fr", "French"),
                    opt("de", "German"),
                    opt("it", "Italian"),
                    opt("pt", "Portuguese"),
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
                help: "Up to 5 words each. Adds about 25% to the cost.".into(),
                kind: Kind::Terms,
                group: "common".into(),
                options: vec![],
                default: json!([]),
            },
            SettingDef {
                key: "model_id".into(),
                label: "Model".into(),
                help: "Scribe v3 is the newest.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt_hint("scribe_v3", "Scribe v3", "Newest"), opt("scribe_v2", "Scribe v2")],
                default: json!("scribe_v3"),
            },
            SettingDef {
                key: "num_speakers".into(),
                label: "Number of speakers".into(),
                help: "Tell it how many people speak, if you know.".into(),
                kind: Kind::Select,
                group: "provider".into(),
                options: vec![opt("auto", "Work it out"), opt("2", "2"), opt("3", "3"), opt("4", "4"), opt("5", "5"), opt("6", "6")],
                default: json!("auto"),
            },
            SettingDef {
                key: "tag_audio_events".into(),
                label: "Tag sounds".into(),
                help: "Mark (laughter), (applause) and similar in the text.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(false),
            },
            SettingDef {
                key: "no_verbatim".into(),
                label: "Clean up speech".into(),
                help: "Remove filler words and false starts.".into(),
                kind: Kind::Toggle,
                group: "provider".into(),
                options: vec![],
                default: json!(true),
            },
        ],
    }
}

pub async fn check_key(key: &str) -> Result<(), String> {
    let resp = client()
        .get(format!("{API}/models"))
        .header("xi-api-key", key)
        .send()
        .await
        .map_err(|e| net_err(NAME, e))?;
    if resp.status().is_success() { Ok(()) } else { Err(api_err(NAME, resp).await) }
}

pub async fn transcribe(key: &str, audio: Bytes, file_name: &str, s: &Settings, rep: &Reporter) -> Result<RawResult, String> {
    let len = audio.len() as u64;
    let part = reqwest::multipart::Part::stream_with_length(progress_body(audio, rep), len)
        .file_name(if file_name.is_empty() { "audio".to_string() } else { file_name.to_string() });
    let diarize = s_bool(s, "diarize", true);
    let mut form = reqwest::multipart::Form::new()
        .text("model_id", s_str(s, "model_id", "scribe_v3"))
        .text("diarize", diarize.to_string())
        .text("tag_audio_events", s_bool(s, "tag_audio_events", false).to_string())
        .text("timestamps_granularity", "word")
        .text("no_verbatim", s_bool(s, "no_verbatim", true).to_string())
        .part("file", part);
    let lang = s_str(s, "language", "en");
    if lang != "auto" {
        form = form.text("language_code", lang);
    }
    if diarize {
        if let Ok(n) = s_str(s, "num_speakers", "auto").parse::<u32>() {
            form = form.text("num_speakers", n.to_string());
        }
    }
    for t in s_terms(s, "keyterms") {
        form = form.text("keyterms", t);
    }

    let send = client().post(format!("{API}/speech-to-text")).header("xi-api-key", key).multipart(form).send();
    let resp = rep.tick_while("Transcribing", send).await.map_err(|e| net_err(NAME, e))?;
    if !resp.status().is_success() {
        return Err(api_err(NAME, resp).await);
    }
    let j: Value = rep.tick_while("Transcribing", resp.json()).await.map_err(|e| format!("Unexpected answer from ElevenLabs: {e}"))?;
    Ok(parse(&j, s))
}

fn speaker(v: &Value) -> Option<String> {
    let l = v.as_str()?;
    let n = l.rsplit('_').next()?.parse::<u32>().ok()?;
    Some((n + 1).to_string())
}

fn parse(j: &Value, s: &Settings) -> RawResult {
    let diarize = s_bool(s, "diarize", true);
    let words: Vec<Word> = j["words"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|w| w["type"].as_str() != Some("spacing"))
        .map(|w| Word {
            text: w["text"].as_str().unwrap_or("").trim().to_string(),
            start: w["start"].as_f64().unwrap_or(0.0),
            end: w["end"].as_f64().unwrap_or(0.0),
            confidence: w["logprob"].as_f64().map(|lp| lp.exp().clamp(0.0, 1.0)),
            speaker: if diarize { speaker(&w["speaker_id"]) } else { None },
        })
        .filter(|w| !w.text.is_empty())
        .collect();
    let segments = group_words(&words);
    let last_end = words.last().map(|w| w.end).unwrap_or(0.0);
    RawResult {
        model: s_str(s, "model_id", "scribe_v3"),
        duration: j["audio_duration_secs"].as_f64().unwrap_or(0.0).max(last_end),
        language: j["language_code"].as_str().map(String::from),
        confidence: avg_conf(&words),
        plain: None,
        segments,
        words,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_speakers_and_skips_spacing() {
        let j = json!({
            "language_code": "eng", "audio_duration_secs": 3.0,
            "words": [
                {"text": "Hi", "type": "word", "start": 0.0, "end": 0.3, "speaker_id": "speaker_0", "logprob": 0.0},
                {"text": " ", "type": "spacing", "start": 0.3, "end": 0.4, "speaker_id": "speaker_0"},
                {"text": "(laughter)", "type": "audio_event", "start": 0.4, "end": 1.0, "speaker_id": "speaker_1", "logprob": -0.5}
            ]
        });
        let r = parse(&j, &Settings::new());
        assert_eq!(r.words.len(), 2);
        assert_eq!(r.words[0].speaker.as_deref(), Some("1"));
        assert_eq!(r.words[1].speaker.as_deref(), Some("2"));
        assert_eq!(r.segments.len(), 2);
    }
}
