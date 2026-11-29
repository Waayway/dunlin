use std::fmt;

/// Which kind of TIDAL image a uuid refers to. The resource CDN serves a different,
/// non-overlapping set of square sizes per kind: albums/artists/tracks have an 80px
/// variant, playlists (`squareImage`) do not — requesting 80x80 for a playlist 404s.
/// See `ImageSize::pixels`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageKind {
    /// Album covers, artist pictures, track covers: served at 80/160/320/640/1280.
    Standard,
    /// Playlist covers (`squareImage`/`image`): served at
    /// 160/320/480/640/750/1080, with no 80px variant.
    Playlist,
}

/// A nominal size tier for a square image; `pixels` resolves it to the literal pixel
/// size actually available for the requested `ImageKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageSize {
    W80,
    W160,
    W320,
    W640,
    W1280,
}

impl ImageSize {
    fn pixels(&self, kind: ImageKind) -> u32 {
        match (kind, self) {
            (ImageKind::Standard, ImageSize::W80) => 80,
            (ImageKind::Standard, ImageSize::W160) => 160,
            (ImageKind::Standard, ImageSize::W320) => 320,
            (ImageKind::Standard, ImageSize::W640) => 640,
            (ImageKind::Standard, ImageSize::W1280) => 1280,
            // Playlist images have no 80px variant: the smallest real size, 160, is
            // the nearest-up match for a request that would otherwise 404.
            (ImageKind::Playlist, ImageSize::W80) => 160,
            (ImageKind::Playlist, ImageSize::W160) => 160,
            (ImageKind::Playlist, ImageSize::W320) => 320,
            (ImageKind::Playlist, ImageSize::W640) => 640,
            // Playlist images have no 1280px variant either; 1080 is the largest real
            // size and the nearest-up match.
            (ImageKind::Playlist, ImageSize::W1280) => 1080,
        }
    }
}

/// A TIDAL cover/picture image uuid (used for album covers, artist pictures, playlist
/// covers and track covers), e.g. `"abcd1234-ef56-7890-abcd-ef1234567890"`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImageId(String);

impl ImageId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Builds the resource URL for this image at the given size and kind:
    /// `https://resources.tidal.com/images/<uuid with '-' replaced by '/'>/<w>x<h>.jpg`.
    pub fn url(&self, size: ImageSize, kind: ImageKind) -> String {
        let path = self.0.replace('-', "/");
        let px = size.pixels(kind);
        format!("https://resources.tidal.com/images/{path}/{px}x{px}.jpg")
    }
}

impl fmt::Display for ImageId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<&str> for ImageId {
    fn from(value: &str) -> Self {
        Self::new(value)
    }
}

impl From<String> for ImageId {
    fn from(value: String) -> Self {
        Self::new(value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_replaces_dashes_with_slashes_and_appends_the_size() {
        let id = ImageId::new("abcd1234-ef56-7890-abcd-ef1234567890");
        assert_eq!(
            id.url(ImageSize::W320, ImageKind::Standard),
            "https://resources.tidal.com/images/abcd1234/ef56/7890/abcd/ef1234567890/320x320.jpg"
        );
    }

    #[test]
    fn every_standard_size_maps_to_a_square_dimension() {
        let id = ImageId::new("x-y");
        assert!(
            id.url(ImageSize::W80, ImageKind::Standard)
                .ends_with("/80x80.jpg")
        );
        assert!(
            id.url(ImageSize::W160, ImageKind::Standard)
                .ends_with("/160x160.jpg")
        );
        assert!(
            id.url(ImageSize::W320, ImageKind::Standard)
                .ends_with("/320x320.jpg")
        );
        assert!(
            id.url(ImageSize::W640, ImageKind::Standard)
                .ends_with("/640x640.jpg")
        );
        assert!(
            id.url(ImageSize::W1280, ImageKind::Standard)
                .ends_with("/1280x1280.jpg")
        );
    }

    #[test]
    fn playlist_sizes_have_no_80px_or_1280px_variant() {
        let id = ImageId::new("x-y");
        // The 28px sidebar slot asks for W80, which does not exist for a playlist
        // image on TIDAL's CDN (only albums/artists/tracks have an 80px variant) —
        // this nearest-up mapping is the fix for the blank sidebar playlist cover.
        assert!(
            id.url(ImageSize::W80, ImageKind::Playlist)
                .ends_with("/160x160.jpg")
        );
        assert!(
            id.url(ImageSize::W160, ImageKind::Playlist)
                .ends_with("/160x160.jpg")
        );
        assert!(
            id.url(ImageSize::W320, ImageKind::Playlist)
                .ends_with("/320x320.jpg")
        );
        assert!(
            id.url(ImageSize::W640, ImageKind::Playlist)
                .ends_with("/640x640.jpg")
        );
        assert!(
            id.url(ImageSize::W1280, ImageKind::Playlist)
                .ends_with("/1080x1080.jpg")
        );
    }
}
