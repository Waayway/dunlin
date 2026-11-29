use crate::{ImageId, ImageKind, ImageSize};

/// Where a cover image comes from. Most TIDAL art is a bare uuid we build a sized URL
/// from (`ImageId`); a playlist's `customImageUrl` is already a complete URL instead,
/// so it is carried verbatim rather than forced through `ImageId`'s uuid-path scheme.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum ImageSource {
    Tidal(ImageId),
    Url(String),
}

impl ImageSource {
    /// The URL to fetch. A `Tidal` source is sized per `ImageId::url` for the given
    /// kind; a `Url` source is already complete and sized by whoever generated it, so
    /// `size`/`kind` are ignored.
    pub fn url(&self, size: ImageSize, kind: ImageKind) -> String {
        match self {
            ImageSource::Tidal(id) => id.url(size, kind),
            ImageSource::Url(url) => url.clone(),
        }
    }
}

impl From<ImageId> for ImageSource {
    fn from(id: ImageId) -> Self {
        ImageSource::Tidal(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tidal_source_builds_a_sized_url() {
        let source = ImageSource::Tidal(ImageId::new("a-b-c"));
        assert_eq!(
            source.url(ImageSize::W160, ImageKind::Playlist),
            ImageId::new("a-b-c").url(ImageSize::W160, ImageKind::Playlist)
        );
    }

    #[test]
    fn a_url_source_is_returned_verbatim_regardless_of_size_or_kind() {
        let source = ImageSource::Url("https://resources.tidal.com/images/custom.jpg".to_string());
        assert_eq!(
            source.url(ImageSize::W80, ImageKind::Playlist),
            "https://resources.tidal.com/images/custom.jpg"
        );
        assert_eq!(
            source.url(ImageSize::W1280, ImageKind::Standard),
            "https://resources.tidal.com/images/custom.jpg"
        );
    }
}
