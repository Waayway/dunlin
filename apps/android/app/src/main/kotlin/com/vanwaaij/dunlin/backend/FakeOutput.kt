package com.vanwaaij.dunlin.backend

/**
 * Settings > Developer > **Pretend output**: which output the Kotlin fake reports as
 * playing, so the per-output equalizer can be walked through without a car and without a
 * pair of headphones (debug builds only, the same gate every other developer switch uses —
 * `com.vanwaaij.dunlin.perf.showDeveloperTools`).
 *
 * Only the Kotlin fake obeys it. On `rust` and `rustfake` the route is the real one,
 * reported by `playback.ActiveOutputs` from the platform's own `AudioManager` callback, and
 * a switch that fought it would be a second writer of live state.
 */
enum class FakeOutput(val id: String, val label: String, val summary: String) {
    None("none", "Nothing", "No output reported: the equalizer screen shows \"not known yet\"."),
    Car("car", "Car (Bluetooth)", "A Bluetooth output named like a head unit, key bluetooth:Car (Bluetooth)."),
    Headphones("wired", "Headphones (wired)", "A wired output, key wired."),
    ;

    companion object {
        val DEFAULT = None

        fun of(id: String): FakeOutput = entries.firstOrNull { it.id == id } ?: DEFAULT
    }
}
