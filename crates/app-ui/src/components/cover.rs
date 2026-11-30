use std::path::PathBuf;

use app_core::{ImageId, ImageKind, ImageSize, ImageSource, Playlist, Track};
use gpui::{
    AnyElement, Background, Context, IntoElement, Pixels, Styled, StyledImage, div, hsla, img,
    linear_color_stop, linear_gradient, prelude::*, px,
};

use crate::app::AppShell;
use crate::loadable::{Loadable, run_through_background};
use crate::theme::Theme;

/// A deterministic two-tone gradient, standing in for real cover art: shown until a
/// `Cover`'s real image is cached locally, and always for items with no `ImageId`.
pub fn gradient_cover(seed: &str) -> Background {
    let hash = seed.bytes().fold(0u32, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    let hue_a = (hash % 360) as f32 / 360.0;
    let hue_b = ((hash / 7) % 360) as f32 / 360.0;
    linear_gradient(
        135.0,
        linear_color_stop(hsla(hue_a, 0.55, 0.38, 1.0), 0.0),
        linear_color_stop(hsla(hue_b, 0.6, 0.55, 1.0), 1.0),
    )
}

/// The smallest `ImageId::url` size variant that covers rendering at `size` pixels
/// (so a sidebar-sized cover fetches TIDAL's 80px art, not the 1280px original).
fn size_for(size: Pixels) -> ImageSize {
    let px = f32::from(size);
    if px <= 80.0 {
        ImageSize::W80
    } else if px <= 160.0 {
        ImageSize::W160
    } else if px <= 320.0 {
        ImageSize::W320
    } else if px <= 640.0 {
        ImageSize::W640
    } else {
        ImageSize::W1280
    }
}

impl AppShell {
    /// A square cover: the real art once `services.images` has it cached on disk,
    /// `gradient_cover(seed)` until then (loading, failed, or there is no `image`).
    /// Never blocks the UI thread — the fetch, if one is needed, runs through
    /// `services.background` and the result is cached per-URL for the rest of the
    /// session (see `cover_path`).
    pub(crate) fn cover(
        &mut self,
        theme: &Theme,
        seed: &str,
        image: Option<&ImageId>,
        size: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.cover_with_radius(seed, image, size, theme.radius, cx)
    }

    /// A round cover, for an artist's picture. Same fetch/cache/placeholder pipeline
    /// as `cover`, just circular instead of rounded-square.
    pub(crate) fn artist_cover(
        &mut self,
        seed: &str,
        image: Option<&ImageId>,
        size: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.cover_with_radius(seed, image, size, size * 0.5, cx)
    }

    /// The locally cached file path for a `Standard`-kind cover at `size`, if
    /// `services.images` already has it — the same lookup `cover`/`cover_with_radius`
    /// make before rendering, exposed on its own for the Now Playing view's background
    /// colour (`pages::now_playing::color`), which needs the file, not a rendered
    /// element.
    pub(crate) fn cover_local_path(
        &mut self,
        image: Option<&ImageId>,
        size: Pixels,
        cx: &mut Context<Self>,
    ) -> Option<PathBuf> {
        let url = image.map(|id| id.url(size_for(size), ImageKind::Standard))?;
        self.cover_path(url, cx)
    }

    fn cover_with_radius(
        &mut self,
        seed: &str,
        image: Option<&ImageId>,
        size: Pixels,
        radius: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let url = image.map(|id| id.url(size_for(size), ImageKind::Standard));
        self.cover_from_url(seed, url, size, radius, cx)
    }

    /// As [`Self::cover_with_radius`], but for an [`ImageSource`] — a playlist cover
    /// may be a complete URL (`customImageUrl`) rather than a TIDAL uuid. `kind`
    /// matters only for a `Tidal`-sourced image: a playlist's own cover has no 80px
    /// variant on TIDAL's CDN (see `ImageKind`), while a mosaic tile is a real track's
    /// `Standard`-kind album cover even though it is rendered through this same
    /// `ImageSource`-shaped pipeline for code reuse.
    fn cover_from_source(
        &mut self,
        seed: &str,
        source: Option<&ImageSource>,
        size: Pixels,
        radius: Pixels,
        kind: ImageKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let url = source.map(|source| source.url(size_for(size), kind));
        self.cover_from_url(seed, url, size, radius, cx)
    }

    /// Renders the cached image at `path` once the fetch has actually succeeded with a
    /// decodable image; `path` resolving to `Some` never guarantees that on its own, so
    /// `with_fallback` keeps the gradient on screen rather than a blank box if gpui's
    /// `img()` fails to decode the cached bytes (e.g. a stale cache entry from before
    /// `ReqwestFetch` learned to reject a non-2xx response as a failed fetch).
    fn cover_from_url(
        &mut self,
        seed: &str,
        url: Option<String>,
        size: Pixels,
        radius: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = url.and_then(|url| self.cover_path(url, cx));
        let base = div().w(size).h(size).rounded(radius).overflow_hidden();
        match path {
            Some(path) => {
                let fallback_seed = seed.to_string();
                base.child(
                    img(path)
                        .w(size)
                        .h(size)
                        .rounded(radius)
                        .with_fallback(move || {
                            div()
                                .w(size)
                                .h(size)
                                .rounded(radius)
                                .bg(gradient_cover(&fallback_seed))
                                .into_any_element()
                        }),
                )
                .into_any_element()
            }
            None => base.bg(gradient_cover(seed)).into_any_element(),
        }
    }

    /// The local file path for `url` if `services.images` already has it cached;
    /// otherwise kicks off (at most once per URL per session) a background fetch and
    /// returns `None` meanwhile. A failed fetch is cached as `Failed` too, so a bad
    /// URL is not retried on every render — it just keeps the gradient placeholder.
    fn cover_path(&mut self, url: String, cx: &mut Context<Self>) -> Option<PathBuf> {
        match self.cover_cache.get(&url) {
            Some(Loadable::Ready(path)) => return Some(path.clone()),
            Some(_) => return None,
            None => {}
        }

        self.cover_cache.insert(url.clone(), Loadable::Loading);
        let images = self.services.images.clone();
        let runtime = self.services.background.clone();
        let url_for_task = url.clone();
        cx.spawn(async move |this, cx| {
            let result =
                run_through_background(
                    runtime,
                    async move { images.ensure_cached(url_for_task).await },
                )
                .await;
            let _ = this.update(cx, |shell, cx| {
                shell.cover_cache.insert(url, Loadable::from_result(result));
                cx.notify();
            });
        })
        .detach();
        None
    }

    /// The one function every playlist cover goes through — the playlist page header,
    /// playlist cards on Home/Collection/Search, sidebar entries and "Add to playlist"
    /// submenu rows all call this, never `cover`/`cover_with_radius` directly for a
    /// playlist. Handles, in order: a `customImageUrl`/`squareImage`/`image` the
    /// playlist already carries; a 2x2 mosaic built from its first four distinct track
    /// covers (what the TIDAL apps do for a cover-less, typically user-made playlist);
    /// a neutral note-glyph placeholder when nothing at all is available.
    ///
    /// `known_tracks` is `Some` only where the caller already has the playlist's tracks
    /// loaded (the playlist detail page) — everywhere else (a sidebar row, a card) only
    /// the `Playlist` object is in hand, so the mosaic's source tracks are fetched
    /// lazily in the background and cached per playlist id for the session.
    pub(crate) fn playlist_cover(
        &mut self,
        theme: &Theme,
        playlist: &Playlist,
        size: Pixels,
        known_tracks: Option<&[Track]>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(source) = &playlist.cover {
            return self.cover_from_source(
                playlist.id.as_str(),
                Some(source),
                size,
                theme.radius,
                ImageKind::Playlist,
                cx,
            );
        }
        let mosaic_sources = match known_tracks {
            Some(tracks) => Some(distinct_covers(tracks.iter())),
            None => self.playlist_mosaic_sources(playlist, cx),
        };
        match mosaic_sources {
            Some(sources) => self.render_mosaic(theme, playlist.id.as_str(), &sources, size, cx),
            // Still fetching the preview page: the ordinary gradient placeholder, same
            // as any other cover mid-load — the neutral placeholder is reserved for a
            // *confirmed* "nothing at all", not a transient loading state.
            None => self.cover_from_source(
                playlist.id.as_str(),
                None,
                size,
                theme.radius,
                ImageKind::Playlist,
                cx,
            ),
        }
    }

    /// The cached (or freshly, lazily fetched) list of up to four distinct track
    /// covers for `playlist`'s mosaic. `None` while the fetch is still in flight.
    fn playlist_mosaic_sources(
        &mut self,
        playlist: &Playlist,
        cx: &mut Context<Self>,
    ) -> Option<Vec<ImageId>> {
        match self.playlist_mosaic_cache.get(&playlist.id) {
            Some(Loadable::Ready(sources)) => return Some(sources.clone()),
            Some(_) => return None,
            None => {}
        }

        self.playlist_mosaic_cache
            .insert(playlist.id.clone(), Loadable::Loading);
        let catalog = self.services.catalog.clone();
        let runtime = self.services.background.clone();
        let id = playlist.id.clone();
        let id_for_task = id.clone();
        cx.spawn(async move |this, cx| {
            let result = run_through_background(runtime, async move {
                catalog.playlist_preview_tracks(id_for_task).await
            })
            .await;
            let sources = result.map(|tracks| distinct_covers(tracks.iter()));
            let _ = this.update(cx, |shell, cx| {
                shell
                    .playlist_mosaic_cache
                    .insert(id, Loadable::from_result(sources));
                cx.notify();
            });
        })
        .detach();
        None
    }

    /// Renders `sources` (0 to 4 distinct covers): nothing at all gets the neutral
    /// placeholder; exactly one is shown full-size rather than quartered; two or three
    /// fill the remaining quadrants by repeating, same as the TIDAL apps do; four fill
    /// one quadrant each. Composed as plain `Cover`s in a clipped, flex-wrapped square —
    /// no image-compositing library needed.
    fn render_mosaic(
        &mut self,
        theme: &Theme,
        seed: &str,
        sources: &[ImageId],
        size: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match sources.len() {
            0 => playlist_placeholder(theme, size),
            1 => self.cover_from_source(
                seed,
                Some(&ImageSource::Tidal(sources[0].clone())),
                size,
                theme.radius,
                ImageKind::Standard,
                cx,
            ),
            _ => {
                let half = size * 0.5;
                let mut quadrants = Vec::new();
                for (i, source) in (0..4).zip(sources.iter().cycle()) {
                    quadrants.push(self.cover_from_source(
                        &format!("{seed}-{i}"),
                        Some(&ImageSource::Tidal(source.clone())),
                        half,
                        px(0.0),
                        ImageKind::Standard,
                        cx,
                    ));
                }
                div()
                    .w(size)
                    .h(size)
                    .rounded(theme.radius)
                    .overflow_hidden()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .children(quadrants)
                    .into_any_element()
            }
        }
    }
}

/// The first (up to) four *distinct* track covers, in track order.
fn distinct_covers<'a>(tracks: impl Iterator<Item = &'a Track>) -> Vec<ImageId> {
    let mut covers: Vec<ImageId> = Vec::new();
    for track in tracks {
        if covers.len() >= 4 {
            break;
        }
        if let Some(cover) = &track.cover
            && !covers.contains(cover)
        {
            covers.push(cover.clone());
        }
    }
    covers
}

