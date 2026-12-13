package {{PKG}}.data

import android.content.Context
import {{PKG}}.util.PasswordHash
import java.security.SecureRandom
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Local accounts on this device only; there is no server. Passwords are stored as salted PBKDF2 hashes
 * (120,000 rounds), compared in constant time. Error messages do not reveal whether an account exists.
 */
class AuthStore(context: Context) {
    private val prefs = context.getSharedPreferences("auth", Context.MODE_PRIVATE)
    private val _currentUser = MutableStateFlow(prefs.getString("current", null))
    /** E-mail address of the signed-in user, or null. */
    val currentUser: StateFlow<String?> = _currentUser.asStateFlow()

    fun displayName(email: String? = _currentUser.value): String =
        email?.let { prefs.getString("name_" + it.lowercase(), null) } ?: (email ?: "")

    /** Returns null on success, otherwise a message to show. */
    fun register(name: String, email: String, password: String): String? {
        val key = email.trim().lowercase()
        if (name.isBlank()) return "Please enter your name"
        if (!key.contains("@") || key.length < 5) return "Please enter a valid e-mail address"
        if (password.length < 8) return "The password needs at least 8 characters"
        if (prefs.contains("hash_$key")) return "This account can't be created. Try signing in."
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
        prefs.edit()
            .putString("salt_$key", salt)
            .putString("hash_$key", PasswordHash.create(salt, password))
            .putString("name_$key", name.trim())
            .putString("current", key)
            .apply()
        _currentUser.value = key
        return null
    }

    /** Returns null on success, otherwise a message to show. */
    fun login(email: String, password: String): String? {
        val key = email.trim().lowercase()
        val salt = prefs.getString("salt_$key", null)
        val stored = prefs.getString("hash_$key", null)
        if (salt == null || stored == null || !PasswordHash.matches(salt, password, stored)) return "Wrong e-mail address or password"
        // accounts from older app versions get the stronger hash now
        if (!stored.startsWith("pbkdf2")) prefs.edit().putString("hash_$key", PasswordHash.create(salt, password)).apply()
        prefs.edit().putString("current", key).apply()
        _currentUser.value = key
        return null
    }

    fun logout() {
        prefs.edit().remove("current").apply()
        _currentUser.value = null
    }

    /** Removes all accounts (used by "Erase all data"). */
    fun clearAll() {
        prefs.edit().clear().commit()
        _currentUser.value = null
    }
}

