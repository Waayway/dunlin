use std::hash::{Hash, Hasher};

/// The on-disk file name for `track_id` at `quality`: a hash of both, never the track's
/// title or artist — a directory listing of the cache must not read like a playlist.
/// Quality is part of the hash (not just the stored metadata) so promoting the same track
/// at a different quality never collides with the file it is replacing.
pub(crate) fn file_name(track_id: &str, quality: &str) -> String {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    track_id.hash(&mut hasher);
    quality.hash(&mut hasher);
    format!("{:016x}.cache", hasher.finish())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_track_and_quality_always_names_the_same_file() {
        assert_eq!(file_name("t1", "lossless"), file_name("t1", "lossless"));
    }

    #[test]
    fn a_different_quality_names_a_different_file() {
        assert_ne!(file_name("t1", "lossless"), file_name("t1", "hi_res"));
    }

    #[test]
    fn a_different_track_names_a_different_file() {
        assert_ne!(file_name("t1", "lossless"), file_name("t2", "lossless"));
    }

    #[test]
    fn the_file_name_never_contains_a_title_or_the_track_id_itself() {
        let name = file_name("t-midnight-sun-42", "lossless");
        assert!(!name.contains("midnight"));
        assert!(!name.contains("t-midnight-sun-42"));
    }
}
