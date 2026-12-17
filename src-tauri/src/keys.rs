//! API keys live in the macOS Keychain. They are read here, in Rust, and are
//! never sent to the web view — the UI only ever sees a masked hint.

use serde::Serialize;

const SERVICE: &str = "com.hearsay.desktop";
/// Where keys lived when the app was called Transcriber.
const LEGACY_SERVICE: &str = "com.transcriber.desktop";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub saved: bool,
    /// "keychain" | "env" | null
    pub source: Option<String>,
    pub hint: Option<String>,
}

fn mask(key: &str) -> String {
    // A pasted service-account file: show which account, not the secret.
    if key.trim_start().starts_with('{') {
        let email = serde_json::from_str::<serde_json::Value>(key)
            .ok()
            .and_then(|j| j["client_email"].as_str().map(String::from));
        return email.map(|e| format!("Service account · {}", e.split('@').next().unwrap_or(&e))).unwrap_or_else(|| "Service account".into());
    }
    let tail: String = key.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    format!("••••••••{tail}")
}

#[cfg(target_os = "macos")]
fn keychain_read(service: &str, provider: &str) -> Option<String> {
    security_framework::passwords::get_generic_password(service, provider)
        .ok()
        .and_then(|b| String::from_utf8(b).ok())
        .filter(|k| !k.trim().is_empty())
}

/// Reads the key, first moving it over from the old app name if needed.
#[cfg(target_os = "macos")]
fn keychain_get(provider: &str) -> Option<String> {
    if let Some(k) = keychain_read(SERVICE, provider) {
        return Some(k);
    }
    let old = keychain_read(LEGACY_SERVICE, provider)?;
    if keychain_set(provider, &old).is_ok() {
        let _ = security_framework::passwords::delete_generic_password(LEGACY_SERVICE, provider);
    }
    Some(old)
}

#[cfg(target_os = "macos")]
fn keychain_set(provider: &str, key: &str) -> Result<(), String> {
    security_framework::passwords::set_generic_password(SERVICE, provider, key.as_bytes())
        .map_err(|e| format!("Couldn't save to Keychain: {e}"))
}

#[cfg(target_os = "macos")]
fn keychain_delete(provider: &str) -> Result<(), String> {
    match security_framework::passwords::delete_generic_password(SERVICE, provider) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == -25300 => Ok(()), // errSecItemNotFound
        Err(e) => Err(format!("Couldn't remove from Keychain: {e}")),
    }
}

#[cfg(not(target_os = "macos"))]
fn keychain_get(_: &str) -> Option<String> { None }
#[cfg(not(target_os = "macos"))]
fn keychain_set(_: &str, _: &str) -> Result<(), String> { Err("Keychain is only available on macOS".into()) }
#[cfg(not(target_os = "macos"))]
fn keychain_delete(_: &str) -> Result<(), String> { Ok(()) }

fn env_get(env_var: &str) -> Option<String> {
    if env_var.is_empty() {
        return None;
    }
    std::env::var(env_var).ok().filter(|k| !k.trim().is_empty())
}

/// Keychain first, then the environment variable (handy when launched from a shell).
pub fn get(provider: &str, env_var: &str) -> Option<String> {
    keychain_get(provider).or_else(|| env_get(env_var)).map(|k| k.trim().to_string())
}

pub fn status(provider: &str, env_var: &str) -> KeyStatus {
    if let Some(k) = keychain_get(provider) {
        return KeyStatus { saved: true, source: Some("keychain".into()), hint: Some(mask(&k)) };
    }
    if let Some(k) = env_get(env_var) {
        return KeyStatus { saved: true, source: Some("env".into()), hint: Some(mask(&k)) };
    }
    KeyStatus { saved: false, source: None, hint: None }
}

pub fn save(provider: &str, key: &str) -> Result<(), String> {
    let key = key.trim();
    if key.len() < 8 {
        return Err("That key looks too short.".into());
    }
    if key.starts_with('{') {
        crate::providers::google::validate_service_account(key)?;
    }
    keychain_set(provider, key)
}

/// Save a key from a file (Google service-account JSON). The file's contents
/// go straight to the Keychain; the web view never sees them.
pub fn save_file(provider: &str, path: &str) -> Result<(), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("Couldn't open that file: {e}"))?;
    if meta.len() > 64 * 1024 {
        return Err("That file is too large to be a key file.".into());
    }
    let text = std::fs::read_to_string(path).map_err(|e| format!("Couldn't read that file: {e}"))?;
    save(provider, &text)
}

/// Copy a key found in the environment into the Keychain.
pub fn import_env(provider: &str, env_var: &str) -> Result<(), String> {
    let key = env_get(env_var).ok_or("No key found in the environment.")?;
    keychain_set(provider, key.trim())
}

pub fn delete(provider: &str) -> Result<(), String> {
    keychain_delete(provider)
}
