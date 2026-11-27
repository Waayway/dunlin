use crate::{ArtistId, ImageId};

#[derive(Debug, Clone, PartialEq)]
pub struct Artist {
    pub id: ArtistId,
    pub name: String,
    pub picture: Option<ImageId>,
}
