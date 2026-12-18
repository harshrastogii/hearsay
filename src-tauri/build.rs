fn main() {
    remove_appledouble_files("capabilities");
    tauri_build::build()
}

/// On exFAT and network drives macOS writes `._name` sidecar files next to
/// every file it touches. Tauri reads every file in `capabilities/` and stops
/// at these binary sidecars, so clear them before it looks.
fn remove_appledouble_files(dir: &str) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().starts_with("._") {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}
