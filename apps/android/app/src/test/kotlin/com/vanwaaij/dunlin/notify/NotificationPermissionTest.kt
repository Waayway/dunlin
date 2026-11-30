package com.vanwaaij.dunlin.notify

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** When the permission is asked for, and what each state says. */
class NotificationPermissionTest {

    @Test
    fun `below api 33 there is no permission to ask for`() {
        assertEquals(
            NotificationAccess.NotNeeded,
            NotificationPermission.stateOf(needsPermission = false, granted = false, wasDenied = true),
        )
    }

    @Test
    fun `granted wins over a remembered denial`() {
        // The user can grant it afterwards in the system settings; the remembered denial
        // must not keep reporting a permission the app now has.
        assertEquals(
            NotificationAccess.Granted,
            NotificationPermission.stateOf(needsPermission = true, granted = true, wasDenied = true),
        )
    }

    @Test
    fun `a remembered denial is a denial`() {
        assertEquals(
            NotificationAccess.Denied,
            NotificationPermission.stateOf(needsPermission = true, granted = false, wasDenied = true),
        )
    }

    @Test
    fun `never asked is its own state`() {
        assertEquals(
            NotificationAccess.NotAsked,
            NotificationPermission.stateOf(needsPermission = true, granted = false, wasDenied = false),
        )
    }

    @Test
    fun `the dialog is shown at the first play and only then`() {
        assertTrue(NotificationPermission.shouldRequest(NotificationAccess.NotAsked, startedPlaying = true))
        assertFalse(NotificationPermission.shouldRequest(NotificationAccess.NotAsked, startedPlaying = false))
    }

    @Test
    fun `a denial is never asked about again, and a grant is never re-asked`() {
        assertFalse(NotificationPermission.shouldRequest(NotificationAccess.Denied, startedPlaying = true))
        assertFalse(NotificationPermission.shouldRequest(NotificationAccess.Granted, startedPlaying = true))
        assertFalse(NotificationPermission.shouldRequest(NotificationAccess.NotNeeded, startedPlaying = true))
    }

    @Test
    fun `the answer maps to granted or denied and nothing else`() {
        assertEquals(NotificationAccess.Granted, NotificationPermission.afterAnswer(granted = true))
        assertEquals(NotificationAccess.Denied, NotificationPermission.afterAnswer(granted = false))
    }

    @Test
    fun `the rationale is one sentence and mentions the lock screen`() {
        assertTrue(NotificationPermission.RATIONALE.contains("lock screen"))
        assertEquals(1, NotificationPermission.RATIONALE.count { it == '.' })
    }

    @Test
    fun `every state has its own sentence, and the denial says playback still works`() {
        val sentences = NotificationAccess.entries.map(NotificationPermission::describe)
        assertEquals(sentences.size, sentences.distinct().size)
        assertTrue(
            NotificationPermission.describe(NotificationAccess.Denied).contains("playback still works"),
        )
    }

    @Test
    fun `the battery line names the normal case as normal`() {
        assertTrue(SystemSettingsLinks.describeBattery(ignoring = false).contains("normal"))
        assertTrue(SystemSettingsLinks.describeBattery(ignoring = true).contains("exempt"))
    }
}
