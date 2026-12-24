//! Shared types: the provider-neutral transcript, settings schema and
//! progress events. Every provider adapter converts into these, so the UI,
//! cache and exports are written once.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap};

pub type Settings = HashMap<String, Value>;

/// One word with timing (seconds) and an optional normalised speaker ("1", "2", …).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub confidence: Option<f64>,
    pub speaker: Option<String>,
}

/// A run of speech by one speaker — what the UI shows as a transcript line.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub start: f64,
    pub end: f64,
    pub speaker: Option<String>,
    pub text: String,
    pub confidence: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    pub id: String,
    pub provider: String,
    pub provider_name: String,
    pub model: String,
    pub file_name: String,
    pub file_path: String,
    pub file_size: u64,
    pub created_at: String,
    pub duration: f64,
    pub language: Option<String>,
    pub confidence: Option<f64>,
    pub speakers: Vec<String>,
    pub segments: Vec<Segment>,
    pub words: Vec<Word>,
    pub plain: String,
    pub elapsed: f64,
    #[serde(default)]
    pub cached: bool,
    pub settings: Settings,
    /// Names people gave the speakers: "1" → "Priya".
    #[serde(default)]
    pub names: BTreeMap<String, String>,
    /// Someone has fixed this by hand, so it mustn't be written over.
    #[serde(default)]
    pub edited: bool,
}

/// What a provider adapter returns before the app adds file/cache metadata.
pub struct RawResult {
    pub model: String,
    pub duration: f64,
    pub language: Option<String>,
    pub confidence: Option<f64>,
    pub segments: Vec<Segment>,
    pub words: Vec<Word>,
    pub plain: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    pub provider: String,
    pub provider_name: String,
    pub model: String,
    pub file_name: String,
    pub file_path: String,
    pub created_at: String,
    pub duration: f64,
    pub speakers: usize,
    pub words: usize,
    pub confidence: Option<f64>,
    pub preview: String,
}

// ------------------------------------------------------------ settings schema

#[derive(Debug, Clone, Serialize)]
pub struct Opt {
    pub value: Value,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

pub fn opt(value: impl Into<Value>, label: &str) -> Opt {
    Opt { value: value.into(), label: label.into(), hint: None }
}

pub fn opt_hint(value: impl Into<Value>, label: &str, hint: &str) -> Opt {
    Opt { value: value.into(), label: label.into(), hint: Some(hint.into()) }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Select,
    Toggle,
    Terms,
}

/// One control in the settings panel. `group` is "common" for the controls
/// every provider shares (language, speakers, custom words) and "provider"
/// for the provider's own extras; "connection" settings (e.g. region) also
/// apply to the connection check.
#[derive(Debug, Clone, Serialize)]
pub struct SettingDef {
    pub key: String,
    pub label: String,
    pub help: String,
    pub kind: Kind,
    pub group: String,
    pub options: Vec<Opt>,
    pub default: Value,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderInfo {
    pub id: String,
    pub name: String,
    pub tagline: String,
    pub monogram: String,
    pub color: String,
    pub available: bool,
    pub key_url: String,
    pub env_var: String,
    pub flow: String,
    pub settings: Vec<SettingDef>,
}

// ------------------------------------------------------------------ progress

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// 0–100
    pub pct: f64,
    /// machine id of the current step
    pub stage: String,
    /// human label of the current step
    pub label: String,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub ok: bool,
    pub full: bool,
    pub heard: Option<String>,
    pub expected: String,
    pub match_pct: Option<f64>,
    pub latency_ms: u64,
    pub model: Option<String>,
    pub message: String,
}

// ----------------------------------------------------------------- helpers

pub fn s_str<'a>(s: &'a Settings, key: &str, default: &'a str) -> String {
    s.get(key).and_then(|v| v.as_str()).unwrap_or(default).to_string()
}

pub fn s_bool(s: &Settings, key: &str, default: bool) -> bool {
    s.get(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

pub fn s_terms(s: &Settings, key: &str) -> Vec<String> {
    match s.get(key) {
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str())
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect(),
        Some(Value::String(t)) => t
            .split([',', '\n'])
            .map(|t| t.trim().to_string())
            .filter(|t| !t.is_empty())
            .collect(),
        _ => vec![],
    }
}
