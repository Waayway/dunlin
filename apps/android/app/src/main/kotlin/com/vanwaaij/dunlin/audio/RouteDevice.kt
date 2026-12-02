package com.vanwaaij.dunlin.audio

/**
 * The three things this app reads off an `AudioDeviceInfo`, as a plain value.
 *
 * It exists so [OutputRoutes] can be a pure function with JVM unit tests: an
 * `AudioDeviceInfo` cannot be constructed outside the platform (no public constructor, no
 * builder), so a test of the *choice* would otherwise need a device. `ActiveOutputs` is the
 * only place that turns the real thing into one of these.
 *
 * @param type one of `android.media.AudioDeviceInfo.TYPE_*`.
 * @param productName `AudioDeviceInfo.getProductName()`, which is **not** always the name
 *   of the remote device: on API 31+ a Bluetooth device's own name needs
 *   `BLUETOOTH_CONNECT`, and without it the platform answers with this phone's model
 *   instead. [OutputNames] is what decides whether a name is usable.
 */
data class RouteDevice(
    val type: Int,
    val productName: String? = null,
)
