use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// A spool file's path inside `dir`: a hash of `key` (the resolved stream URL), never
/// the track's title — a directory listing must not read like a playlist.
pub(super) fn spool_path(dir: &Path, key: &str) -> PathBuf {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.hash(&mut hasher);
    dir.join(format!("{:016x}.spool", hasher.finish()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_key_always_names_the_same_file() {
        let dir = Path::new("/tmp/dunlin-spool");
        assert_eq!(
            spool_path(dir, "https://cdn.example/a.flac"),
            spool_path(dir, "https://cdn.example/a.flac")
        );
    }

    #[test]
    fn different_keys_name_different_files() {
        let dir = Path::new("/tmp/dunlin-spool");
        assert_ne!(
            spool_path(dir, "https://cdn.example/a.flac"),
            spool_path(dir, "https://cdn.example/b.flac")
        );
    }

    #[test]
    fn the_file_name_never_contains_a_title_or_the_url_itself() {
        let path = spool_path(Path::new("/tmp"), "https://cdn.example/midnight-sun.flac");
        let name = path.file_name().unwrap().to_str().unwrap();
        assert!(!name.contains("midnight"));
        assert!(!name.contains("cdn.example"));
    }
}
