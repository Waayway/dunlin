// A JVM smoke test for the generated Kotlin bindings: load the HOST x86_64
// libdunlin_ffi.so through JNA, build a fake core, search, play, and read the player
// state back. Nothing here is Android — this host has no device and no emulator — but it
// is the whole UniFFI round trip (constructor, suspend fun, records, enums, error enum)
// executed for real rather than only compiled.
import kotlinx.coroutines.runBlocking
import uniffi.dunlin_ffi.DunlinCore
import uniffi.dunlin_ffi.DunlinException
import uniffi.dunlin_ffi.PlaySource
import uniffi.dunlin_ffi.PlaybackStatus
import uniffi.dunlin_ffi.ShuffleMode
import uniffi.dunlin_ffi.SleepTimer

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
}
