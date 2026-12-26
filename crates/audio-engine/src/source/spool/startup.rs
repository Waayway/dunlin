use std::path::Path;

/// Wipes `dir` of every `.spool` file — called once at host start-up, before anything
/// is played. A spool file surviving a crash is leftover, never a cache: the track it
/// belonged to is gone from the queue, and nothing after a restart knows what it was.
///
/// Best-effort and silent about a directory that does not exist yet (the common case on
/// a fresh install) or that cannot be read; spooling itself still works per-track even if
/// an old leftover could not be removed; a later `SpoolSource` for a different track
/// will not collide with it (different hash).
pub fn wipe_spool_dir(dir: &Path) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) == Some("spool")
            && let Err(error) = std::fs::remove_file(&path)
        {
            tracing::warn!(?path, %error, "could not remove a leftover spool file");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "audio-engine-spool-startup-{}-{name}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn leftover_spool_files_are_removed_and_everything_else_is_left_alone() {
        let dir = fixture_dir("wipe");
        std::fs::write(dir.join("a1b2.spool"), b"leftover").unwrap();
        std::fs::write(dir.join("settings.json"), b"{}").unwrap();

        wipe_spool_dir(&dir);

        assert!(!dir.join("a1b2.spool").exists());
        assert!(dir.join("settings.json").exists());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_directory_that_does_not_exist_yet_is_not_an_error() {
        let dir = fixture_dir("missing");
        wipe_spool_dir(&dir.join("never-created"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
