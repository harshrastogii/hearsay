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

/// macOS asks for the login password when an app reads a Keychain item that a
/// different app saved, and it sees every update of Saymoth as a different app.
/// So: all keys sit in one item (one question, not one per service), nothing is
/// read until a key is needed, and the interface explains before macOS asks.
/// Once read, the item is saved afresh, so this version owns it and macOS
/// stays quiet until the next update.
#[cfg(target_os = "macos")]
mod store {
    use super::LOCKED;
    use security_framework::item::{ItemClass, ItemSearchOptions, Limit, Reference, SearchResult};
    use security_framework::os::macos::keychain::SecKeychain;
    use security_framework::passwords as pw;
    use std::collections::BTreeMap;
    use std::sync::{Mutex, MutexGuard};

    pub type Keys = BTreeMap<String, String>;

    /// Whether macOS may show its password box.
    #[derive(Clone, Copy, PartialEq)]
    pub enum Ask {
        No,
        Yes,
    }

    /// Two places for the shared item: the new copy is saved in one before the
    /// old copy in the other is removed, so a crash can't lose the keys.
    const SLOTS: [&str; 2] = ["all-keys-1", "all-keys-2"];

    /// Turning the password box off counts for the whole app, so one at a time.
    static TURN: Mutex<()> = Mutex::new(());

    fn turn() -> MutexGuard<'static, ()> {
        TURN.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn quietly<T>(ask: Ask, f: impl FnOnce() -> T) -> T {
        let _quiet = (ask == Ask::No).then(SecKeychain::disable_user_interaction);
        f()
    }

    /// The accounts saved under this name, with their notes. macOS never asks
    /// anything for this, as it doesn't touch the keys themselves.
    pub(super) fn list(service: &str) -> Vec<(String, String)> {
        let found = ItemSearchOptions::new().class(ItemClass::generic_password()).service(service).load_attributes(true).limit(Limit::All).search();
        let text = |m: &mut std::collections::HashMap<String, String>, k: &str| m.remove(k).unwrap_or_default();
        found.unwrap_or_default().iter().filter_map(|r| r.simplify_dict()).map(|mut m| (text(&mut m, "acct"), text(&mut m, "icmt"))).collect()
    }

    fn read_item(service: &str, account: &str, ask: Ask) -> Result<Option<String>, String> {
        match quietly(ask, || pw::get_generic_password(service, account)) {
            Ok(b) => Ok(String::from_utf8(b).ok().filter(|k| !k.trim().is_empty())),
            Err(e) if e.code() == -25300 => Ok(None), // not there
            Err(_) if ask == Ask::No => Err(LOCKED.into()),
            Err(_) => Err("macOS didn't let Saymoth read your saved API key.".into()),
        }
    }

    /// Works on items an earlier version saved too. (`SecItemDelete` refuses
    /// those: "Invalid attempt to change the owner of this item".)
    fn remove(service: &str, account: &str) {
        let found = ItemSearchOptions::new().class(ItemClass::generic_password()).service(service).account(account).load_refs(true).search();
        for item in found.unwrap_or_default() {
            if let SearchResult::Ref(Reference::KeychainItem(item)) = item {
                quietly(Ask::No, || item.delete());
            }
        }
    }

    /// The newest shared item: its slot, its number, and the services in it.
    pub(super) fn newest(service: &str) -> Option<(&'static str, u64, Vec<String>)> {
        list(service)
            .into_iter()
            .filter_map(|(account, note)| {
                let slot = SLOTS.into_iter().find(|s| *s == account)?;
                let mut words = note.split_whitespace().map(String::from);
                let n = words.next()?.parse().ok()?;
                Some((slot, n, words.collect()))
            })
            .max_by_key(|(_, n, _)| *n)
    }

    fn read_all(service: &str, ask: Ask) -> Result<Keys, String> {
        let Some((slot, ..)) = newest(service) else { return Ok(Keys::new()) };
        let text = read_item(service, slot, ask)?.unwrap_or_default();
        serde_json::from_str(&text).map_err(|_| "Your saved API keys can't be read. Remove them and add them again.".into())
    }

