package {{PKG}}.data

import android.content.Context
import {{PKG}}.data.model.{{E}}
import {{PKG}}.util.Crypto
import java.io.File
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import org.json.JSONArray

/**
 * {{DOC}}
 * Observe [items] from Compose with `val list by AppData.<name>.items.collectAsState()`.
 */
class {{E}}Repository(context: Context) {
    private val file = File(context.filesDir, "{{FILE}}")
    /** false when the app is configured without a database: nothing is written to the phone. */
    private val persistent = {{PERSIST}}
    /** true when the configuration asks for encrypted storage. */
    private val encrypted = {{ENCRYPT}}
    /** Items older than this many days are deleted automatically (0 = keep forever). */
    private val retentionDays = {{RETENTION}}
    private val _items = MutableStateFlow(load())
    val items: StateFlow<List<{{E}}>> = _items.asStateFlow()

    fun all(): List<{{E}}> = _items.value

    fun get(id: Long): {{E}}? = _items.value.firstOrNull { it.id == id }

    /** Adds the item; an id of 0 gets a new unique id. Returns the stored item. */
    fun add(item: {{E}}): {{E}} {
        val stored = if (item.id == 0L) item.copy(id = nextId()) else item
        save(_items.value.filter { it.id != stored.id } + stored)
        return stored
    }

    fun update(item: {{E}}) {
        save(_items.value.map { if (it.id == item.id) item else it })
    }

    /** Adds the item if it is new (id 0 or unknown), otherwise updates it. */
    fun upsert(item: {{E}}): {{E}} = if (item.id != 0L && get(item.id) != null) { update(item); item } else add(item)

    fun delete(id: Long) {
        save(_items.value.filter { it.id != id })
    }

    fun clear() {
        save(emptyList())
    }

    /** Waits until all changes are stored (writes are synchronous for JSON storage). */
    fun awaitWrites() {}

    private fun nextId(): Long = (_items.value.maxOfOrNull { it.id } ?: 0L) + 1L

    private fun load(): List<{{E}}> {
        if (!persistent || !file.exists()) return emptyList()
        return try {
            val bytes = file.readBytes()
            val wasEncrypted = Crypto.isEncrypted(bytes)
            val text = if (wasEncrypted) String(Crypto.decrypt(bytes), Charsets.UTF_8) else String(bytes, Charsets.UTF_8)
            val array = JSONArray(text)
            var list = (0 until array.length()).map { {{E}}.fromJson(array.getJSONObject(it)) }
            // Automatic clean-up: drop items older than the retention period.
            if (retentionDays > 0) {
                val cutoff = System.currentTimeMillis() - retentionDays.toLong() * 24L * 60L * 60L * 1000L
                val kept = list.filter { it.createdAt >= cutoff }
                if (kept.size != list.size) { list = kept; write(list) }
            }
            // Data saved before encryption was switched on is encrypted now.
            else if (encrypted && !wasEncrypted) write(list)
            list
        } catch (e: Exception) {
            // Unreadable (for example the key was removed): keep the file aside instead of overwriting it.
            file.renameTo(File(file.parentFile, file.name + ".unreadable"))
            emptyList()
        }
    }

    @Synchronized
    private fun save(list: List<{{E}}>) {
        _items.value = list
        if (!persistent) return
        write(list)
    }

    private fun write(list: List<{{E}}>) {
        val array = JSONArray()
        list.forEach { array.put(it.toJson()) }
        val plain = array.toString().toByteArray(Charsets.UTF_8)
        val bytes = if (encrypted) Crypto.encrypt(plain) else plain
        val tmp = File(file.parentFile, file.name + ".tmp")
        tmp.writeBytes(bytes)
        if (!tmp.renameTo(file)) {
            file.writeBytes(bytes)
            tmp.delete()
        }
    }
}
