//! API keys live in the system's secure store: the Keychain on macOS,
//! Credential Manager on Windows, and the Secret Service keyring (GNOME
//! Keyring, KWallet) on Linux. They are read here, in Rust, and are never
//! sent to the web view — the UI only ever sees a masked hint.

use serde::Serialize;

const SERVICE: &str = "com.saymoth.desktop";
/// Where keys lived under the app's earlier names, newest first.
const OLD_SERVICES: [&str; 2] = ["com.hearsay.desktop", "com.transcriber.desktop"];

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
mod store {
    pub fn read(service: &str, provider: &str) -> Option<String> {
        security_framework::passwords::get_generic_password(service, provider)
            .ok()
            .and_then(|b| String::from_utf8(b).ok())
            .filter(|k| !k.trim().is_empty())
    }

    pub fn write(service: &str, provider: &str, key: &str) -> Result<(), String> {
        security_framework::passwords::set_generic_password(service, provider, key.as_bytes())
            .map_err(|e| format!("Couldn't save the key to Keychain: {e}"))
    }

    pub fn delete(service: &str, provider: &str) -> Result<(), String> {
        match security_framework::passwords::delete_generic_password(service, provider) {
            Ok(()) => Ok(()),
            Err(e) if e.code() == -25300 => Ok(()), // errSecItemNotFound
            Err(e) => Err(format!("Couldn't remove from Keychain: {e}")),
        }
    }
}

// Windows and Linux: the `keyring` crate. Windows Credential Manager caps an
// item at ~2.5 KB, so long keys (a Google service-account file) are split
// into numbered pieces and joined again on read.
#[cfg(not(target_os = "macos"))]
mod store {
    const PIECE: usize = 1000;
    const PIECES_TAG: &str = "saymoth-pieces:";
    const OLD_PIECES_TAG: &str = "hearsay-pieces:";

    fn entry(service: &str, account: &str) -> Result<keyring::Entry, String> {
        keyring::Entry::new(service, account).map_err(|e| format!("Couldn't open the system key store: {e}"))
    }

    fn read_item(service: &str, account: &str) -> Option<String> {
        entry(service, account).ok()?.get_password().ok()
    }

    fn piece_count(value: &str) -> Option<usize> {
        value.strip_prefix(PIECES_TAG).or_else(|| value.strip_prefix(OLD_PIECES_TAG))?.parse().ok()
    }

    pub fn read(service: &str, provider: &str) -> Option<String> {
        let first = read_item(service, provider)?;
        let key = match piece_count(&first) {
            None => first,
            Some(n) => (1..=n).map(|i| read_item(service, &format!("{provider}.{i}"))).collect::<Option<String>>()?,
        };
        Some(key).filter(|k| !k.trim().is_empty())
    }

    pub fn write(service: &str, provider: &str, key: &str) -> Result<(), String> {
        delete(service, provider)?;
        let save = |account: &str, value: &str| {
            entry(service, account)?.set_password(value).map_err(|e| format!("Couldn't save the key securely: {e}"))
        };
        let chars: Vec<char> = key.chars().collect();
        if chars.len() <= PIECE {
            return save(provider, key);
        }
        let pieces: Vec<String> = chars.chunks(PIECE).map(|c| c.iter().collect()).collect();
        for (i, p) in pieces.iter().enumerate() {
            save(&format!("{provider}.{}", i + 1), p)?;
        }
        save(provider, &format!("{PIECES_TAG}{}", pieces.len()))
    }

    pub fn delete(service: &str, provider: &str) -> Result<(), String> {
        let remove = |account: &str| match entry(service, account)?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(format!("Couldn't remove the key: {e}")),
        };
        if let Some(n) = read_item(service, provider).as_deref().and_then(piece_count) {
            for i in 1..=n {
                remove(&format!("{provider}.{i}"))?;
            }
        }
        remove(provider)
    }
}

/// Reads the key, first moving it over from an earlier app name if needed.
/// The old copy is only removed once the new one is saved.
fn read_or_move(service: &str, old_services: &[&str], provider: &str) -> Option<String> {
    if let Some(k) = store::read(service, provider) {
        return Some(k);
    }
    let (old, key) = old_services.iter().find_map(|s| store::read(s, provider).map(|k| (*s, k)))?;
    if store::write(service, provider, &key).is_ok() {
        let _ = store::delete(old, provider);
    }
    Some(key)
}

fn keychain_get(provider: &str) -> Option<String> {
    read_or_move(SERVICE, &OLD_SERVICES, provider)
}

fn keychain_set(provider: &str, key: &str) -> Result<(), String> {
    store::write(SERVICE, provider, key)
}

/// Also clears copies under the old names, so a removed key can't come back.
fn keychain_delete(provider: &str) -> Result<(), String> {
    store::delete(SERVICE, provider)?;
    OLD_SERVICES.iter().try_for_each(|s| store::delete(s, provider))
}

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

#[cfg(test)]
mod tests {
    use super::*;

    // Uses its own made-up services, never the app's. macOS only: the build
    // machines for the other systems may have no key store running.
    #[cfg(target_os = "macos")]
    #[test]
    fn moves_a_key_from_the_old_name() {
        let pid = std::process::id();
        let (new, old) = (format!("saymoth-test-new-{pid}"), format!("saymoth-test-old-{pid}"));
        store::write(&old, "demo", "not-a-real-key").unwrap();
        assert_eq!(read_or_move(&new, &[&old], "demo").as_deref(), Some("not-a-real-key"));
        assert_eq!(store::read(&new, "demo").as_deref(), Some("not-a-real-key"));
        assert_eq!(store::read(&old, "demo"), None);
        store::delete(&new, "demo").unwrap();
        assert_eq!(read_or_move(&new, &[&old], "demo"), None);
    }
}
