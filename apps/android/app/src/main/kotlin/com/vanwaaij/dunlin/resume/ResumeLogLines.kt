package com.vanwaaij.dunlin.resume

/**
 * One [ResumeLogEntry] as the line the settings screen shows. Pure, so the mapping from a
 * controller package name to something the owner recognises is a unit test and not a
 * guess: `com.google.android.projection.gearhead` means Android Auto, and seeing that word
 * in the log is how he will know the car really did ask.
 */
object ResumeLogLines {

    fun headline(entry: ResumeLogEntry): String =
        "${time(entry.atEpochMs)} · ${who(entry.requestedBy)} · ${entry.verdict}"

    fun who(packageName: String): String = when (packageName) {
        "com.google.android.projection.gearhead" -> "Android Auto"
        "com.google.android.projection.gearhead.emulator" -> "Android Auto (desktop head unit)"
        "com.android.systemui" -> "System media controls"
        "com.android.bluetooth", "com.google.android.bluetooth" -> "Bluetooth media button"
        "com.google.android.googlequicksearchbox" -> "Assistant"
        ResumeLogEntry.SELF -> "Test resume now"
        else -> packageName
    }

    /**
     * `HH:MM` in UTC, computed by hand: a `SimpleDateFormat` would pull in a locale and a
     * time zone, and the point of the line is ordering, not wall-clock precision. The full
     * epoch value stays in the stored file for anyone who needs it.
     */
    fun time(epochMs: Long): String {
        val totalMinutes = epochMs / 60_000
        val minutes = totalMinutes % 60
        val hours = (totalMinutes / 60) % 24
        return "${pad(hours)}:${pad(minutes)} UTC"
    }

    private fun pad(value: Long) = if (value < 10) "0$value" else value.toString()
}
