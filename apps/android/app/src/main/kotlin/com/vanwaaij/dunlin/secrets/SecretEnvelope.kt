package com.vanwaaij.dunlin.secrets

/**
 * The bytes that go in the file: a version, the nonce and the ciphertext, length-prefixed.
 *
 * ```
 * [0]      version      (1 byte)
 * [1]      nonce length (1 byte, 1..255)
 * [2..]    nonce
 * [..]     ciphertext   (the rest; AES-GCM's tag is part of it)
 * ```
 *
 * The nonce is stored beside the ciphertext because AES-GCM needs it to decrypt and it is
 * not a secret; what must never repeat is the *value*, which is [KeystoreCipher]'s job.
 *
 * [decode] never throws. A truncated, empty, tampered or newer-version blob reads as
 * `null`, which the store turns into "no secret stored" — the app then asks the user to
 * sign in again, which is the only safe answer and a far better one than a crash loop on
 * every start.
 */
internal object SecretEnvelope {

    const val VERSION = 1

    fun encode(sealed: SecretCipher.Sealed): ByteArray {
        require(sealed.nonce.isNotEmpty() && sealed.nonce.size <= MAX_NONCE) {
            "a nonce must be 1..$MAX_NONCE bytes, was ${sealed.nonce.size}"
        }
        val out = ByteArray(HEADER + sealed.nonce.size + sealed.ciphertext.size)
        out[0] = VERSION.toByte()
        out[1] = sealed.nonce.size.toByte()
        sealed.nonce.copyInto(out, HEADER)
        sealed.ciphertext.copyInto(out, HEADER + sealed.nonce.size)
        return out
    }

    fun decode(blob: ByteArray): SecretCipher.Sealed? {
        if (blob.size < HEADER) return null
        if (blob[0].toInt() != VERSION) return null
        val nonceLength = blob[1].toInt() and 0xFF
        if (nonceLength == 0) return null
        val end = HEADER + nonceLength
        // Strictly greater: an envelope with a nonce and no ciphertext is not a value.
        if (blob.size <= end) return null
        return SecretCipher.Sealed(
            nonce = blob.copyOfRange(HEADER, end),
            ciphertext = blob.copyOfRange(end, blob.size),
        )
    }

    private const val HEADER = 2
    private const val MAX_NONCE = 255
}
