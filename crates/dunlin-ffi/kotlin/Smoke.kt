// A JVM smoke test for the generated Kotlin bindings: load the HOST x86_64
// libdunlin_ffi.so through JNA, build a fake core, search, play, and read the player
// state back. Nothing here is Android — this host has no device and no emulator — but it
// is the whole UniFFI round trip (constructor, suspend fun, records, enums, error enum)
// executed for real rather than only compiled.
import kotlinx.coroutines.runBlocking
import uniffi.dunlin_ffi.CoreConfig
import uniffi.dunlin_ffi.DunlinCore
import uniffi.dunlin_ffi.DunlinException
import uniffi.dunlin_ffi.PcmSinkCallback
import uniffi.dunlin_ffi.PlaySource
import uniffi.dunlin_ffi.PlaybackStatus
import uniffi.dunlin_ffi.Quality
import uniffi.dunlin_ffi.SecretStoreCallback
import uniffi.dunlin_ffi.ShuffleMode
import uniffi.dunlin_ffi.SinkException
import uniffi.dunlin_ffi.SleepTimer
import uniffi.dunlin_ffi.checkPcmSink
import java.nio.file.Files

fun check(what: String, ok: Boolean) {
    println(if (ok) "  ok    $what" else "  FAIL  $what")
    if (!ok) throw AssertionError(what)
}

fun main() = runBlocking {
    val core = DunlinCore.fake(1_700_000_000UL)
    println("DunlinCore.fake built through JNA")

    val home = core.home()
    check("home() returned ${home.shelves.size} shelves", home.shelves.isNotEmpty())

    val album = core.album("album-amber-static")
    check("album() returned ${album.tracks.size} tracks of \"${album.album.title}\"", album.tracks.size == 5)

    val search = core.search("Tape Hiss")
    val aiTrack = search.tracks.firstOrNull { it.title == "Tape Hiss" }
    check("search() still returns the AI track (D4)", aiTrack != null && aiTrack.ai)

    // The typed error, as Kotlin sees it: an exception the adapter catches.
    var refusal: String? = null
    try {
        core.play(PlaySource.SingleTrack(aiTrack!!.id))
    } catch (error: DunlinException.AiTrackBlocked) {
        refusal = error.message
    }
    check("play() of an AI track throws AiTrackBlocked: \"$refusal\"", refusal != null)

    core.play(PlaySource.Album("album-amber-static", null))
    var state = core.playerState()
    check("play() of an album is Playing \"${state.current?.title}\"", state.status == PlaybackStatus.PLAYING)
    check("the context queue holds the other ${state.contextQueue.size}", state.contextQueue.size == 4)
    check("the entry ids are slots: ${state.contextQueue.map { it.entryId }}", state.contextQueue[0].entryId == "c:1")

    core.setShuffle(ShuffleMode.TRACKS)
    core.setVolumePosition(0.4f)
    core.setSleepTimer(SleepTimer.After(30u))
    state = core.playerState()
    check("shuffle is ${state.shuffle}", state.shuffle == ShuffleMode.TRACKS)
    check("the volume position reads back as ${state.volumePosition}", Math.abs(state.volumePosition - 0.4f) < 1e-3)
    check("the sleep timer is ${state.sleepTimer}", state.sleepTimer == SleepTimer.After(30u))

    core.pause()
    check("pause() is Paused", core.playerState().status == PlaybackStatus.PAUSED)

    check("lyrics() answers", core.lyrics(album.tracks[0].id).trackId == album.tracks[0].id)
    check("library() answers", core.library().playlists.isNotEmpty())
    check("history() answers", core.history().isNotEmpty())
    check("allowAiTracks() is off out of the box", !core.allowAiTracks())

    println("JVM smoke test: every call above ran against the real Rust library")
    phase9g()
}

// ---------------------------------------------------------------------------------------
// Phase 9g: the real constructor, and a PCM sink implemented in Kotlin.
//
// Still nothing Android here. What this adds is the two halves of the real wiring that can
// be executed on a build host: `real()` assembling against a secret store and a sink that
// are both Kotlin objects, and the engine's sink contract being satisfied by Kotlin code
// receiving real float samples over the C ABI.
// ---------------------------------------------------------------------------------------

/// The Kotlin side of `SecretStoreCallback`, in memory. The real one is Keystore-backed
/// (phase 9e); this is the shape, so the round trip is exercised without a device.
class MemorySecrets : SecretStoreCallback {
    private val values = HashMap<String, String>()
    var reads = 0
        private set

    override fun `get`(key: String): String? {
        reads += 1
        return values[key]
    }

    override fun `set`(key: String, value: String) {
        values[key] = value
    }

    override fun delete(key: String) {
        values.remove(key)
    }
}

/// A `PcmSinkCallback` that behaves like a small-buffered `AudioTrack` with a
/// non-blocking write: it takes a bounded number of samples per call and makes Rust come
/// back for the rest.
class RecordingSink(private val chunk: Int) : PcmSinkCallback {
    var opened: Pair<UInt, UShort>? = null
        private set
    var samples = 0L
        private set
    var closes = 0
        private set
    var peak = 0.0f
        private set

    override fun open(sampleRate: UInt, channels: UShort) {
        opened = Pair(sampleRate, channels)
    }

