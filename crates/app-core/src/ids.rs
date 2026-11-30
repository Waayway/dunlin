use std::fmt;

macro_rules! id_newtype {
    ($name:ident) => {
        #[derive(
            Debug,
            Clone,
            PartialEq,
            Eq,
            Hash,
            PartialOrd,
            Ord,
            serde::Serialize,
            serde::Deserialize,
        )]
        /// `serde(transparent)` so an id is a plain string in every file the app writes
        /// (the block list today), not a one-field object.
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            pub fn new(id: impl Into<String>) -> Self {
                Self(id.into())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(&self.0)
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self::new(value)
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self::new(value)
            }
        }
    };
}

id_newtype!(TrackId);
id_newtype!(AlbumId);
id_newtype!(ArtistId);
id_newtype!(PlaylistId);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_and_as_str_match_input() {
        let id = TrackId::new("track-amber-static-01");
        assert_eq!(id.as_str(), "track-amber-static-01");
        assert_eq!(id.to_string(), "track-amber-static-01");
    }

    #[test]
    fn equal_ids_compare_equal() {
        assert_eq!(
            AlbumId::new("album-amber-static"),
            AlbumId::from("album-amber-static")
        );
    }
}
