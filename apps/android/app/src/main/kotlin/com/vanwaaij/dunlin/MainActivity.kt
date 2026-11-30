package com.vanwaaij.dunlin

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.compose.runtime.getValue
import androidx.lifecycle.compose.collectAsStateWithLifecycle
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.DunlinApp
import com.vanwaaij.dunlin.ui.theme.DunlinTheme

/**
 * The only Activity. The container is built once per process; the theme follows the
 * setting, which follows the system when it is set to "System".
 */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        val container = AppContainer.from(application)
        setContent {
            val settings by container.settings.state.collectAsStateWithLifecycle()
            DunlinTheme(choice = settings.theme) {
                DunlinApp(container = container)
            }
        }
    }
}
