use app_core::{ImageKind, ImageSize, Track};

/// Where `mpris:artUrl` comes from. The caller decides: a desktop widget needs a URL it
/// can fetch itself, which may be the TIDAL resource URL or a `file://` URL for art the
/// app already cached, so this crate does not invent one.
pub trait ArtUrlSource: Send + Sync {
    fn art_url(&self, track: &Track) -> Option<String>;
}

/// Reports no art at all (tests, and callers that would rather show nothing).
#[derive(Debug, Default, Clone, Copy)]
pub struct NoArtUrls;

impl ArtUrlSource for NoArtUrls {
    fn art_url(&self, _track: &Track) -> Option<String> {
        None
    }
}

/// The track's cover on TIDAL's public resource host, at a fixed size. Reuses
/// `app_core::ImageId::url`, the same URL builder the image loader uses.
#[derive(Debug, Clone, Copy)]
pub struct TidalCoverArt {
    size: ImageSize,
}

impl TidalCoverArt {
    pub fn new(size: ImageSize) -> Self {
        Self { size }
    }
}

impl Default for TidalCoverArt {
    fn default() -> Self {
        Self::new(ImageSize::W640)
    }
}

impl ArtUrlSource for TidalCoverArt {
    fn art_url(&self, track: &Track) -> Option<String> {
        track
            .cover
            .as_ref()
            .map(|cover| cover.url(self.size, ImageKind::Standard))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use app_core::ImageId;

    fn track(cover: Option<ImageId>) -> Track {
        let mut track = app_fakes::build_tracks().swap_remove(0);
        track.cover = cover;
        track
    }

    #[test]
    fn no_art_urls_never_reports_a_url() {
        assert_eq!(NoArtUrls.art_url(&track(Some(ImageId::new("a-b")))), None);
    }

    #[test]
    fn tidal_cover_art_uses_the_resource_url_at_the_configured_size() {
        let source = TidalCoverArt::new(ImageSize::W320);
        let url = source.art_url(&track(Some(ImageId::new("a-b")))).unwrap();
        assert_eq!(
            url,
            "https://resources.tidal.com/images/a/b/320x320.jpg".to_string()
        );
    }

    #[test]
    fn a_track_without_a_cover_has_no_url() {
        assert_eq!(TidalCoverArt::default().art_url(&track(None)), None);
    }
}
