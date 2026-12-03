use app_core::{Artist, ArtistId, ImageId};

pub fn build_artists() -> Vec<Artist> {
    [
        ("artist-nova-fenwick", "Nova Fenwick"),
        ("artist-marigold-sirens", "The Marigold Sirens"),
        ("artist-dustbowl-radio", "Dustbowl Radio"),
        ("artist-kilo-static", "Kilo Static"),
        ("artist-esme-carraway", "Esme Carraway"),
        ("artist-glass-horizon", "Glass Horizon"),
        ("artist-polyglot-radio", "Polyglot Radio"),
    ]
    .into_iter()
    .map(|(id, name)| Artist {
        id: ArtistId::new(id),
        name: name.to_string(),
        picture: Some(ImageId::new(format!("{id}-0000-0000-0000-000000000000"))),
    })
    .collect()
}
