package com.vanwaaij.dunlin.audio

import android.media.AudioDeviceInfo
import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputKind

/**
 * Which output is playing, from what the platform reports — pure, so the whole decision is
 * unit-tested on the JVM against [RouteDevice] fakes (`AudioDeviceInfo` cannot be built
 * outside the platform).
 *
 * ## The order, and why
 *
 * 1. **The playing `AudioTrack`'s own routed device**, when there is one
 *    ([RoutedOutput], fed by `AudioTrack.getRoutedDevice()`). It is not a guess: it is the
 *    device this track's samples are actually going to, decided by the audio policy
 *    manager after everything — attributes, active communication, a user route override —
 *    has been taken into account. Whenever it is available it wins outright.
 * 2. Otherwise the best of the connected output devices, by [rank]:
 *    automotive bus > Bluetooth / USB > wired > built-in speaker.
 *
 * Bluetooth and USB share the top rank because **a car is one of those two**: Android Auto
 * is a projection protocol, not an audio route — the music leaves the phone over the car's
 * A2DP link or over the USB cable, and the device the system reports is the car's own
 * Bluetooth or USB audio device. So there is nothing special to detect: the car *is* that
 * device, and its name ("VW Discover Media", "Audi MMI") is what the owner recognises in
 * the "Outputs with their own EQ" list. [AudioDeviceInfo.TYPE_BUS] outranks both because it
 * only ever appears on Android Automotive, where the phone *is* the car.
 *
 * Ties inside a rank are broken by the device order the platform gave us, which is stable
 * within one query — a phone with two Bluetooth outputs connected at once is rare enough
 * that "the first one" is a better answer than inventing a second rule.
 */
object OutputRoutes {

    fun kind(type: Int): OutputKind = when (type) {
        AudioDeviceInfo.TYPE_BLUETOOTH_A2DP,
        AudioDeviceInfo.TYPE_BLUETOOTH_SCO,
        AudioDeviceInfo.TYPE_BLE_HEADSET,
        AudioDeviceInfo.TYPE_BLE_SPEAKER,
        AudioDeviceInfo.TYPE_BLE_BROADCAST,
        -> OutputKind.Bluetooth

        AudioDeviceInfo.TYPE_USB_DEVICE,
        AudioDeviceInfo.TYPE_USB_HEADSET,
        AudioDeviceInfo.TYPE_USB_ACCESSORY,
        -> OutputKind.Usb

        AudioDeviceInfo.TYPE_WIRED_HEADSET,
        AudioDeviceInfo.TYPE_WIRED_HEADPHONES,
        AudioDeviceInfo.TYPE_LINE_ANALOG,
        AudioDeviceInfo.TYPE_LINE_DIGITAL,
        AudioDeviceInfo.TYPE_AUX_LINE,
        -> OutputKind.Wired

        AudioDeviceInfo.TYPE_BUILTIN_SPEAKER,
        AudioDeviceInfo.TYPE_BUILTIN_SPEAKER_SAFE,
        AudioDeviceInfo.TYPE_BUILTIN_EARPIECE,
        -> OutputKind.Speaker

        // Android Automotive's own output bus: the phone is the head unit.
        AudioDeviceInfo.TYPE_BUS -> OutputKind.Car

        else -> OutputKind.Other
    }

    /**
     * How strongly a kind of device claims the music when several are connected. Higher
     * wins; see this object's own docs for the reasoning.
     */
    fun rank(type: Int): Int = when (kind(type)) {
        OutputKind.Car -> 4
        OutputKind.Bluetooth, OutputKind.Usb -> 3
        OutputKind.Wired -> 2
        OutputKind.Speaker -> 1
        OutputKind.Other -> 0
    }

    /** One device as the core's [OutputInfo]; `model` is `Build.MODEL` (see [OutputNames]). */
    fun info(device: RouteDevice, model: String?): OutputInfo {
        val kind = kind(device.type)
        return OutputInfo(
            key = OutputNames.key(device.productName, model, kind),
            label = OutputNames.label(device.productName, model, kind),
            kind = kind,
        )
    }

    /**
     * The output to tell the core about: `routed` if the playing track has one, else the
     * highest-ranked of `connected`. Null only when there is nothing at all to report, in
     * which case the core keeps whatever it had (`set_active_output(null)` means "no hint",
     * not "the speaker").
     */
    fun choose(
        connected: List<RouteDevice>,
        routed: RouteDevice? = null,
        model: String? = null,
    ): OutputInfo? {
        routed?.let { return info(it, model) }
        return connected.maxByOrNull { rank(it.type) }?.let { best ->
            // `maxByOrNull` keeps the first of equal ranks, which is the platform's own
            // order — stated here because the tie-break is a decision, not an accident.
            info(best, model)
        }
    }
}
