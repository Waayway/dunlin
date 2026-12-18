package com.vanwaaij.dunlin.backend.rust

import android.content.Context
import android.os.Build
import com.vanwaaij.dunlin.BuildConfig
import com.vanwaaij.dunlin.di.Settings
import uniffi.dunlin_ffi.CoreConfig

/**
 * What the platform tells the core about itself. Seven values, every one of them the
 * platform's to answer and none of them a secret — the TIDAL session comes out of the
 * `SecretStoreCallback` the constructor also takes, so no token ever crosses as a config
 * field.
 *
 * **The TIDAL client id and secret are not here, and nothing in this app supplies them.**
 * `tidlers` carries them as compiled-in constants, so they are inside
 * `libdunlin_ffi.so` exactly as they are inside the desktop binary (phase 9g report, §6).
 * There is no Gradle property, no `local.properties` entry, no `BuildConfig` field and no
 * environment variable to set, and this build needs none for `-Pdunlin.backend=rust`.
 */
internal object CoreConfigs {

    fun of(context: Context, settings: Settings): CoreConfig = CoreConfig(
        filesDir = context.filesDir.absolutePath,
        cacheDir = context.cacheDir.absolutePath,
        // The local track cache (D17/phase 22b) is durable, unlike `cacheDir`, and kept
        // out of the OS's own backup rather than riding along with the settings file and
        // the play history in `filesDir`.
        audioCacheDir = context.noBackupFilesDir.absolutePath,
        appVersion = "${BuildConfig.VERSION_NAME} (${BuildConfig.BUILD_TYPE})",
        deviceName = deviceName(),
        // First run only: the core persists the choice and every later start reads the
        // saved one, so this cannot reset a quality the owner picked.
        defaultQuality = EnumMapping.quality(settings.quality),
        allowAiTracks = settings.allowAiTracks,
    )

    /**
     * `Build.MODEL` is reported in Diagnostics and never sent to TIDAL (`tidlers` owns the
     * user agent and its device-code flow carries no device name). It is `null` in a JVM
     * unit test, where the Android framework is a stub.
     */
    private fun deviceName(): String =
        listOfNotNull(Build.MANUFACTURER, Build.MODEL)
            .filter { it.isNotBlank() }
            .joinToString(" ")
            .ifBlank { "an Android device" }
}
