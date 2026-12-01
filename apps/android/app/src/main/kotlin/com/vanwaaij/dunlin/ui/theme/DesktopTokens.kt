package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.graphics.Color

/**
 * The desktop shell's colour tokens, copied value for value from
 * `crates/app-ui/src/theme.rs` — [Dark] from `Theme::dark()` (theme.rs:142-158), [Light]
 * from `Theme::light()` (theme.rs:212-226).
 *
 * These are *the* colours of this app. Phase 9j replaced the Android-only palette that
 * phase 9a invented (a muted blue-grey on 0xFF0E0F12) with these, because the owner wants
 * one product in two places, not two products that merely share a name.
 *
 * Every value is `0xFF` + the Rust `rgb(0x......)` literal: gpui's `rgb` is opaque, so the
 * alpha is ours to add and is always full. `DesktopTokenParityTest` parses theme.rs at test
 * time and fails if any pair has drifted, so this file cannot quietly go stale.
 */
object DesktopTokens {
    /** `Theme::dark()` — "a near-black shell with a bright cyan-blue accent" (theme.rs:140). */
    val Dark = DesktopPalette(
        background = Color(0xFF121212),
        surface = Color(0xFF181818),
        surfaceHover = Color(0xFF242424),
        surfaceActive = Color(0xFF2A2A2A),
        border = Color(0xFF686868),
        borderFocus = Color(0xFF3BA7E0),
        text = Color(0xFFF2F2F2),
        textMuted = Color(0xFF9A9A9A),
        accent = Color(0xFF3BA7E0),
        accentText = Color(0xFF061219),
        selection = Color(0xFF1D4F6B),
        danger = Color(0xFFE05A4F),
        aiBadgeBg = Color(0xFF15314A),
        aiBadgeText = Color(0xFF8FD0F5),
    )

    /** `Theme::light()` — "a calm, off-white light palette at the same contrast bar" (theme.rs:210). */
    val Light = DesktopPalette(
        background = Color(0xFFF4F4F2),
        surface = Color(0xFFFFFFFF),
        surfaceHover = Color(0xFFE9E9E6),
        surfaceActive = Color(0xFFDEDEDE),
        border = Color(0xFF8A8A8A),
        borderFocus = Color(0xFF0F6FA3),
        text = Color(0xFF1C1C1A),
        textMuted = Color(0xFF5A5A57),
        accent = Color(0xFF0F6FA3),
        accentText = Color(0xFFFFFFFF),
        selection = Color(0xFF9ECBEA),
        danger = Color(0xFF9C2B22),
        aiBadgeBg = Color(0xFFD7EAF7),
        aiBadgeText = Color(0xFF0A5A82),
    )
}
