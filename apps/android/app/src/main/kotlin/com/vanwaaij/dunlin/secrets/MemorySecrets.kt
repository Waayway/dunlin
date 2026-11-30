package com.vanwaaij.dunlin.secrets

import uniffi.dunlin_ffi.SecretStoreCallback

/**
 * A secret store that forgets everything when the process ends.
 *
 * It exists for the one case where [KeystoreCipher] cannot be built — an `AndroidKeyStore`
 * provider that is absent or broken. `DunlinCore.real` requires *a* store, and the choice
 * is between refusing to start and starting with a session the user has to re-create next
 * time. Starting wins: the owner can sign in and play music, Diagnostics says the Keystore
 * was unavailable, and nothing is written to disk in clear text — which a file-backed
 * fallback would have been.
 */
internal class MemorySecrets : SecretStoreCallback {

    private val values = HashMap<String, String>()

    @Synchronized
    override fun get(key: String): String? = values[key]

    @Synchronized
    override fun set(key: String, value: String) {
        values[key] = value
    }

    @Synchronized
    override fun delete(key: String) {
        values.remove(key)
    }
}
