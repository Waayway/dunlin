package com.vanwaaij.dunlin.di

import androidx.compose.runtime.Stable
import com.vanwaaij.dunlin.backend.Backend
import com.vanwaaij.dunlin.car.CarLog
import com.vanwaaij.dunlin.playback.BrowseTree
import com.vanwaaij.dunlin.playback.PlaybackEnvironmentHolder
import com.vanwaaij.dunlin.resume.FileResumeStore
import com.vanwaaij.dunlin.resume.ResumeController
import com.vanwaaij.dunlin.resume.ResumeLog
import com.vanwaaij.dunlin.resume.ResumeRecorder
import com.vanwaaij.dunlin.resume.ResumeStore
import java.io.File
import kotlinx.coroutines.CoroutineScope

/**
 * The resume side of the graph, in one object so [AppContainer] stays readable and the
 * service, the settings screen and the activity all share one recorder and one store.
 *
 * One process, one instance: the media service and the UI live in the same process, which
 * is what lets the activity's `onStop` flush the very same recorder the service uses.
 */
@Stable
class CarDeps(
    val log: CarLog,
    val store: ResumeStore,
    val recorder: ResumeRecorder,
    val controller: ResumeController,
    val resumeLog: ResumeLog,
    val browseTree: BrowseTree,
    val environment: PlaybackEnvironmentHolder,
) {
    companion object {

        fun build(
            backend: Backend,
            settings: SettingsStore,
            filesDir: File,
            scope: CoroutineScope,
            log: CarLog,
            clock: () -> Long = System::currentTimeMillis,
        ): CarDeps {
            val dir = File(filesDir, "resume")
            val store: ResumeStore = FileResumeStore(dir, log)
            val resumeLog = ResumeLog(File(dir, "resume-log"), log)
            val environment = PlaybackEnvironmentHolder()
            return CarDeps(
                log = log,
                store = store,
                recorder = ResumeRecorder(backend, store, scope, clock, log),
                controller = ResumeController(
                    backend = backend,
                    store = store,
                    settings = { settings.current.resume },
                    environment = environment,
                    resumeLog = resumeLog,
                    clock = clock,
                    log = log,
                ),
                resumeLog = resumeLog,
                browseTree = BrowseTree(backend, store, log),
                environment = environment,
            )
        }
    }
}
