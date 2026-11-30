package com.vanwaaij.dunlin

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import com.vanwaaij.dunlin.di.AppContainer
import com.vanwaaij.dunlin.ui.theme.DunlinTheme

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val container = AppContainer.from(application)
        setContent { DunlinTheme { Surface { Text(container.settings.current.quality.label) } } }
    }
}
