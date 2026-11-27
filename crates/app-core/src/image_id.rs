use std::fmt;

/// A square image size TIDAL serves cover/picture art at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageSize {
    W80,
    W160,
    W320,
    W640,
    W1280,
}

impl ImageSize {
    fn pixels(&self) -> u32 {
        match self {
            ImageSize::W80 => 80,
            ImageSize::W160 => 160,
            ImageSize::W320 => 320,
            ImageSize::W640 => 640,
            ImageSize::W1280 => 1280,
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

    /// Builds the resource URL for this image at the given size:
    /// `https://resources.tidal.com/images/<uuid with '-' replaced by '/'>/<w>x<h>.jpg`.
    pub fn url(&self, size: ImageSize) -> String {
        let path = self.0.replace('-', "/");
        let px = size.pixels();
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
            id.url(ImageSize::W320),
            "https://resources.tidal.com/images/abcd1234/ef56/7890/abcd/ef1234567890/320x320.jpg"
        );
    }

    #[test]
    fn every_size_maps_to_a_square_dimension() {
        let id = ImageId::new("x-y");
        assert!(id.url(ImageSize::W80).ends_with("/80x80.jpg"));
        assert!(id.url(ImageSize::W160).ends_with("/160x160.jpg"));
        assert!(id.url(ImageSize::W320).ends_with("/320x320.jpg"));
        assert!(id.url(ImageSize::W640).ends_with("/640x640.jpg"));
        assert!(id.url(ImageSize::W1280).ends_with("/1280x1280.jpg"));
    }
}
