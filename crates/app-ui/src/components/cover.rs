use std::path::PathBuf;

use app_core::{ImageId, ImageSize};
use gpui::{
    AnyElement, Background, Context, IntoElement, Pixels, Styled, div, hsla, img,
    linear_color_stop, linear_gradient, prelude::*,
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

    fn cover_with_radius(
        &mut self,
        seed: &str,
        image: Option<&ImageId>,
        size: Pixels,
        radius: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let path = image.and_then(|id| self.cover_path(id.url(size_for(size)), cx));
        let base = div().w(size).h(size).rounded(radius).overflow_hidden();
        match path {
            Some(path) => base
                .child(img(path).w(size).h(size).rounded(radius))
                .into_any_element(),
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
}
