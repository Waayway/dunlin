package com.vanwaaij.dunlin.audio

import com.vanwaaij.dunlin.domain.OutputInfo
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Which output the app has told the core is playing, so the equalizer screen can show it.
 *
 * It exists because the knowledge only flows one way: `Backend.setActiveOutput` is a
 * *hint from Kotlin to Rust* (the platform is the only thing that can say "A2DP to VW
 * Discover Media"), and the core's `PlayerSnapshot` carries no `current_output` field back
 * over the FFI. So the side that knows keeps the answer: `playback.ActiveOutputs` reports
 * here in the same breath as it tells the core, and the screen collects it.
 *
 * App-scoped — one instance on [com.vanwaaij.dunlin.di.AppContainer] — because the writer
 * is the media service and the reader is a screen that may not exist yet. Null means "not
 * known", never "the speaker": nothing has reported a route, which is what the screen says
 * in as many words.
 */
class ActiveOutputState {

    private val _state = MutableStateFlow<OutputInfo?>(null)

    val state: StateFlow<OutputInfo?> = _state.asStateFlow()

    val current: OutputInfo? get() = _state.value

    fun report(output: OutputInfo?) {
        _state.value = output
    }
}
