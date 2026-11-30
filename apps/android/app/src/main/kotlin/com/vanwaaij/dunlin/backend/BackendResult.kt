package com.vanwaaij.dunlin.backend

/**
 * Every [Backend] call answers with one of these; nothing ever throws into the UI. That is
 * the contract that lets a screen render loading, empty and error states without knowing
 * whether it is talking to the fake or to the Rust core across the FFI.
 *
 * [Loading] exists so a Flow of results can report "still working" without a second
 * nullable field; suspend functions return [Ok] or [Failed].
 */
sealed interface BackendResult<out T> {
    data object Loading : BackendResult<Nothing>

    data class Ok<T>(val value: T) : BackendResult<T>

    /** [message] is shown to the user as-is: the backend owns the wording. */
    data class Failed(val message: String) : BackendResult<Nothing>
}

inline fun <T, R> BackendResult<T>.map(transform: (T) -> R): BackendResult<R> = when (this) {
    is BackendResult.Ok -> BackendResult.Ok(transform(value))
    is BackendResult.Failed -> this
    BackendResult.Loading -> BackendResult.Loading
}

fun <T> BackendResult<T>.valueOrNull(): T? = (this as? BackendResult.Ok)?.value
