package com.vanwaaij.dunlin.secrets

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * AES-256-GCM with a key the AndroidKeyStore owns.
 *
 * The key is generated once, on first use, under [ALIAS]. It is never exported and never
 * exists as bytes in this process: `Cipher` holds a handle and the keystore does the work,
 * so a value this app wrote cannot be decrypted by a copy of the file on another device or
 * after the app is reinstalled (which is why `get` has to answer "absent" rather than
 * fail — see [EncryptedFileSecrets]).
 *
 * Deliberately **not** user-authentication-bound: the Rust core reads the refresh token
 * from a background service when Android Auto asks it to resume, with the phone locked and
 * nobody present. A key that required a fingerprint would make the car case impossible.
 *
 * The nonce comes from `Cipher` itself rather than from a `SecureRandom` of ours: for
 * `AES/GCM/NoPadding` in encrypt mode the provider generates one, and asking for it back
 * (`cipher.iv`) is the documented way to get the one that was actually used. Supplying our
 * own is the usual way to end up reusing one.
 */
internal class KeystoreCipher(private val alias: String = ALIAS) : SecretCipher {

    override fun seal(plaintext: ByteArray): SecretCipher.Sealed {
        val cipher = Cipher.getInstance(TRANSFORMATION)
        cipher.init(Cipher.ENCRYPT_MODE, key())
        return SecretCipher.Sealed(nonce = cipher.iv, ciphertext = cipher.doFinal(plaintext))
    }

    override fun open(nonce: ByteArray, ciphertext: ByteArray): ByteArray? =
        try {
            val cipher = Cipher.getInstance(TRANSFORMATION)
            cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(TAG_BITS, nonce))
            cipher.doFinal(ciphertext)
        } catch (error: java.security.GeneralSecurityException) {
            // A wrong key (reinstall, restored backup) or a tampered file. Both mean the
            // same thing to the caller, and neither is worth a stack trace holding the
            // ciphertext.
            null
        }

    private fun key(): SecretKey {
        val store = KeyStore.getInstance(PROVIDER).apply { load(null) }
        (store.getEntry(alias, null) as? KeyStore.SecretKeyEntry)?.let { return it.secretKey }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, PROVIDER)
        generator.init(
            KeyGenParameterSpec.Builder(
                alias,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT,
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(KEY_BITS)
                // The service must be able to read the token while the phone is locked.
                .setUserAuthenticationRequired(false)
                .setRandomizedEncryptionRequired(true)
                .build(),
        )
        return generator.generateKey()
    }

    private companion object {
        const val PROVIDER = "AndroidKeyStore"
        const val ALIAS = "dunlin-secrets-v1"
        const val TRANSFORMATION = "AES/GCM/NoPadding"
        const val KEY_BITS = 256
        const val TAG_BITS = 128
    }
}
