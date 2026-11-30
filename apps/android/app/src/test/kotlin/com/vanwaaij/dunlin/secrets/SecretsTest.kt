package com.vanwaaij.dunlin.secrets

import java.io.File
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import uniffi.dunlin_ffi.DunlinException

/**
 * The envelope, the file layout and the failure behaviour, with a fake cipher.
 *
 * The real [KeystoreCipher] cannot run here: `AndroidKeyStore` is a device provider and
 * there is no device, no emulator and no ART on this host. That is exactly why the cipher
 * is an interface — everything that can be got wrong *around* AES-GCM is tested, and the
 * Keystore call itself is the one line the owner's phone has to prove.
 */
class SecretsTest {

    @get:Rule
    val folder = TemporaryFolder()

    /**
     * XOR with a counter nonce. Not encryption, and not pretending to be: it reproduces
     * the only two properties the store depends on — a fresh nonce per call, and a
     * decrypt that *fails* rather than returning rubbish when the blob is wrong.
     */
    private class FakeCipher(private val marker: Byte = 0x5A) : SecretCipher {
        var nonceCounter = 0

        override fun seal(plaintext: ByteArray): SecretCipher.Sealed {
            val nonce = byteArrayOf((++nonceCounter).toByte(), marker)
            val ciphertext = ByteArray(plaintext.size + 1)
            plaintext.forEachIndexed { index, byte -> ciphertext[index] = (byte.toInt() xor marker.toInt()).toByte() }
            // A one-byte "tag": enough to detect a flipped bit the way GCM would.
            ciphertext[plaintext.size] = plaintext.fold(0) { acc, byte -> acc xor byte.toInt() }.toByte()
            return SecretCipher.Sealed(nonce, ciphertext)
        }

        override fun open(nonce: ByteArray, ciphertext: ByteArray): ByteArray? {
            if (nonce.size != 2 || nonce[1] != marker || ciphertext.isEmpty()) return null
            val plaintext = ByteArray(ciphertext.size - 1)
            for (index in plaintext.indices) {
                plaintext[index] = (ciphertext[index].toInt() xor marker.toInt()).toByte()
            }
            val tag = plaintext.fold(0) { acc, byte -> acc xor byte.toInt() }.toByte()
            return if (tag == ciphertext.last()) plaintext else null
        }
    }

    private fun store(cipher: SecretCipher = FakeCipher()) =
        EncryptedFileSecrets(folder.root, cipher)

    private fun fileFor(key: String): File =
        File(folder.root, key.toByteArray().joinToString("") { "%02x".format(it) })

    // ---- the envelope ----

    @Test
    fun `an envelope round trips`() {
        val sealed = SecretCipher.Sealed(nonce = byteArrayOf(1, 2, 3), ciphertext = byteArrayOf(9, 8, 7, 6))
        assertEquals(sealed, SecretEnvelope.decode(SecretEnvelope.encode(sealed)))
    }

    @Test
    fun `a corrupt, empty, truncated or newer envelope reads as nothing stored`() {
        val good = SecretEnvelope.encode(
            SecretCipher.Sealed(nonce = byteArrayOf(1, 2, 3), ciphertext = byteArrayOf(4, 5)),
        )
        assertNull(SecretEnvelope.decode(ByteArray(0)))
        assertNull(SecretEnvelope.decode(byteArrayOf(SecretEnvelope.VERSION.toByte())))
        // A newer format version, which this build must not guess at.
        assertNull(SecretEnvelope.decode(good.copyOf().also { it[0] = 2 }))
        // A declared nonce length longer than the blob.
        assertNull(SecretEnvelope.decode(good.copyOf().also { it[1] = 99 }))
        // A nonce and no ciphertext.
        assertNull(SecretEnvelope.decode(good.copyOfRange(0, 5)))
        // Every strict prefix of a good envelope is either rejected or a shorter value;
        // none of them throws, which is the property that matters.
        for (length in 0 until good.size) {
            SecretEnvelope.decode(good.copyOfRange(0, length))
        }
    }

    @Test
    fun `the nonce is stored, so two writes of the same value differ on disk`() {
        val store = store()
        store.set("tidal-session", "token-value")
        val first = fileFor("tidal-session").readBytes()
        store.set("tidal-session", "token-value")
        val second = fileFor("tidal-session").readBytes()
        assertFalse("a reused nonce would make these identical", first.contentEquals(second))
    }

    // ---- the store ----

    @Test
    fun `a value round trips through the store`() {
        val store = store()
        store.set("tidal-session", "refresh-token")
        assertEquals("refresh-token", store.get("tidal-session"))
    }

    @Test
    fun `a key that was never written is absent, not an error`() {
        assertNull(store().get("never-written"))
    }

    @Test
    fun `nothing is on disk in plain text`() {
        val store = store()
        store.set("tidal-session", "refresh-token")
        val bytes = fileFor("tidal-session").readBytes()
        assertFalse(String(bytes, Charsets.ISO_8859_1).contains("refresh-token"))
        // Nor is the key name, which is why the file is named by its hex bytes.
        assertFalse((folder.root.list() ?: emptyArray()).any { it.contains("tidal") })
    }

    @Test
    fun `a tampered blob reads as nothing stored, and is removed so it is not retried`() {
        val store = store()
        store.set("tidal-session", "refresh-token")
        val file = fileFor("tidal-session")
        file.writeBytes(file.readBytes().also { it[it.size - 2] = (it[it.size - 2] + 1).toByte() })
        assertNull(store.get("tidal-session"))
        assertFalse("an unreadable secret must not stay on disk", file.exists())
    }

    @Test
    fun `a value written with another key reads as nothing stored`() {
        store(FakeCipher(marker = 0x11)).set("tidal-session", "refresh-token")
        // A reinstall, or a file restored from a backup: a different Keystore key.
        assertNull(store(FakeCipher(marker = 0x22)).get("tidal-session"))
    }

    @Test
    fun `delete removes it, and deleting nothing is not an error`() {
        val store = store()
        store.set("tidal-session", "refresh-token")
        store.delete("tidal-session")
        assertNull(store.get("tidal-session"))
        store.delete("tidal-session")
        store.delete("never-written")
    }

    @Test
    fun `two keys do not collide`() {
        val store = store()
        store.set("a", "one")
        store.set("b", "two")
        assertEquals("one", store.get("a"))
        assertEquals("two", store.get("b"))
        assertNotEquals(fileFor("a").name, fileFor("b").name)
    }

    @Test
    fun `an overwritten value leaves no temp file behind`() {
        val store = store()
        store.set("tidal-session", "one")
        store.set("tidal-session", "two")
        assertEquals("two", store.get("tidal-session"))
        assertTrue((folder.root.list() ?: emptyArray()).none { it.endsWith(".tmp") })
    }

    @Test
    fun `a cipher that refuses to encrypt is a typed Secret failure that names no value`() {
        val refusing = object : SecretCipher {
            override fun seal(plaintext: ByteArray) = throw IllegalStateException("keystore is locked")
            override fun open(nonce: ByteArray, ciphertext: ByteArray): ByteArray? = null
        }
        val error = runCatching { EncryptedFileSecrets(folder.root, refusing).set("k", "secret-value") }
            .exceptionOrNull()
        assertTrue(error is DunlinException.Secret)
        val message = error?.message.orEmpty()
        assertTrue(message.contains("could not encrypt"))
        assertFalse("the message must never carry the value", message.contains("secret-value"))
    }
}
