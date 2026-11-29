//! `mpris:artUrl` for desktop widgets, preferring the cover this app already cached.

use std::path::Path;
use std::sync::Arc;

use app_core::{ImageKind, ImageLoader, ImageSize, Track};
use integrations::mpris::ArtUrlSource;

/// Reports the cached cover file as a `file://` URL when the app has it, and TIDAL's own
/// resource URL when it does not.
///
/// Why prefer the file: a `file://` URL costs the desktop widget no network request, no
/// second copy of an image this machine already downloaded, and it keeps working while
/// the user is offline. Why still fall back to the remote URL rather than reporting no
/// art: `art_url` is called from the MPRIS thread, where fetching is not an option (it
/// would block the bus), so a cover that has not been shown yet is better handed over as
/// a URL the widget can fetch itself than dropped.
///
/// It reuses `app_core::ImageLoader` — the same `Arc` the UI draws covers with, so both
/// see the same cache — through `cached_path`, which never fetches.
pub struct CachedArtUrls {
    images: Arc<dyn ImageLoader>,
    size: ImageSize,
}

impl CachedArtUrls {
    pub fn new(images: Arc<dyn ImageLoader>, size: ImageSize) -> Self {
        Self { images, size }
    }
}

impl ArtUrlSource for CachedArtUrls {
    fn art_url(&self, track: &Track) -> Option<String> {
        let url = track.cover.as_ref()?.url(self.size, ImageKind::Standard);
        match self.images.cached_path(&url) {
            Some(path) => Some(file_url(&path)),
            None => Some(url),
        }
    }
}

/// `/home/someone/.cache/dunlin/images/ab12` -> `file:///home/someone/.cache/...`.
///
/// Percent-encodes what a URL cannot carry literally, because a cache path contains the
/// user's home directory and a home directory can contain a space or any other byte: a
/// widget that parses `file:///home/My Music/...` would stop at the space and show no
/// art. The path separator is deliberately left alone.
fn file_url(path: &Path) -> String {
    let mut url = String::from("file://");
    for byte in path.to_string_lossy().bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' | b'/' => {
                url.push(byte as char);
            }
            other => url.push_str(&format!("%{other:02X}")),
        }
    }
    url
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use app_core::{BoxFuture, CoreError, ImageId};

    use super::*;

    /// An `ImageLoader` that claims exactly one URL is cached.
    struct FakeCache {
        cached: Option<(String, PathBuf)>,
    }

    impl ImageLoader for FakeCache {
        fn ensure_cached(&self, _url: String) -> BoxFuture<'_, Result<PathBuf, CoreError>> {
            Box::pin(async { Err(CoreError::Unavailable("not in this test".to_string())) })
        }

        fn cached_path(&self, url: &str) -> Option<PathBuf> {
            self.cached
                .as_ref()
                .filter(|(cached, _)| cached == url)
                .map(|(_, path)| path.clone())
        }
    }

    fn track(cover: Option<ImageId>) -> Track {
        let mut track = app_fakes::build_tracks().swap_remove(0);
        track.cover = cover;
        track
    }

    fn source(cached: Option<(&str, &str)>) -> CachedArtUrls {
        CachedArtUrls::new(
            Arc::new(FakeCache {
                cached: cached.map(|(url, path)| (url.to_string(), PathBuf::from(path))),
            }),
            ImageSize::W640,
        )
    }

    #[test]
    fn a_cached_cover_is_reported_as_a_file_url() {
        let cover = ImageId::new("a-b");
        let url = cover.url(ImageSize::W640, ImageKind::Standard);
        let source = source(Some((&url, "/cache/dunlin/images/ab12")));
        assert_eq!(
            source.art_url(&track(Some(cover))),
            Some("file:///cache/dunlin/images/ab12".to_string())
        );
    }

    #[test]
    fn a_cover_that_is_not_cached_yet_falls_back_to_the_remote_url() {
        let cover = ImageId::new("a-b");
        let expected = cover.url(ImageSize::W640, ImageKind::Standard);
        assert_eq!(source(None).art_url(&track(Some(cover))), Some(expected));
    }

    #[test]
    fn a_track_without_a_cover_has_no_art_url() {
        assert_eq!(source(None).art_url(&track(None)), None);
    }

    #[test]
    fn a_path_with_a_space_or_a_hash_is_percent_encoded() {
        assert_eq!(
            file_url(Path::new("/home/My Music/a#b.jpg")),
            "file:///home/My%20Music/a%23b.jpg"
        );
    }

    #[test]
    fn a_path_with_non_ascii_bytes_is_encoded_per_byte() {
        assert_eq!(file_url(Path::new("/müsik/a")), "file:///m%C3%BCsik/a");
    }
}
