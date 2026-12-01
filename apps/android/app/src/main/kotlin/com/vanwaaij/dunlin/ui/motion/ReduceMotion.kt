package com.vanwaaij.dunlin.ui.motion

import android.provider.Settings as SystemSettings
import androidx.compose.ui.MotionDurationScale
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.platform.LocalContext
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.compose.LocalLifecycleOwner
import androidx.lifecycle.compose.currentStateAsState

/**
 * The app's own "Reduce motion" switch (Settings, default off), provided once in
 * `MainActivity` so every animation can read it without being handed it.
 *
 * It is deliberately *not* the same thing as the system's animator duration scale, which
 * Compose already applies to every spec in [Motion]: this is the switch for someone whose
 * phone still animates but who does not want *this* app's springs and loops. When it is on,
 * springs become [Motion.Tween.instant] and every ambient loop stops.
 */
val LocalReduceMotion = staticCompositionLocalOf { false }

/**
 * The system animator duration scale, which is 0 when the owner has turned animations off
 * in Developer options or in Accessibility.
 *
 * Read from the composition's own coroutine context first, because that is the value
 * Compose itself divides its durations by — if Compose is scaling, this is the number it is
 * scaling with. `Settings.Global` is the fallback for a composition that carries no scale
 * element (a test, a preview), and is the platform's ground truth either way.
 */
@Composable
fun systemAnimationScale(): Float {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current
    return remember(scope, context) {
        scope.coroutineContext[MotionDurationScale]?.scaleFactor
            ?: SystemSettings.Global.getFloat(
                context.contentResolver,
                SystemSettings.Global.ANIMATOR_DURATION_SCALE,
                1f,
            )
    }
}

/**
 * Whether an ambient loop — the equalizer bars, a shimmer, a breathing illustration — may
 * run here and now. Three reasons it may not, and all three are in the brief:
 *
 * 1. "Reduce motion" is on, or the system animator scale is 0 ("remove animations").
 * 2. The app is not resumed. A loop that keeps ticking behind the launcher is a loop that
 *    costs battery for nobody; `Lifecycle.currentStateAsState` is what notices.
 * 3. The item is off screen — which needs no code: every loop in this app is drawn by a
 *    composable inside a `LazyColumn`/`LazyRow` or inside a skeleton that is removed when
 *    the content arrives, so scrolling it away disposes it and cancels the coroutine that
 *    was driving it. The loops that are *not* in a lazy list (Now Playing's cover) are
 *    only composed while their screen is.
 */
@Composable
fun ambientMotionAllowed(): Boolean {
    val reduce = LocalReduceMotion.current
    val scale = systemAnimationScale()
    val lifecycle by LocalLifecycleOwner.current.lifecycle.currentStateAsState()
    return !reduce && scale > 0f && lifecycle.isAtLeast(Lifecycle.State.RESUMED)
}
