package {{PKG}}.util

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.os.Build
import android.security.keystore.KeyInfo
import android.security.keystore.StrongBoxUnavailableException
import java.security.KeyStore
import java.security.MessageDigest
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec

/**
 * Encryption of the app's stored data: AES-256-GCM with a key that is created inside the Android Keystore
 * (hardware-backed on most phones) and can never be read out. Encrypted files start with "LAS1".
 */
object Crypto {
    private const val ALIAS = "app_data_key"
    private val MAGIC = "LAS1".toByteArray(Charsets.US_ASCII)

    private fun keyStore(): KeyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }

    /**
     * The data key. It is created in the StrongBox security chip when the phone has one (Android 9+, e.g. the
     * Titan M chip in Pixel phones), otherwise in the phone's normal Keystore (usually the secure TEE).
     */
    @Synchronized
    private fun key(): SecretKey {
        (keyStore().getKey(ALIAS, null) as? SecretKey)?.let { return it }
        if (Build.VERSION.SDK_INT >= 28) {
            try {
                return generate(strongBox = true)
            } catch (e: StrongBoxUnavailableException) {
            } catch (e: Exception) {
            }
        }
        return generate(strongBox = false)
    }

    private fun generate(strongBox: Boolean): SecretKey {
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        val spec = KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
        if (strongBox && Build.VERSION.SDK_INT >= 28) spec.setIsStrongBoxBacked(true)
        generator.init(spec.build())
        return generator.generateKey()
    }

    /** Where the key really lives, for the privacy overview: "StrongBox security chip", "secure hardware" or "software". */
    @Suppress("DEPRECATION")
    fun keyLocation(): String = try {
        val k = key()
        val info = SecretKeyFactory.getInstance(k.algorithm, "AndroidKeyStore").getKeySpec(k, KeyInfo::class.java) as KeyInfo
        when {
            Build.VERSION.SDK_INT >= 31 && info.securityLevel == KeyProperties.SECURITY_LEVEL_STRONGBOX -> "StrongBox security chip"
            info.isInsideSecureHardware -> "secure hardware (TEE)"
            else -> "software Keystore"
        }
    } catch (e: Exception) {
        "unknown"
    }

    fun isEncrypted(data: ByteArray): Boolean =
        data.size > MAGIC.size + 1 && data.copyOfRange(0, MAGIC.size).contentEquals(MAGIC)

    fun encrypt(plain: ByteArray): ByteArray {
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key())
        val iv = cipher.iv
        return MAGIC + byteArrayOf(iv.size.toByte()) + iv + cipher.doFinal(plain)
    }

    fun decrypt(data: ByteArray): ByteArray {
        val ivLength = data[MAGIC.size].toInt()
        val start = MAGIC.size + 1
        val iv = data.copyOfRange(start, start + ivLength)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key(), GCMParameterSpec(128, iv))
        return cipher.doFinal(data, start + ivLength, data.size - start - ivLength)
    }

    /** Deletes the key; everything encrypted with it becomes unreadable (used by "Erase all data"). */
    fun destroyKey() {
        try { keyStore().deleteEntry(ALIAS) } catch (e: Exception) { }
    }
}

/** Password hashing with PBKDF2 (HMAC-SHA256 where available, SHA1 on Android 7). */
object PasswordHash {
    private const val ROUNDS = 120_000

    fun create(salt: String, secret: String): String {
        val (algo, name) = algorithm()
        return "pbkdf2-$name:$ROUNDS:" + derive(algo, salt, secret, ROUNDS)
    }

    fun matches(salt: String, secret: String, stored: String): Boolean {
        val expected = if (stored.startsWith("pbkdf2-")) {
            val parts = stored.split(":")
            if (parts.size != 3) return false
            val algo = if (parts[0] == "pbkdf2-sha256") "PBKDF2WithHmacSHA256" else "PBKDF2WithHmacSHA1"
            parts[0] + ":" + parts[1] + ":" + derive(algo, salt, secret, parts[1].toIntOrNull() ?: return false)
        } else {
            // older app versions: salted SHA-256
            MessageDigest.getInstance("SHA-256").digest((salt + secret).toByteArray()).joinToString("") { "%02x".format(it) }
        }
        return MessageDigest.isEqual(expected.toByteArray(), stored.toByteArray())
    }

    private fun algorithm(): Pair<String, String> = try {
        SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256"); "PBKDF2WithHmacSHA256" to "sha256"
    } catch (e: Exception) {
        "PBKDF2WithHmacSHA1" to "sha1"
    }

    private fun derive(algo: String, salt: String, secret: String, rounds: Int): String {
        val spec = PBEKeySpec(secret.toCharArray(), salt.toByteArray(), rounds, 256)
        return try {
            SecretKeyFactory.getInstance(algo).generateSecret(spec).encoded.joinToString("") { "%02x".format(it) }
        } finally {
            spec.clearPassword()
        }
    }
}
