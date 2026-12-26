use gpui::{
    Context, IntoElement, MouseButton, MouseDownEvent, SharedString, Styled, div, prelude::*, px,
};

use crate::app::AppShell;
use crate::components::badges::{ai_badge, buffering_label};
use crate::components::tooltip::simple_tooltip;
use crate::nav::NavAction;
use crate::player_bar_state::PlayerBarViewModel;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// The bar's left zone: cover, title/artist (both truncating to one line, both
    /// links into the catalog) and the favorite heart. `min_w(220px)` per the brief,
    /// `flex_1` so it and the right zone grow/shrink equally and the centre transport
    /// zone between them stays visually centred regardless of either side's content.
    ///
    /// Right-clicking anywhere in the zone — cover, title, artist, the heart, the empty
    /// space beside them — opens the playing track's context menu
    /// (`open_current_track_menu`), the same menu a track row in a list opens. The left
    /// clicks inside the zone are untouched: gpui only arms `on_click` on a *left*
    /// mouse-down (see `Interactivity::paint`), so the heart, the cover's expand and the
    /// title/artist links never fire from a right-click, and the right-click is free to
    /// bubble up to here from all three.
    pub(crate) fn player_bar_now_playing(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let cover_seed = if vm.has_track {
            vm.title.clone()
        } else {
            "placeholder".to_string()
        };
        let cover_wrapper = div()
            .id("player-bar-cover")
            .w(px(48.0))
            .h(px(48.0))
            .when(vm.has_track, |wrapper| {
                wrapper.child(self.cover(theme, &cover_seed, vm.cover.as_ref(), px(48.0), cx))
            })
            // Nothing loaded: a quiet empty tile, not a generated placeholder cover that
            // reads as a real album.
            .when(!vm.has_track, |wrapper| {
                wrapper.rounded(theme.radius).bg(theme.surface_hover)
            })
            .when(vm.has_track, |wrapper| {
                wrapper
                    .cursor_pointer()
                    .on_click(cx.listener(|this, _event, _window, cx| {
                        this.toggle_now_playing(cx);
                    }))
                    .tooltip(simple_tooltip("Now playing"))
            });

        let album_id = vm.album_id.clone();
        let title = div()
            .id("player-bar-title")
            .min_w(px(0.0))
            .flex_1()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .child(
                div()
                    .min_w(px(0.0))
                    .flex_1()
                    .truncate()
                    .text_color(theme.text)
                    .type_body_strong()
                    .child(vm.title.clone()),
            )
            .when(vm.ai, |row| row.child(ai_badge(theme, "player-bar")))
            // D-30: a stalled/slow-network load otherwise looked identical to nothing
            // happening — Pause showing and a still elapsed time, with no sign of why.
            .when(vm.buffering, |row| row.child(buffering_label(theme)))
            .tooltip(simple_tooltip(vm.title.clone()))
            .when_some(album_id, |title, album_id| {
                title
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.navigate(NavAction::OpenAlbum(album_id.clone()), cx);
                    }))
            });

        let subtitle = self.player_bar_subtitle(theme, vm, cx);
        let favorite = vm
            .track_id
            .clone()
            .map(|id| self.favorite_track_button(theme, &id, &vm.title, "player-bar", cx));

        div()
            .id("player-bar-now-playing")
            .min_w(px(220.0))
            .flex_1()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_current_track_menu(event.position, window, cx);
                }),
            )
            .child(cover_wrapper)
            .child(
                // No `.flex_1()` here: this column must *shrink* (hence `min_w(0)`,
                // already on `title`/`subtitle` themselves) when the row is tight, but
                // must not *grow* to soak up every pixel of this zone's own `flex_1`
                // width when there is slack — growing is what put empty space between
                // the title and the favorite heart, leaving the heart flush against the
                // transport zone's shuffle button instead of next to the title it
                // belongs with.
                div()
                    .flex()
                    .flex_col()
                    .min_w(px(0.0))
                    .child(title)
                    .child(subtitle),
            )
            .children(favorite)
    }

    /// "Artist · Album" (D-35: the row separator everywhere else uses, not "-"): the
    /// artist is a link (`artist_link`, reused verbatim) and so, since D-36, is the
    /// album (`album_link`, same as a track row's own album column).
    fn player_bar_subtitle(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let has_artist = vm.artist_id.is_some();
        let has_album = !vm.album_title.is_empty();
        let artist = vm
            .artist_id
            .clone()
            .map(|id| self.artist_link(theme, &id, SharedString::from(vm.artist.clone()), cx));
        let album = vm
            .album_id
            .clone()
            .map(|id| self.album_link(theme, &id, SharedString::from(vm.album_title.clone()), cx));
        let full_text = if vm.album_title.is_empty() {
            vm.artist.clone()
        } else {
            format!("{} · {}", vm.artist, vm.album_title)
        };
        div()
            .id("player-bar-subtitle")
            .flex()
            .flex_row()
            .items_center()
            .min_w(px(0.0))
            // Not `.truncate()`: its `text_ellipsis()` only has an effect on a single
            // text run, and this row has three children (the artist link, "·", the
            // album link) — confirmed empirically (no "…" appeared at a narrow window).
            // `overflow_hidden` + `whitespace_nowrap` alone still deliver the part
            // that matters, a clipped line instead of a wrapped one; the full text is
            // still a tooltip away.
            .overflow_hidden()
            .whitespace_nowrap()
            .gap(theme.gap_small)
            .text_color(theme.text_muted)
            .type_caption()
            .children(artist)
            .when(has_artist && has_album, |row| row.child("·"))
            .children(album)
            .tooltip(simple_tooltip(full_text))
    }
}
