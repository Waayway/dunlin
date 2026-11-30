package com.vanwaaij.dunlin.resume

/**
 * Durable "what to resume" storage. The implementation in this phase is a file in the
 * app's internal storage ([FileResumeStore]); the shared Rust core replaces it later
 * without the service, the recorder or the policy noticing.
 *
 * Contract:
 * - nothing throws: a missing, truncated or corrupt store reads as `null`;
 * - [read] never touches the network and is safe to call on a cold process start;
 * - [writePosition] is the cheap write (a handful of bytes) that runs every few seconds
 *   while playing; [write] is the heavy one and only runs when the queue itself changes;
 * - [clear] happens on explicit logout or "Clear listening state", never on its own.
 */
interface ResumeStore {

    suspend fun read(): ResumeSession?

    suspend fun write(session: ResumeSession)

    /** Updates only the position (and the "last played" time) of the stored session. */
    suspend fun writePosition(positionMs: Long, atEpochMs: Long)

    suspend fun clear()
}
