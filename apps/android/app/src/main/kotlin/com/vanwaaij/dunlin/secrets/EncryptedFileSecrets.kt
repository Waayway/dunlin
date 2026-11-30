package com.vanwaaij.dunlin.secrets

import java.io.File
import uniffi.dunlin_ffi.DunlinException
import uniffi.dunlin_ffi.SecretStoreCallback

/**
 * `app_core::SecretStore` for Android: the TIDAL refresh token (and anything else the core
 * calls a secret) encrypted with a key the AndroidKeyStore holds, in the app's private
 * files directory.
 *
 * This is phase 8e's Kotlin half. The Rust core asks `app_core::SecretStore` for a value
 * exactly as it does on a desktop; `dunlin-ffi`'s `ForeignSecretStore` turns that into
 * calls on this object.
 *
 * Three rules it keeps:
 * - **Nothing is ever written in plain text.** The file holds a [SecretEnvelope] over a
 *   [SecretCipher]; without the Keystore key it is noise even to this app's own uid.
 * - **Nothing is ever logged.** Not the value, not its length, not a prefix. A failure is
 *   reported by *which operation* failed, never by what it was operating on.
 * - **`get` returns null for "not stored yet", and also for "stored but unreadable".** A
 *   corrupt or un-decryptable blob is deleted and answered as absent, because the app's
 *   response to both is the same (ask the user to sign in) and a hard error here would be
 *   a crash on every start that nothing could clear.
 *
 * File names are the key's hex bytes, not the key itself: a key name is not secret, but a
 * directory listing is visible to a backup agent and there is no reason to put words in it.
 */
internal class EncryptedFileSecrets(
    private val directory: File,
    private val cipher: SecretCipher,
) : SecretStoreCallback {

    override fun get(key: String): String? {
        val file = fileFor(key)
        if (!file.isFile) return null
        val blob = runCatching { file.readBytes() }.getOrNull() ?: return null
        val sealed = SecretEnvelope.decode(blob)
        val plaintext = sealed?.let { runCatching { cipher.open(it.nonce, it.ciphertext) }.getOrNull() }
        if (plaintext == null) {
            // Unreadable is indistinguishable from absent as far as the app is concerned,
            // and leaving it on disk would mean trying and failing again on every start.
            file.delete()
            return null
        }
        return String(plaintext, Charsets.UTF_8)
    }

    override fun set(key: String, value: String) {
        val sealed = try {
            cipher.seal(value.toByteArray(Charsets.UTF_8))
        } catch (error: Throwable) {
            throw failure("encrypt", error)
        }
        val file = fileFor(key)
        val temp = File(file.parentFile, "${file.name}.tmp")
        try {
            file.parentFile?.mkdirs()
            temp.writeBytes(SecretEnvelope.encode(sealed))
            // Rename over the old value: a half-written secret is never readable, and an
            // interrupted write leaves the previous one intact.
            if (!temp.renameTo(file)) {
                temp.copyTo(file, overwrite = true)
                temp.delete()
            }
        } catch (error: Throwable) {
            temp.delete()
            throw failure("store", error)
        }
    }

    override fun delete(key: String) {
        val file = fileFor(key)
        if (file.isFile && !file.delete()) throw failure("delete", null)
    }

    private fun fileFor(key: String): File = File(directory, hex(key.toByteArray(Charsets.UTF_8)))

    /** The message says which step failed and names nothing else: it is safe to log. */
    private fun failure(step: String, error: Throwable?): DunlinException =
        DunlinException.Secret(
            "could not $step the secret: ${error?.let { it::class.java.simpleName } ?: "the file system refused"}",
        )

    private fun hex(bytes: ByteArray): String = buildString(bytes.size * 2) {
        bytes.forEach { byte -> append(HEX[(byte.toInt() shr 4) and 0xF]).append(HEX[byte.toInt() and 0xF]) }
    }

    private companion object {
        const val HEX = "0123456789abcdef"
    }
}
