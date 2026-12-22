//! The app was called Hearsay up to version 0.1. Its folders are named after
//! the app's identifier, so the first launch under the new name moves them
//! across: transcripts, plus the web view's storage (presets, settings and
//! check results). API keys move separately, in `keys.rs`.

use std::path::{Path, PathBuf};

const ID: &str = "com.saymoth.desktop";
const OLD_ID: &str = "com.hearsay.desktop";

/// Folders that hold a per-app folder named after the identifier.
fn roots() -> Vec<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(target_os = "macos") {
        var("HOME").map(|h| vec![h.join("Library/Application Support"), h.join("Library/WebKit")]).unwrap_or_default()
    } else if cfg!(target_os = "windows") {
        [var("APPDATA"), var("LOCALAPPDATA")].into_iter().flatten().collect()
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))).into_iter().collect()
    }
}

/// Moves `root/OLD_ID` to `root/ID`. Never touches a folder the new name
/// already uses, so it runs once and can't overwrite anything.
fn move_folder(root: &Path) {
    let (old, new) = (root.join(OLD_ID), root.join(ID));
    if old.is_dir() && !new.exists() {
        if let Err(e) = std::fs::rename(&old, &new) {
            eprintln!("Couldn't move {} to {}: {e}", old.display(), new.display());
        }
    }
}

/// Must run before the web view starts, because that creates the new folders.
pub fn run() {
    roots().iter().for_each(|r| move_folder(r));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("saymoth-migrate-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(OLD_ID).join("transcripts")).unwrap();
        std::fs::write(dir.join(OLD_ID).join("transcripts/a.json"), "old").unwrap();
        dir
    }

    #[test]
    fn moves_the_old_folder_once() {
        let r = root("move");
        move_folder(&r);
        move_folder(&r);
        assert_eq!(std::fs::read_to_string(r.join(ID).join("transcripts/a.json")).unwrap(), "old");
        assert!(!r.join(OLD_ID).exists());
        std::fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn never_overwrites_the_new_folder() {
        let r = root("keep");
        std::fs::create_dir_all(r.join(ID).join("transcripts")).unwrap();
        std::fs::write(r.join(ID).join("transcripts/a.json"), "new").unwrap();
        move_folder(&r);
        assert_eq!(std::fs::read_to_string(r.join(ID).join("transcripts/a.json")).unwrap(), "new");
        assert!(r.join(OLD_ID).join("transcripts/a.json").exists());
        std::fs::remove_dir_all(r).unwrap();
    }

    #[test]
    fn id_matches_the_app_config() {
        let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
        assert_eq!(conf["identifier"], ID);
    }
}
