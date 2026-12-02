package com.vanwaaij.dunlin.audio

import com.vanwaaij.dunlin.domain.OutputKind
import com.vanwaaij.dunlin.domain.label

/**
 * Whether an `AudioDeviceInfo.getProductName()` is the *output's* name or a stand-in, and
 * what to show and key on when it is a stand-in.
 *
 * **The API 31 problem.** `getProductName()` is documented as the device's name "or the
 * device model if unavailable". For a Bluetooth output that name comes from
 * `BluetoothDevice.getName()`, which since Android 12 (API 31) needs the runtime
 * permission `BLUETOOTH_CONNECT`. Without it the framework has no remote name to give, so
 * `getProductName()` falls back to `Build.MODEL` — this phone, not the car. That is the
 * case this file recognises: a product name equal to the phone's own model (or blank) is
 * **not** a name, it is the absence of one.
 *
 * What we do about it: fall back to the kind's generic label ("Bluetooth"), and key every
 * nameless output of a kind together, so one shared "Bluetooth" profile still works. The
 * equalizer screen — and only the equalizer screen — then offers to ask for
 * `BLUETOOTH_CONNECT`, with the plain reason that it is what lets the car and the
 * headphones keep *separate* curves. Nothing asks for it at app start: it buys a label, and
 * a permission dialog on first launch for a label is how an app gets refused for good.
 */
object OutputNames {

    /**
     * `productName` if it names the output, else null. `model` is `Build.MODEL`, passed in
     * so this stays testable.
     */
    fun usable(productName: String?, model: String?): String? {
        val name = productName?.trim().orEmpty()
        if (name.isEmpty()) return null
        val phone = model?.trim().orEmpty()
        if (phone.isNotEmpty() && name.equals(phone, ignoreCase = true)) return null
        return name
    }

    /** What the Output row shows: the real name, or the kind on its own. */
    fun label(productName: String?, model: String?, kind: OutputKind): String =
        usable(productName, model) ?: kind.label

    /**
     * The `OutputKey` the core stores a profile under. Stable across reconnects because it
     * is built from the name, never from a handle or an address:
     * `bluetooth:<name>` / `usb:<name>` / `wired` / `speaker` / `car`, and the bare
     * `bluetooth` / `usb` when there is no usable name (every nameless device of that kind
     * then shares one profile — see this file's own docs).
     */
    fun key(productName: String?, model: String?, kind: OutputKind): String {
        val prefix = when (kind) {
            OutputKind.Bluetooth -> "bluetooth"
            OutputKind.Usb -> "usb"
            OutputKind.Wired -> return "wired"
            OutputKind.Speaker -> return "speaker"
            OutputKind.Car -> return "car"
            OutputKind.Other -> "other"
        }
        return usable(productName, model)?.let { "$prefix:$it" } ?: prefix
    }
}