    pub(super) fn write_all(service: &str, keys: &Keys) -> Result<(), String> {
        let old = newest(service);
        let slot = if old.as_ref().is_some_and(|o| o.0 == SLOTS[0]) { SLOTS[1] } else { SLOTS[0] };
        remove(service, slot); // left over from a crash, if there
        if !keys.is_empty() {
            let mut o = pw::PasswordOptions::new_generic_password(service, slot);
            o.set_label("Saymoth API keys");
            // Which services have a key, so that can be shown without reading any.
            let names = keys.keys().map(String::as_str).collect::<Vec<_>>().join(" ");
            o.set_comment(&format!("{} {names}", old.as_ref().map_or(0, |o| o.1) + 1));
            let text = serde_json::to_vec(keys).map_err(|e| e.to_string())?;
            pw::set_generic_password_options(&text, o).map_err(|e| format!("Couldn't save the key to Keychain: {e}"))?;
        }
        if let Some((slot, ..)) = old {
            remove(service, slot);
        }
        Ok(())
    }

    /// Which services have a key saved, without reading any key.
    pub fn saved(services: &[&str]) -> Vec<String> {
        let mut names = newest(services[0]).map(|n| n.2).unwrap_or_default();
        names.extend(services.iter().flat_map(|s| list(s)).map(|(a, _)| a).filter(|a| !SLOTS.contains(&a.as_str())));
        names
    }

    /// `services[0]` holds the shared item. Any of them may still have a key in
    /// an item of its own, from before 0.5; it's copied across when first used,
    /// and left where it was so going back to an older version still works.
    pub fn read(services: &[&str], provider: &str, ask: Ask) -> Result<Option<String>, String> {
        let _turn = turn();
        if newest(services[0]).is_some_and(|n| n.2.iter().any(|p| p == provider)) {
            let quiet = read_all(services[0], Ask::No);
            let keys = if quiet.is_err() && ask == Ask::Yes { read_all(services[0], ask)? } else { quiet.clone()? };
            if quiet.is_err() {
                let _ = write_all(services[0], &keys);
            }
            return Ok(keys.get(provider).cloned());
        }
        for s in services {
            if let Some(key) = read_item(s, provider, ask)? {
                if let Ok(mut keys) = read_all(services[0], ask) {
                    keys.insert(provider.into(), key.clone());
                    let _ = write_all(services[0], &keys);
                }
                return Ok(Some(key));
            }
        }
        Ok(None)
    }

    /// Save a key, or remove it with `None`. Also clears older copies, so a key
    /// that was replaced or removed can't come back.
    pub fn change(services: &[&str], provider: &str, key: Option<&str>) -> Result<(), String> {
        let _turn = turn();
        let mut keys = read_all(services[0], Ask::No)?;
        let had = match key {
            Some(k) => keys.insert(provider.into(), k.into()) != Some(k.into()),
            None => keys.remove(provider).is_some(),
        };
        if had {
            write_all(services[0], &keys)?;
        }
        services.iter().for_each(|s| remove(s, provider));
        let left = key.is_none() && saved(services).iter().any(|p| p == provider);
        if left { Err("Couldn't remove the key. You can delete it in the Keychain Access app.".into()) } else { Ok(()) }
    }

