package {{PKG}}.data

import android.content.Context
import {{PKG}}.util.Crypto
import android.util.Base64
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * User preferences, persisted with SharedPreferences. When the app uses encrypted storage, values the app
 * stores with putString are encrypted (AES-256-GCM, Keystore key) before being written.
 */
class AppSettings(context: Context) {
    private val prefs = context.getSharedPreferences("settings", Context.MODE_PRIVATE)
    private val encrypted = {{ENCRYPT}}

    private val _themeMode = MutableStateFlow(prefs.getString("theme_mode", "{{THEME}}") ?: "{{THEME}}")
    /** "system", "light" or "dark". */
    val themeMode: StateFlow<String> = _themeMode.asStateFlow()

    fun setThemeMode(mode: String) {
        prefs.edit().putString("theme_mode", mode).apply()
        _themeMode.value = mode
    }

    private val _notifications = MutableStateFlow(prefs.getBoolean("notifications", true))
    val notifications: StateFlow<Boolean> = _notifications.asStateFlow()

    fun setNotifications(on: Boolean) {
        prefs.edit().putBoolean("notifications", on).apply()
        _notifications.value = on
    }

    fun getString(key: String, default: String = ""): String {
        val raw = prefs.getString("user_$key", null) ?: return default
        if (!encrypted) return raw
        return try {
            String(Crypto.decrypt(Base64.decode(raw, Base64.NO_WRAP)), Charsets.UTF_8)
        } catch (e: Exception) {
            raw // written before encryption was on
        }
    }

    fun putString(key: String, value: String) {
        val stored = if (encrypted) Base64.encodeToString(Crypto.encrypt(value.toByteArray(Charsets.UTF_8)), Base64.NO_WRAP) else value
        prefs.edit().putString("user_$key", stored).apply()
    }

    /** Removes every setting (used by "Erase all data"). */
    fun clearAll() {
        prefs.edit().clear().commit()
        _themeMode.value = "{{THEME}}"
        _notifications.value = true
    }
}