/// A neutral placeholder for a playlist with no cover, no custom image and no track
/// covers to build a mosaic from — a note glyph on the theme surface, deliberately not
/// the colorful per-id gradient every other "no art yet" cover shows, so it reads as
/// "this playlist truly has nothing" rather than "still loading".
fn playlist_placeholder(theme: &Theme, size: Pixels) -> AnyElement {
    div()
        .w(size)
        .h(size)
        .rounded(theme.radius)
        .bg(theme.surface)
        .flex()
        .items_center()
        .justify_center()
        .text_color(theme.text_muted)
        .child("♪")
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use app_core::{AlbumId, ArtistId, Quality, TrackDuration, TrackId};

    use super::*;

    fn track(id: &str, cover: Option<&str>) -> Track {
        Track {
            meta: Default::default(),
            id: TrackId::new(id),
            title: "A Track".to_string(),
            artist_id: ArtistId::new("artist-1"),
            artist_name: "An Artist".to_string(),
            album_id: AlbumId::new("album-1"),
            album_title: "An Album".to_string(),
            track_number: 1,
            disc_number: 1,
            duration: TrackDuration::from_secs(200),
            quality: Quality::Lossless,
            explicit: false,
            ai: false,
            cover: cover.map(ImageId::new),
        }
    }

    #[test]
    fn collects_up_to_four_distinct_covers_in_order() {
        let tracks = [
            track("t1", Some("a")),
            track("t2", Some("b")),
            track("t3", Some("a")), // a repeat — must not count twice
            track("t4", Some("c")),
            track("t5", Some("d")),
            track("t6", Some("e")), // past the cap — must not appear
        ];
        let covers = distinct_covers(tracks.iter());
        assert_eq!(
            covers,
            vec![
                ImageId::new("a"),
                ImageId::new("b"),
                ImageId::new("c"),
                ImageId::new("d"),
            ]
        );
    }

    #[test]
    fn tracks_with_no_cover_are_skipped() {
        let tracks = [track("t1", None), track("t2", Some("a")), track("t3", None)];
        assert_eq!(distinct_covers(tracks.iter()), vec![ImageId::new("a")]);
    }

    #[test]
    fn no_tracks_at_all_is_no_covers() {
        let tracks: Vec<Track> = Vec::new();
        assert!(distinct_covers(tracks.iter()).is_empty());
    }
}
