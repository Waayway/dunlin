use app_core::{Artist, ArtistId};

pub fn build_artists() -> Vec<Artist> {
    [
        ("artist-nova-fenwick", "Nova Fenwick"),
        ("artist-marigold-sirens", "The Marigold Sirens"),
        ("artist-dustbowl-radio", "Dustbowl Radio"),
        ("artist-kilo-static", "Kilo Static"),
        ("artist-esme-carraway", "Esme Carraway"),
        ("artist-glass-horizon", "Glass Horizon"),
    ]
    .into_iter()
    .map(|(id, name)| Artist {
        id: ArtistId::new(id),
        name: name.to_string(),
    })
    .collect()
}
