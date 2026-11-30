use std::io::Cursor;
use std::sync::Arc;

use app_core::BoxFuture;
use app_images::{DiskCache, FetchError, HttpFetch, ImageLoader, NullImageLoader, SystemClock};
use image::{ImageBuffer, Rgb};

const CACHE_BYTES: u64 = 64 * 1024 * 1024;
const MAX_CONCURRENT_FETCHES: usize = 4;
const SIZE: u32 = 64;

/// Builds a real `app_images::ImageLoader` (same disk cache, in-flight dedup and
/// bounded concurrency as real mode) wired to `GeneratedFetch` instead of `reqwest`, so
/// `--fake` mode and screenshots exercise the whole `Cover` pipeline — gradient
/// placeholder, then a real decoded image once "fetched" — without any network access.
pub fn image_loader() -> Arc<dyn app_core::ImageLoader> {
    let dir = std::env::temp_dir().join("dunlin-fake-images");
    match DiskCache::new(dir, CACHE_BYTES, Arc::new(SystemClock)) {
        Ok(cache) => Arc::new(ImageLoader::new(
            Arc::new(GeneratedFetch),
            cache,
            MAX_CONCURRENT_FETCHES,
        )),
        Err(_) => Arc::new(NullImageLoader),
    }
}

/// Synthesizes a small deterministic gradient PNG per URL instead of making a real
/// HTTP request.
struct GeneratedFetch;

impl HttpFetch for GeneratedFetch {
    fn fetch(&self, url: String) -> BoxFuture<'_, Result<Vec<u8>, FetchError>> {
        Box::pin(async move {
            // Two sentinels `app_fakes::data::playlists` builds cover ids from, to
            // reproduce the blank-sidebar-cover bug under `--fake` without a network:
            // a fetch that fails outright (what a real 404 for a size TIDAL does not
            // serve looks like, post the `ReqwestFetch` status-check fix) and a 200 with
            // an empty body (a truncated CDN response). The second one used to reach
            // gpui's `img()` and log `Usvg(ParsingFailed(NoRootNode))` on every render;
            // `DiskCache::put` now refuses an empty body, so both end as a failed fetch
            // and `Cover` keeps its gradient — which is what this fixture is checking.
            if url.contains("brokencover") {
                return Err(FetchError::BadStatus(404));
            }
            if url.contains("emptyimage") {
                return Ok(Vec::new());
            }
            Ok(render_gradient_png(&url))
        })
    }
}

fn render_gradient_png(seed: &str) -> Vec<u8> {
    let forward = seed.bytes().fold(0u32, |acc, b| {
        acc.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    let backward = seed.bytes().rev().fold(0u32, |acc, b| {
        acc.wrapping_mul(131).wrapping_add(u32::from(b))
    });
    let start = [(forward >> 16) as u8, (forward >> 8) as u8, forward as u8];
    let end = [
        (backward >> 16) as u8,
        (backward >> 8) as u8,
        backward as u8,
    ];

    let buffer = ImageBuffer::from_fn(SIZE, SIZE, |x, y| {
        let t = (x + y) as f32 / (2 * (SIZE - 1)) as f32;
        Rgb([
            lerp(start[0], end[0], t),
            lerp(start[1], end[1], t),
            lerp(start[2], end[2], t),
        ])
    });

    let mut bytes = Vec::new();
    buffer
        .write_to(&mut Cursor::new(&mut bytes), image::ImageFormat::Png)
        .expect("encoding a generated gradient PNG never fails");
    bytes
}

fn lerp(a: u8, b: u8, t: f32) -> u8 {
    (f32::from(a) + (f32::from(b) - f32::from(a)) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_bytes_are_a_valid_png() {
        let bytes = render_gradient_png("https://example.com/a.jpg");
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn same_url_renders_the_same_image() {
        assert_eq!(
            render_gradient_png("https://example.com/a.jpg"),
            render_gradient_png("https://example.com/a.jpg")
        );
    }

    #[test]
    fn different_urls_usually_render_differently() {
        assert_ne!(
            render_gradient_png("https://example.com/a.jpg"),
            render_gradient_png("https://example.com/b.jpg")
        );
    }

    #[test]
    fn a_brokencover_url_fails_the_fetch() {
        let result = pollster::block_on(
            GeneratedFetch
                .fetch("https://resources.tidal.com/images/brokencover/160x160.jpg".to_string()),
        );
        assert!(matches!(result, Err(FetchError::BadStatus(404))));
    }

    #[test]
    fn an_emptyimage_url_succeeds_with_no_bytes() {
        let result = pollster::block_on(
            GeneratedFetch
                .fetch("https://resources.tidal.com/images/emptyimage/160x160.jpg".to_string()),
        );
        assert_eq!(result.unwrap(), Vec::<u8>::new());
    }

    #[test]
    fn fetch_resolves_through_the_generated_loader() {
        let loader = image_loader();
        let path = pollster::block_on(
            loader.ensure_cached("https://example.com/round-trip.jpg".to_string()),
        )
        .unwrap();
        assert!(path.exists());
        std::fs::remove_file(&path).ok();
    }
}
