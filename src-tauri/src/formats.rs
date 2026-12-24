//! Export formats — written once, work for every provider.

use crate::edit::label;
use crate::model::{Transcript, Word};

pub fn ts(seconds: f64, ms: bool, comma: bool) -> String {
    let total = (seconds.max(0.0) * 1000.0).round() as u64;
    let (h, rem) = (total / 3_600_000, total % 3_600_000);
    let (m, rem) = (rem / 60_000, rem % 60_000);
    let (s, msec) = (rem / 1000, rem % 1000);
    if ms {
        let sep = if comma { ',' } else { '.' };
        format!("{h:02}:{m:02}:{s:02}{sep}{msec:03}")
    } else {
        format!("{h}:{m:02}:{s:02}")
    }
}

fn who(t: &Transcript, sp: &Option<String>) -> String {
    sp.as_ref().map(|s| label(&t.names, s)).unwrap_or_default()
}

pub fn timestamped(t: &Transcript) -> String {
    t.segments
        .iter()
        .map(|s| {
            let w = who(t, &s.speaker);
            let w = if w.is_empty() { String::new() } else { format!("[{w}] ") };
            format!("[{} – {}] {w}{}", ts(s.start, false, false), ts(s.end, false, false), s.text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}

struct Cue {
    start: f64,
    end: f64,
    speaker: Option<String>,
    text: String,
}

/// Subtitle-sized cues (≤ ~6 s, ≤ 84 chars, split on speaker change) from
/// word timings; falls back to whole segments when words are missing.
fn cues(t: &Transcript) -> Vec<Cue> {
    if t.words.is_empty() {
        return t
            .segments
            .iter()
            .map(|s| Cue { start: s.start, end: s.end, speaker: s.speaker.clone(), text: s.text.clone() })
            .collect();
    }
    let mut out = vec![];
    let mut cur: Vec<&Word> = vec![];
    let push = |cur: &mut Vec<&Word>, out: &mut Vec<Cue>| {
        if cur.is_empty() {
            return;
        }
        out.push(Cue {
            start: cur[0].start,
            end: cur[cur.len() - 1].end,
            speaker: cur[0].speaker.clone(),
            text: cur.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "),
        });
        cur.clear();
    };
    for w in &t.words {
        if let Some(last) = cur.last() {
            let len: usize = cur.iter().map(|w| w.text.len() + 1).sum();
            let ends = last.text.ends_with(['.', '?', '!']);
            if w.speaker != last.speaker || w.end - cur[0].start > 6.0 || len + w.text.len() > 84 || (ends && len > 30) || w.start - last.end > 1.2 {
                push(&mut cur, &mut out);
            }
        }
        cur.push(w);
    }
    push(&mut cur, &mut out);
    out
}

/// Break a cue into at most two balanced lines.
fn wrap(text: &str) -> String {
    if text.len() <= 42 {
        return text.to_string();
    }
    let mid = text.len() / 2;
    let split = text
        .match_indices(' ')
        .map(|(i, _)| i)
        .min_by_key(|i| (*i as i64 - mid as i64).abs());
    match split {
        Some(i) => format!("{}\n{}", &text[..i], &text[i + 1..]),
        None => text.to_string(),
    }
}

pub fn srt(t: &Transcript) -> String {
    cues(t)
        .iter()
        .enumerate()
        .map(|(i, c)| format!("{}\n{} --> {}\n{}\n", i + 1, ts(c.start, true, true), ts(c.end, true, true), wrap(&c.text)))
        .collect::<Vec<_>>()
        .join("\n")
}

pub fn vtt(t: &Transcript) -> String {
    let mut out = String::from("WEBVTT\n");
    for c in cues(t) {
        let text = match &c.speaker {
            Some(s) => {
                let name = label(&t.names, s).replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;");
                format!("<v {name}>{}", wrap(&c.text))
            }
            None => wrap(&c.text),
        };
        out.push_str(&format!("\n{} --> {}\n{}\n", ts(c.start, true, false), ts(c.end, true, false), text));
    }
    out
}

pub fn plain_with_speakers(t: &Transcript) -> String {
    let mut out = String::new();
    let mut last: Option<String> = None;
    for s in &t.segments {
        // By name, so a person the provider split in two reads as one.
        let w = who(t, &s.speaker);
        if last.as_ref() != Some(&w) {
            if !out.is_empty() {
                out.push_str("\n\n");
            }
            if !w.is_empty() {
                out.push_str(&format!("{w}: "));
            }
        } else {
            out.push(' ');
        }
        out.push_str(s.text.trim());
        last = Some(w);
    }
    out
}

pub fn render(t: &Transcript, format: &str) -> Result<(String, &'static str), String> {
    Ok(match format {
        "txt" => (t.plain.clone(), "txt"),
        "speakers" => (plain_with_speakers(t), "txt"),
        "timestamped" => (timestamped(t), "txt"),
        "srt" => (srt(t), "srt"),
        "vtt" => (vtt(t), "vtt"),
        "json" => (serde_json::to_string_pretty(t).map_err(|e| e.to_string())?, "json"),
        other => return Err(format!("Unknown export format {other}")),
    })
}
