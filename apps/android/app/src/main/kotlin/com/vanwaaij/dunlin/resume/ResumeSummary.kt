package com.vanwaaij.dunlin.resume

import com.vanwaaij.dunlin.domain.DurationFormat

/**
 * The "Will resume: …" line in Settings > Android Auto and car. Pure, because this one
 * sentence is the only way the owner can check *before* driving that the app remembered
 * what he was listening to — it has to be right, and that is a unit test.
 */
object ResumeSummary {

    const val NOTHING = "Nothing stored"

    /**
     * [signedIn] comes first and overrides a stored session on purpose: with no account
     * the queue on disk cannot be played, so saying "Will resume: …" would be a promise
     * the app cannot keep. The sentence is [ResumePolicy.NOT_SIGNED_IN], the same one the
     * notification and the resume log use.
     */
    fun describe(session: ResumeSession?, ageMs: Long, signedIn: Boolean = true): String {
        if (!signedIn) return ResumePolicy.NOT_SIGNED_IN
        val track = session?.current ?: return NOTHING
        val at = DurationFormat.clock(session.positionMs)
        return "Will resume: ${track.title} — ${track.artist} at $at, saved ${age(ageMs)} ago"
    }

    /** Short and human: "just now", "14 min", "3 h", "2 days". */
    fun age(ms: Long): String {
        val minutes = ms.coerceAtLeast(0) / 60_000
        return when {
            minutes < 1 -> "less than a minute"
            minutes < 60 -> "$minutes min"
            minutes < 60 * 48 -> "${minutes / 60} h"
            else -> "${minutes / (60 * 24)} days"
        }
    }
}