    override fun write(samples: List<Float>): UInt {
        val accepted = minOf(chunk, samples.size)
        for (index in 0 until accepted) {
            val value = Math.abs(samples[index])
            if (value > peak) peak = value
        }
        this.samples += accepted.toLong()
        return accepted.toUInt()
    }

    override fun latencyMs(): UInt = 12u

    override fun release() {
        closes += 1
    }
}

/// A sink that throws, which is the case the Rust side must survive: UniFFI turns this
/// into `SinkError::Callback` rather than letting it reach the engine thread as a panic.
class ThrowingSink : PcmSinkCallback {
    override fun open(sampleRate: UInt, channels: UShort) {}

    override fun write(samples: List<Float>): UInt =
        throw IllegalStateException("AudioTrack is uninitialized")

    override fun latencyMs(): UInt = 0u

    override fun release() {}
}

/// The same for the two methods that look infallible. They are `Result` on the Rust side
/// precisely so that this is survivable: an exception out of an infallible UniFFI callback
/// method has nowhere to go but a panic on the audio thread.
class ThrowingTeardownSink : PcmSinkCallback {
    override fun open(sampleRate: UInt, channels: UShort) {}

    override fun write(samples: List<Float>): UInt = samples.size.toUInt()

    override fun latencyMs(): UInt = throw IllegalStateException("getTimestamp on a released track")

    override fun release() = throw IllegalStateException("release of a released track")
}

fun phase9g() {
    // --- a Kotlin PCM sink, receiving real samples from Rust ---
    val sink = RecordingSink(chunk = 480)
    val stats = checkPcmSink(sink, 48_000u, 2u, 2_000u)
    check("the sink was opened at ${sink.opened}", sink.opened == Pair(48_000u, 2.toUShort()))
    check("Kotlin received ${sink.samples} samples", sink.samples == 4_000L)
    check("every sample arrived (stats agree: ${stats.samplesAccepted})", stats.samplesAccepted == 4_000UL)
    check("back-pressure was respected: ${stats.shortWrites} short writes", stats.shortWrites > 0UL)
    check("the samples are floats in -1..1 (peak ${sink.peak})", sink.peak > 0.0f && sink.peak <= 1.0f)
    check("the sink was closed once", sink.closes == 1)
    check("no errors were counted", stats.errors == 0UL && stats.lastError == null)

    // --- a sink that throws: a typed error, not a crash ---
    val thrown = checkPcmSink(ThrowingSink(), 44_100u, 2u, 500u)
    check("a thrown exception is counted (${thrown.errors})", thrown.errors == 1UL)
    check(
        "and its message survives: \"${thrown.lastError}\"",
        thrown.lastError?.contains("AudioTrack is uninitialized") == true,
    )

    val teardown = checkPcmSink(ThrowingTeardownSink(), 44_100u, 2u, 500u)
    check(
        "latencyMs() and release() may throw too: ${teardown.errors} counted, ${teardown.samplesAccepted} samples still played",
        teardown.errors == 2UL && teardown.samplesAccepted == 1_000UL,
    )

    // --- DunlinCore.real, against Kotlin's own secret store and sink ---
    val dir = Files.createTempDirectory("dunlin-smoke")
    val secrets = MemorySecrets()
    val config = CoreConfig(
        filesDir = dir.resolve("files").toString(),
        cacheDir = dir.resolve("cache").toString(),
        audioCacheDir = dir.resolve("audio-cache-dir").toString(),
        appVersion = "0.0.0-smoke",
        deviceName = "a JVM with no phone",
        defaultQuality = Quality.LOSSLESS,
        allowAiTracks = false,
    )
    val real = DunlinCore.real(config, secrets, RecordingSink(chunk = 64))
    val info = real.info()!!
    check("real() came up: ${info.appVersion} on \"${info.deviceName}\"", info.appVersion == "0.0.0-smoke")
    check("the settings file is persisted", info.settingsPersisted)
    check("the history database opened", info.historyPersisted)
    check("the cover cache opened", info.imagesCached)
    check("the TLS roots are the ${info.tlsRootStore} store", info.tlsRootStore == "platform")
    check("it asked the Kotlin secret store for a session (${secrets.reads} read(s))", secrets.reads > 0)
    check("nothing has played, so the sink is untouched", real.audioSinkStats().opens == 0UL)

    // A bad directory degrades; it does not throw and it does not lie about it.
    val bad = dir.resolve("a-file")
    Files.write(bad, "not a directory".toByteArray())
    val degraded = DunlinCore.real(
        CoreConfig(
            filesDir = bad.toString(),
            cacheDir = dir.resolve("cache2").toString(),
            audioCacheDir = dir.resolve("audio-cache-dir2").toString(),
            appVersion = "0.0.0-smoke",
            deviceName = "a JVM with no phone",
            defaultQuality = Quality.LOSSLESS,
            allowAiTracks = false,
        ),
        MemorySecrets(),
        RecordingSink(chunk = 64),
    ).info()!!
    check("a file as filesDir: settings are not persisted", !degraded.settingsPersisted)
    check("a file as filesDir: no history database", !degraded.historyPersisted)
    check("and the cache directory still worked", degraded.imagesCached)

    println("JVM smoke test (phase 9g): the real constructor and a Kotlin PCM sink both ran")
}
