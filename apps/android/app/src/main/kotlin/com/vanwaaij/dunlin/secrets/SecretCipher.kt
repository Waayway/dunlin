package com.vanwaaij.dunlin.secrets

/**
 * Authenticated encryption of one small value, as the one thing that cannot be tested on
 * the JVM: the real implementation is [KeystoreCipher], whose key lives inside the
 * AndroidKeyStore and never exists as bytes in this process.
 *
 * Everything *around* it — the envelope, the versioning, the file layout, what happens to
 * a corrupt blob — is behind this interface precisely so it can be tested with a fake.
 */
internal interface SecretCipher {

    /** A fresh nonce every call. Reusing one with AES-GCM loses the key, not just the value. */
    fun seal(plaintext: ByteArray): Sealed

    /** Null when the blob does not authenticate: a wrong key, or a tampered file. */
    fun open(nonce: ByteArray, ciphertext: ByteArray): ByteArray?

    data class Sealed(val nonce: ByteArray, val ciphertext: ByteArray) {
        // Generated equals/hashCode on a data class with arrays compares identity, which
        // is never what a test means here.
        override fun equals(other: Any?): Boolean =
            other is Sealed && nonce.contentEquals(other.nonce) && ciphertext.contentEquals(other.ciphertext)

        override fun hashCode(): Int = 31 * nonce.contentHashCode() + ciphertext.contentHashCode()
    }
}