    /// Let macOS ask, if it needs to, for everything `provider` needs.
    pub fn unlock(services: &[&str], provider: &str) -> Result<(), String> {
        {
            let _turn = turn();
            if read_all(services[0], Ask::No).is_err() {
                let keys = read_all(services[0], Ask::Yes)?;
                let _ = write_all(services[0], &keys);
            }
        }
        read(services, provider, Ask::Yes).map(|_| ())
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

/// What `get` and the save commands answer when macOS would ask for the login
/// password first. The interface explains, calls `unlock`, and tries again.
pub const LOCKED: &str = "keychain-locked";

#[cfg(target_os = "macos")]
const SERVICES: [&str; 3] = [SERVICE, OLD_SERVICES[0], OLD_SERVICES[1]];

#[cfg(target_os = "macos")]
fn keychain_get(provider: &str) -> Result<Option<String>, String> {
    store::read(&SERVICES, provider, store::Ask::No)
}

#[cfg(target_os = "macos")]
fn keychain_set(provider: &str, key: &str) -> Result<(), String> {
    store::change(&SERVICES, provider, Some(key))
}

#[cfg(target_os = "macos")]
fn keychain_delete(provider: &str) -> Result<(), String> {
    store::change(&SERVICES, provider, None)
}

/// Let macOS show its password box, if it needs to.
#[cfg(target_os = "macos")]
pub fn unlock(provider: &str) -> Result<(), String> {
    store::unlock(&SERVICES, provider)
}

#[cfg(not(target_os = "macos"))]
pub fn unlock(_provider: &str) -> Result<(), String> {
    Ok(())
}

/// Reads the key, first moving it over from an earlier app name if needed.
/// The old copy is only removed once the new one is saved.
#[cfg(not(target_os = "macos"))]
fn keychain_get(provider: &str) -> Result<Option<String>, String> {
    if let Some(k) = store::read(SERVICE, provider) {
        return Ok(Some(k));
    }
    let Some((old, key)) = OLD_SERVICES.iter().find_map(|s| store::read(s, provider).map(|k| (*s, k))) else { return Ok(None) };
    if store::write(SERVICE, provider, &key).is_ok() {
        let _ = store::delete(old, provider);
    }
    Ok(Some(key))
}

#[cfg(not(target_os = "macos"))]
fn keychain_set(provider: &str, key: &str) -> Result<(), String> {
    store::write(SERVICE, provider, key)
}

/// Also clears copies under the old names, so a removed key can't come back.
#[cfg(not(target_os = "macos"))]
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
pub fn get(provider: &str, env_var: &str) -> Result<Option<String>, String> {
    Ok(keychain_get(provider)?.or_else(|| env_get(env_var)).map(|k| k.trim().to_string()))
}

/// Which providers have a key. On a Mac this reads no keys, so opening the app
/// never brings up the password box, and there's no hint to show until later.
pub fn statuses<'a>(providers: impl Iterator<Item = (&'a str, &'a str)>) -> Vec<KeyStatus> {
    #[cfg(target_os = "macos")]
    let saved = store::saved(&SERVICES);
    providers
        .map(|(provider, env_var)| {
            #[cfg(target_os = "macos")]
            let found = saved.iter().any(|p| p == provider).then_some(None);
            #[cfg(not(target_os = "macos"))]
            let found = keychain_get(provider).ok().flatten().map(|k| Some(mask(&k)));
            if let Some(hint) = found {
                return KeyStatus { saved: true, source: Some("keychain".into()), hint };
            }
            match env_get(env_var) {
                Some(k) => KeyStatus { saved: true, source: Some("env".into()), hint: Some(mask(&k)) },
                None => KeyStatus { saved: false, source: None, hint: None },
            }
        })
        .collect()
}

/// After a change: the same, with the hint where it can be read without asking.
pub fn status(provider: &str, env_var: &str) -> KeyStatus {
    match keychain_get(provider) {
        Ok(Some(k)) => KeyStatus { saved: true, source: Some("keychain".into()), hint: Some(mask(&k)) },
        _ => statuses(std::iter::once((provider, env_var))).remove(0),
    }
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
    // These use made-up services, never the app's own, and never let macOS show
    // a password box. macOS only: the build machines for the other systems may
    // have no key store running.
    #[cfg(target_os = "macos")]
    mod mac {
        use super::super::{store::*, LOCKED};
        use security_framework::passwords as pw;

        struct Names(Vec<String>);
        impl Names {
            fn new(test: &str) -> Self {
                Self(["now", "before"].iter().map(|n| format!("saymoth-test-{test}-{n}-{}", std::process::id())).collect())
            }
            fn all(&self) -> Vec<&str> {
                self.0.iter().map(String::as_str).collect()
            }
        }
        impl Drop for Names {
            fn drop(&mut self) {
                for s in &self.0 {
                    for a in ["all-keys-1", "all-keys-2", "one", "two"] {
                        let _ = std::process::Command::new("/usr/bin/security").args(["delete-generic-password", "-s", s, "-a", a]).output();
                    }
                }
            }
        }
        /// Saved by another program, so macOS would ask before letting us read it.
        fn by_someone_else(service: &str, account: &str, note: &str, text: &str) {
            let ok = std::process::Command::new("/usr/bin/security").args(["add-generic-password", "-s", service, "-a", account, "-j", note, "-w", text]).status().unwrap();
            assert!(ok.success());
        }

        #[test]
        fn keeps_all_keys_in_one_item() {
            let n = Names::new("one-item");
            let s = n.all();
            assert_eq!(read(&s, "one", Ask::No), Ok(None));
            change(&s, "one", Some("not-a-real-key-1")).unwrap();
            change(&s, "two", Some("not-a-real-key-2")).unwrap();
            change(&s, "two", Some("not-a-real-key-3")).unwrap();
            assert_eq!(read(&s, "one", Ask::No).unwrap().as_deref(), Some("not-a-real-key-1"));
            assert_eq!(read(&s, "two", Ask::No).unwrap().as_deref(), Some("not-a-real-key-3"));
            assert_eq!(saved(&s), ["one", "two"]);
            change(&s, "one", None).unwrap();
            assert_eq!(saved(&s), ["two"]);
            change(&s, "two", None).unwrap();
            assert_eq!(saved(&s), [""; 0]);
        }

        #[test]
        fn picks_up_keys_from_before() {
            let n = Names::new("before");
            let s = n.all();
            pw::set_generic_password(s[1], "one", b"not-a-real-key").unwrap();
            pw::set_generic_password(s[0], "two", b"not-a-real-key-2").unwrap();
            assert_eq!(saved(&s).len(), 2);
            assert_eq!(read(&s, "one", Ask::No).unwrap().as_deref(), Some("not-a-real-key"));
            assert_eq!(read(&s, "two", Ask::No).unwrap().as_deref(), Some("not-a-real-key-2"));
            // Still there for an older version of the app, until it's changed.
            assert!(pw::get_generic_password(s[1], "one").is_ok());
            change(&s, "one", None).unwrap();
            assert!(pw::get_generic_password(s[1], "one").is_err());
            assert_eq!(read(&s, "one", Ask::No), Ok(None));
        }

        #[test]
        fn says_so_when_macos_would_ask() {
            let n = Names::new("asks");
            let s = n.all();
            by_someone_else(s[0], "all-keys-2", "7 one", r#"{"one":"not-a-real-key"}"#);
            // Shown as saved without being read, and nothing is lost by trying.
            assert_eq!(saved(&s), ["one"]);
            assert_eq!(read(&s, "one", Ask::No), Err(LOCKED.into()));
            assert_eq!(change(&s, "two", Some("not-a-real-key-2")), Err(LOCKED.into()));
            assert_eq!(change(&s, "one", None), Err(LOCKED.into()));
            assert_eq!(saved(&s), ["one"]);
            // What happens once the person has said yes: the item becomes ours.
            write_all(s[0], &Keys::from([("one".into(), "not-a-real-key".into())])).unwrap();
            assert_eq!(newest(s[0]).unwrap().1, 8);
            assert_eq!(list(s[0]).len(), 1);
            assert_eq!(read(&s, "one", Ask::No).unwrap().as_deref(), Some("not-a-real-key"));
        }

        #[test]
        fn an_old_key_that_would_ask() {
            let n = Names::new("old-asks");
            let s = n.all();
            by_someone_else(s[1], "one", "", "not-a-real-key");
            assert_eq!(saved(&s), ["one"]);
            assert_eq!(read(&s, "one", Ask::No), Err(LOCKED.into()));
            // Replacing it needs no question, and clears the old copy.
            change(&s, "one", Some("not-a-real-key-2")).unwrap();
            assert_eq!(read(&s, "one", Ask::No).unwrap().as_deref(), Some("not-a-real-key-2"));
            assert_eq!(saved(&s), ["one"]);
        }
    }
}
