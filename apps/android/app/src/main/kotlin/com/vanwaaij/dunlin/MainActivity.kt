package com.vanwaaij.dunlin

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.DunlinApp
import com.vanwaaij.dunlin.ui.LocalCoverLoader
import com.vanwaaij.dunlin.ui.motion.LocalReduceMotion
import com.vanwaaij.dunlin.ui.theme.DunlinTheme

/**
 * The only Activity. The container is built once per process; the theme follows the
 * setting, which follows the system when it is set to "System".
 */
class MainActivity : ComponentActivity() {

    private val container: AppContainer get() = AppContainer.from(application)

    /**
     * The last cheap chance to write the listening state down before the system is free to
     * kill the process. The recorder coalesces, so this costs one small file write.
     */
    override fun onStop() {
        super.onStop()
        container.car.recorder.flush("activity stopped")
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val container = this.container
        setContent {
            val settings by container.settings.state.collectAsStateWithLifecycle()
            // The cover loader is provided here, outside the theme and outside the sign-in
            // gate, because it is a property of the process and not of a screen: every
            // `CoverArt` in the app reads it, including the ones on the login screen's
            // shell once a session appears.
            // "Reduce motion" is provided beside it, and for the same reason: every
            // animation in the app reads it, including the ones on the sign-in screen, and
            // nothing should have to be handed it as a parameter.
            CompositionLocalProvider(
                LocalCoverLoader provides container.covers,
                LocalReduceMotion provides settings.reduceMotion,
            ) {
                DunlinTheme(choice = settings.theme) {
                    DunlinApp(container = container)
                }
            }
        }
    }
}
