package com.vanwaaij.dunlin.ui.screens.equalizer

import com.vanwaaij.dunlin.domain.OutputInfo
import com.vanwaaij.dunlin.domain.OutputKind
import com.vanwaaij.dunlin.domain.label

/**
 * Whether this screen should offer to ask for `BLUETOOTH_CONNECT`, and what it says when
 * it does.
 *
 * The permission buys exactly one thing: the Bluetooth output's *name*. Without it
 * `AudioDeviceInfo.getProductName()` has no remote name to give on API 31+ and answers with
 * this phone's model, so `com.vanwaaij.dunlin.audio.OutputNames` treats the output as
 * nameless, shows it as plain "Bluetooth" and keys every nameless Bluetooth output
 * together. One shared Bluetooth profile still works; what it cannot do is tell the car
 * from the headphones, which is the owner's whole request.
 *
 * So the offer appears **here and nowhere else**, only when it would change something, and
 * it says what it is for. Nothing asks at app start: a permission dialog on first launch,
 * for a label, is how an app gets refused permanently.
 */
object EqOutputNaming {

    /**
     * True when the live output is Bluetooth and has no name of its own — the only case
     * where granting the permission changes what is on screen. A wired, USB or built-in
     * output is never name-gated, and a Bluetooth output that already has a name means the
     * permission is either granted or not needed on this Android version.
     */
    fun canAskFor(output: OutputInfo?): Boolean {
        val info = output ?: return false
        return info.kind == OutputKind.Bluetooth && info.label == OutputKind.Bluetooth.label
    }

    const val TITLE = "Name this Bluetooth output"

    const val BODY =
        "Android only tells Dunlin the name of a Bluetooth output — your car, your " +
            "headphones — if you allow it to see nearby devices. Without it they all " +
            "arrive as plain \"Bluetooth\" and share one equalizer. Allowing it lets each " +
            "one keep its own curve. Dunlin never scans for devices and never connects to " +
            "one; it only reads the name of the output already playing."

    const val BUTTON = "Allow device names"
}
