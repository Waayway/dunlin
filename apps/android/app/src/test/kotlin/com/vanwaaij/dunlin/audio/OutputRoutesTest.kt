package com.vanwaaij.dunlin.audio

import android.media.AudioDeviceInfo
import com.vanwaaij.dunlin.domain.OutputKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * "Which output is playing", decided on the host. [RouteDevice] is why this is possible at
 * all: an `AudioDeviceInfo` has no public constructor, so the choice is written over a
 * value type and the only untested line left is `ActiveOutputs`' own `map` from one to the
 * other.
 *
 * The `AudioDeviceInfo.TYPE_*` constants are Java `static final int`s, so the compiler
 * inlines them and no part of this test touches the Android framework at runtime.
 */
class OutputRoutesTest {

    private val phone = "Pixel 8"

    private fun bluetooth(name: String?) = RouteDevice(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP, name)

    private val wired = RouteDevice(AudioDeviceInfo.TYPE_WIRED_HEADPHONES, "Headphones")
    private val speaker = RouteDevice(AudioDeviceInfo.TYPE_BUILTIN_SPEAKER, phone)
    private val usb = RouteDevice(AudioDeviceInfo.TYPE_USB_HEADSET, "FiiO K3")

    @Test
    fun `every kind of output is recognised`() {
        assertEquals(OutputKind.Bluetooth, OutputRoutes.kind(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP))
        assertEquals(OutputKind.Bluetooth, OutputRoutes.kind(AudioDeviceInfo.TYPE_BLE_HEADSET))
        assertEquals(OutputKind.Usb, OutputRoutes.kind(AudioDeviceInfo.TYPE_USB_DEVICE))
        assertEquals(OutputKind.Usb, OutputRoutes.kind(AudioDeviceInfo.TYPE_USB_HEADSET))
        assertEquals(OutputKind.Wired, OutputRoutes.kind(AudioDeviceInfo.TYPE_WIRED_HEADSET))
        assertEquals(OutputKind.Wired, OutputRoutes.kind(AudioDeviceInfo.TYPE_WIRED_HEADPHONES))
        assertEquals(OutputKind.Speaker, OutputRoutes.kind(AudioDeviceInfo.TYPE_BUILTIN_SPEAKER))
        assertEquals(OutputKind.Car, OutputRoutes.kind(AudioDeviceInfo.TYPE_BUS))
        // Something we have not thought of is Other, never a wrong guess.
        assertEquals(OutputKind.Other, OutputRoutes.kind(AudioDeviceInfo.TYPE_TELEPHONY))
    }

    @Test
    fun `the priority is car, then bluetooth or usb, then wired, then the speaker`() {
        assertTrue(
            OutputRoutes.rank(AudioDeviceInfo.TYPE_BUS) >
                OutputRoutes.rank(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP),
        )
        assertEquals(
            "a car over Android Auto *is* the phone's Bluetooth or USB device",
            OutputRoutes.rank(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP),
            OutputRoutes.rank(AudioDeviceInfo.TYPE_USB_HEADSET),
        )
        assertTrue(
            OutputRoutes.rank(AudioDeviceInfo.TYPE_BLUETOOTH_A2DP) >
                OutputRoutes.rank(AudioDeviceInfo.TYPE_WIRED_HEADPHONES),
        )
        assertTrue(
            OutputRoutes.rank(AudioDeviceInfo.TYPE_WIRED_HEADPHONES) >
                OutputRoutes.rank(AudioDeviceInfo.TYPE_BUILTIN_SPEAKER),
        )
    }

    @Test
    fun `the car wins over the headphones and the speaker when all three are connected`() {
        val chosen = OutputRoutes.choose(
            connected = listOf(speaker, wired, bluetooth("VW Discover Media")),
            model = phone,
        )
        assertEquals("bluetooth:VW Discover Media", chosen?.key)
        assertEquals("VW Discover Media", chosen?.label)
        assertEquals(OutputKind.Bluetooth, chosen?.kind)
    }

    @Test
    fun `the headphones win over the speaker, and the speaker is the floor`() {
        assertEquals("wired", OutputRoutes.choose(listOf(speaker, wired), model = phone)?.key)
        assertEquals("speaker", OutputRoutes.choose(listOf(speaker), model = phone)?.key)
    }

    @Test
    fun `the playing track's own routed device beats the whole connected list`() {
        // The case the brief singles out: the list says "a car is connected", but the audio
        // policy manager has this track on the speaker. The routed device is not a guess.
        val chosen = OutputRoutes.choose(
            connected = listOf(bluetooth("VW Discover Media"), wired),
            routed = speaker,
            model = phone,
        )
        assertEquals("speaker", chosen?.key)
    }

    @Test
    fun `nothing connected is reported as nothing, never as the speaker`() {
        assertNull(OutputRoutes.choose(connected = emptyList()))
    }

    @Test
    fun `a USB DAC keeps its own name and key`() {
        val chosen = OutputRoutes.choose(listOf(speaker, usb), model = phone)
        assertEquals("usb:FiiO K3", chosen?.key)
        assertEquals("FiiO K3", chosen?.label)
    }

    @Test
    fun `a bluetooth output with no usable name falls back to the kind, not to the phone`() {
        // API 31+ without BLUETOOTH_CONNECT: getProductName() answers with Build.MODEL.
        val nameless = OutputRoutes.choose(listOf(bluetooth(phone)), model = phone)
        assertEquals("Bluetooth", nameless?.label)
        assertEquals("every nameless Bluetooth output shares one profile", "bluetooth", nameless?.key)

        // Blank and null are the same case.
        assertEquals("bluetooth", OutputRoutes.choose(listOf(bluetooth("  ")), model = phone)?.key)
        assertEquals("bluetooth", OutputRoutes.choose(listOf(bluetooth(null)), model = phone)?.key)
    }

    @Test
    fun `granting the permission splits the shared bluetooth profile by name`() {
        val before = OutputRoutes.choose(listOf(bluetooth(phone)), model = phone)
        val after = OutputRoutes.choose(listOf(bluetooth("Audi MMI")), model = phone)
        assertTrue(
            "the key has to change, which is why the docs say the shared profile stops applying",
            before?.key != after?.key,
        )
    }

    @Test
    fun `the wired and speaker keys carry no name, so they are stable across devices`() {
        assertEquals("wired", OutputRoutes.info(wired, phone).key)
        assertEquals("speaker", OutputRoutes.info(speaker, phone).key)
        assertEquals("car", OutputRoutes.info(RouteDevice(AudioDeviceInfo.TYPE_BUS, "Head unit"), phone).key)
    }

    @Test
    fun `a name that merely contains the model is still a name`() {
        // "Pixel 8 Buds" is a real product name, not the fallback; only an exact match is.
        assertEquals("Pixel 8 Buds", OutputNames.usable("Pixel 8 Buds", phone))
        assertNull(OutputNames.usable("pixel 8", phone))
    }
}
