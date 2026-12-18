package com.vanwaaij.dunlin.domain

/** The local track cache's size, formatted the same way everywhere (D17/phase 22b). */
object ByteFormat {

    private const val KB = 1024.0
    private const val MB = KB * 1024.0
    private const val GB = MB * 1024.0

    /**
     * "empty", "200 kB", "5 MB", "2.0 GB" — mirrors the desktop's own
     * `app_ui::settings_action::human_bytes` so the two sides read the same way.
     */
    fun human(bytes: Long): String {
        val value = bytes.coerceAtLeast(0).toDouble()
        return when {
            value >= GB -> "%.1f GB".format(value / GB)
            value >= MB -> "%.0f MB".format(value / MB)
            value > 0.0 -> "%.0f kB".format((value / KB).coerceAtLeast(1.0))
            else -> "empty"
        }
    }
}
