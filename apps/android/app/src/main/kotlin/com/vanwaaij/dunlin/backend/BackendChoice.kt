package com.vanwaaij.dunlin.backend

/**
 * Which [Backend] the app runs on.
 *
 * Three, not two, and the middle one is the point: `RustFake` is the *Rust* core wired
 * from fakes, so it exercises the whole FFI — the library loading, JNA, the records, the
 * error enum, the player subscription — with no network, no TIDAL account and no audio
 * device. It is what proves the native library works on a particular phone before a
 * single login or stream is involved, and it is the first owner test stage.
 *
 * The default comes from `BuildConfig.BACKEND` (the Gradle property `dunlin.backend`);
 * a debug or staging build can override it in Settings > Developer, which takes effect on
 * the next app start because the backend is built once per process.
 */
enum class BackendChoice(val id: String, val label: String, val summary: String) {
    Fake(
        id = "fake",
        label = "Kotlin fake",
        summary = "In-memory fixtures. No Rust, no network, no sound.",
    ),
    RustFake(
        id = "rustfake",
        label = "Rust core, fake data",
        summary = "The real FFI over Core::fake. Proves the library loads. No network, no sound.",
    ),
    Rust(
        id = "rust",
        label = "Rust core, real TIDAL",
        summary = "Sign in, browse TIDAL and play audio.",
    ),
    ;

    companion object {
        val DEFAULT = Fake

        fun of(id: String?): BackendChoice = entries.firstOrNull { it.id == id } ?: DEFAULT
    }
}
