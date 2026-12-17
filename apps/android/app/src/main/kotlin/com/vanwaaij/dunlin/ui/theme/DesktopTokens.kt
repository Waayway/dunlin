package com.vanwaaij.dunlin.ui.theme

import androidx.compose.ui.graphics.Color

/**
 * The desktop shell's colour tokens, copied value for value from
 * `crates/app-ui/src/theme/{dark,light}.rs` — [Dark] from `dark::palette()`, [Light] from
 * `light::palette()` (phase 20a split the old `theme.rs` into one file per palette; see
 * `docs/design/implementation-20a.md`).
 *
 * These are *the* colours of this app. Phase 9j replaced the Android-only palette that
 * phase 9a invented with the desktop's own, and phase 20a re-coloured both to the owner's
 * approved identity: warm neutrals and the rust accent, from the dunlin's own plumage.
 *
 * Every value is `0xFF` + the Rust `rgb(0x......)` literal: gpui's `rgb` is opaque, so the
 * alpha is ours to add and is always full. `DesktopTokenParityTest` parses the Rust at test
 * time and fails if any pair has drifted, so this file cannot quietly go stale.
 */
object DesktopTokens {
    /** `dark::palette()` — warm near-black neutrals with the rust accent. */
    val Dark = DesktopPalette(
        background = Color(0xFF101214),
        surface = Color(0xFF171A1D),
        surfaceHover = Color(0xFF20252A),
        surfaceActive = Color(0xFF292F35),
        border = Color(0xFF6F7479),
        borderFocus = Color(0xFFE8743B),
        text = Color(0xFFF2EEE7),
        textMuted = Color(0xFFA8A296),
        accent = Color(0xFFE8743B),
        accentText = Color(0xFF1B0D05),
        selection = Color(0xFF5B2D17),
        danger = Color(0xFFF0627A),
        aiBadgeBg = Color(0xFF17313B),
        aiBadgeText = Color(0xFF6BB7D1),
    )

    /**
     * `light::palette()` — a calm, off-white light palette at the same contrast bar as
     * [Dark]. `accent`/`borderFocus` is `#a23d10`, darker than the dark palette's
     * `#e8743b` — `light.rs`'s own comment explains why: the first pass at a light accent,
     * `#b24212`, reached 4.5:1 as text on `surfaceHover` but only 4.13:1 on `surfaceActive`
     * (the selected row), so `#a23d10` is the darkest rust that clears 4.5:1 on both.
     */
    val Light = DesktopPalette(
        background = Color(0xFFF6F3ED),
        surface = Color(0xFFFFFFFF),
        surfaceHover = Color(0xFFECE8DF),
        surfaceActive = Color(0xFFE0DBCF),
        border = Color(0xFF85807A),
        borderFocus = Color(0xFFA23D10),
        text = Color(0xFF1D1A16),
        textMuted = Color(0xFF5C574E),
        accent = Color(0xFFA23D10),
        accentText = Color(0xFFFFFFFF),
        selection = Color(0xFFF1C7AD),
        danger = Color(0xFFB3261E),
        aiBadgeBg = Color(0xFFD6E9F0),
        aiBadgeText = Color(0xFF1E6A84),
    )
}
