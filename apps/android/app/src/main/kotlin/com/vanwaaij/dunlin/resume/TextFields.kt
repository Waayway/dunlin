package com.vanwaaij.dunlin.resume

/**
 * The escaping both on-disk formats in this package share. A track title may hold any
 * character, including the field separator and a newline, and a line-based format that
 * does not say so is a crash waiting for the first song with a pipe in its name.
 */
internal object TextFields {

    const val SEP = '|'

    fun escape(value: String): String = buildString(value.length) {
        value.forEach { ch ->
            when (ch) {
                '\\' -> append("\\\\")
                SEP -> append("\\b")
                '\n' -> append("\\n")
                '\r' -> append("\\r")
                else -> append(ch)
            }
        }
    }

    fun unescape(value: String): String {
        if (!value.contains('\\')) return value
        val out = StringBuilder(value.length)
        var i = 0
        while (i < value.length) {
            val ch = value[i]
            if (ch != '\\' || i == value.length - 1) {
                out.append(ch)
                i += 1
                continue
            }
            when (val next = value[i + 1]) {
                '\\' -> out.append('\\')
                'b' -> out.append(SEP)
                'n' -> out.append('\n')
                'r' -> out.append('\r')
                else -> out.append(next)
            }
            i += 2
        }
        return out.toString()
    }
}
