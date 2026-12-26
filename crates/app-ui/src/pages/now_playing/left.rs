use gpui::{
    Context, IntoElement, MouseButton, MouseDownEvent, Pixels, SharedString, Styled, div,
    prelude::*,
};

use crate::app::AppShell;
use crate::components::badges::{ai_badge, buffering_label, quality_badge};
use crate::nav::NavAction;
use crate::player_bar_state::PlayerBarViewModel;
use crate::theme::Theme;
use crate::theme::type_scale::TypeScaleExt;

impl AppShell {
    /// The view's left column: the big cover, then title (links to the album), artist
    /// (links to the artist), the album name, the quality pill and the favorite heart —
    /// exactly the brief's list, in the brief's order.
    ///
    /// Right-clicking this block opens the playing track's context menu, the same one
    /// the player bar's now-playing zone and every track row open
    /// (`open_current_track_menu`). Only this column carries the handler, so the right
    /// panel beside it is untouched: the lyrics lines keep their click-to-seek, and the
    /// Queue tab's rows keep their own per-track menu.
    pub(crate) fn now_playing_left(
        &mut self,
        theme: &Theme,
        vm: &PlayerBarViewModel,
        cover_size: Pixels,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let cover_seed = if vm.has_track {
            vm.title.clone()
        } else {
            "placeholder".to_string()
        };
        let cover = self.cover(theme, &cover_seed, vm.cover.as_ref(), cover_size, cx);
        let cover_wrapper = div()
            .w(cover_size)
            .h(cover_size)
            .rounded(theme.radius)
            .shadow_lg()
            .child(cover);

        let album_id = vm.album_id.clone();
        let title = div()
            .id("now-playing-title")
            .max_w(cover_size)
            .truncate()
            .text_color(theme.text)
            .type_display()
            .child(vm.title.clone())
            .when_some(album_id, |title, album_id| {
                title
                    .cursor_pointer()
                    .hover(|row| row.text_color(theme.accent))
                    .on_click(cx.listener(move |this, _event, _window, cx| {
                        this.navigate(NavAction::OpenAlbum(album_id.clone()), cx);
                    }))
            });

        let artist = vm
            .artist_id
            .clone()
            .map(|id| self.artist_link(theme, &id, SharedString::from(vm.artist.clone()), cx));
        let has_album = !vm.album_title.is_empty();
        let meta_row = div()
            .max_w(cover_size)
            .truncate()
            .flex()
            .flex_row()
            .items_center()
            .gap(theme.gap_small)
            .text_color(theme.text_muted)
            .type_caption()
            .children(artist)
            .when(vm.artist_id.is_some() && has_album, |row| row.child("·"))
            .when(has_album, |row| row.child(vm.album_title.clone()));

        let favorite = vm
            .track_id
            .clone()
            .map(|id| self.favorite_track_button(theme, &id, &vm.title, "now-playing", cx));
        // D26: a quality badge for nothing loaded would be stating a format that is
        // not actually playing, so the whole badges row — favorite heart included —
        // only appears once there is a real track to describe.
        let badges_row = vm.has_track.then(|| {
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(theme.gap)
                .when(vm.ai, |row| row.child(ai_badge(theme, "now-playing")))
                .child(quality_badge(theme, vm.quality_label.clone()))
                .when(vm.buffering, |row| row.child(buffering_label(theme)))
                .children(favorite)
        });
        let hint = (!vm.has_track).then(|| {
            div()
                .max_w(cover_size)
                .text_color(theme.text_muted)
                .type_body()
                .child("Pick something from your library or search")
        });

        div()
            .id("now-playing-left")
            .flex()
            .flex_col()
            .items_center()
            // The row that places this column next to the right panel (`mod.rs`)
            // stretches both to its own full height rather than centering them as
            // blocks (the right panel needs that height to lay out in at all) — so
            // this column centers its own content vertically within the stretched
            // space instead.
            .justify_center()
            .flex_shrink_0()
            .gap(theme.gap)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.open_current_track_menu(event.position, window, cx);
                }),
            )
            .child(cover_wrapper)
            .child(title)
            .child(meta_row)
            .children(badges_row)
            .children(hint)
    }
}
