package com.vanwaaij.dunlin.images

/**
 * How large a cover a surface wants, in pixels of the *requested variant* — not a layout
 * size (those are all in `ui/theme/Dimens.kt`).
 *
 * The core hands out one URL per item, always the 640 px square
 * (`crates/dunlin-core/src/dto/mod.rs`: `COVER = ImageSize::W640`). 640 px into a 44 dp
 * row is a quarter of a megabyte decoded and thrown away per row; 640 px into the Now
 * Playing art on a 1440 px-wide phone is visibly soft. So each surface says which tier it
 * wants and [CoverUrls.sized] rewrites the URL to the nearest size the CDN serves.
 *
 * The numbers are the CDN's own tiers, so a request is never resized server-side and never
 * 404s: see [CoverKind].
 */
enum class CoverSize(val px: Int) {
    /** A list row's 44 dp thumbnail, and the mini player's 48 dp one. */
    Row(160),

    /** A Home shelf card or a grid cell (150 dp), and a mosaic tile. */
    Card(320),

    /** A detail header (180 dp), and the artwork the notification and the car read. */
    Header(640),

    /** Now Playing, up to 420 dp on a phone and the full width of a tablet pane. */
    Full(1280),
}
