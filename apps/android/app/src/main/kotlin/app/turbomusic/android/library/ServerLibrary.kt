package app.turbomusic.android.library

import app.turbomusic.android.ServerPrefs
import org.json.JSONObject
import android.content.Context
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/** Downloads the library from the user's server (the same /api/sync/pull the web client uses) and keeps it for a couple of minutes. */
class ServerLibrary private constructor(private val prefs: ServerPrefs, private val file: File) {
    companion object {
        @Volatile private var shared: ServerLibrary? = null
        /** One library for the whole app (the player service, the page's bridge and the voice hooks), kept on the phone between runs. */
        fun of(context: Context): ServerLibrary = shared ?: synchronized(this) {
            shared ?: ServerLibrary(ServerPrefs(context), File(context.applicationContext.filesDir, "library-cache.json")).also { shared = it }
        }
    }

    @Volatile private var cached: LibraryIndex? = null
    @Volatile private var cachedAt = 0L
    @Volatile private var cachedFor = ""

    private val wanted = setOf("artists", "albums", "releases", "tracks", "playlists")

    private val refreshing = java.util.concurrent.atomic.AtomicBoolean(false)

    /**
     * The library. From memory, else from the copy saved on the phone (even when old: a refresh then runs in the background), else it
     * is downloaded (blocking: call from a background thread; throws when the server cannot be reached).
     */
    fun get(): LibraryIndex {
        val key = prefs.serverUrl + "|" + prefs.token
        val now = System.currentTimeMillis()
        synchronized(this) {
            if (cached == null || cachedFor != key) loadSaved(key)
            val c = cached
            if (c != null && cachedFor == key) {
                if (now - cachedAt >= 120_000) refreshAsync()
                return c
            }
        }
        return download(key)
    }

    /** Fresh copy in the background (at most one at a time); call it at start-up so the first request is not the slow one. */
    fun refreshAsync() {
        if (!prefs.configured || !refreshing.compareAndSet(false, true)) return
        Thread {
            try { download(prefs.serverUrl + "|" + prefs.token) } catch (_: Exception) { } finally { refreshing.set(false) }
        }.start()
    }

    private fun download(key: String): LibraryIndex {
        if (!prefs.configured) throw IllegalStateException("Set the server in the app's Settings first")
        val records = ArrayList<Rec>()
        var since = 0L
        while (true) {
            val body = fetch("/api/sync/pull?since=$since&limit=2000")
            val json = JSONObject(body)
            val arr = json.getJSONArray("records")
            for (i in 0 until arr.length()) {
                val r = arr.getJSONObject(i)
                if (r.optBoolean("deleted", false)) continue
                val table = r.getString("table")
                if (table in wanted) records.add(Rec(table, r.getString("id"), r.getJSONObject("data")))
            }
            since = json.getLong("cursor")
            if (!json.optBoolean("more", false)) break
        }
        val index = LibraryIndex(records)
        synchronized(this) { cached = index; cachedAt = System.currentTimeMillis(); cachedFor = key }
        save(key, records)
        return index
    }

    private fun save(key: String, records: List<Rec>) {
        try {
            val arr = org.json.JSONArray()
            records.forEach { arr.put(JSONObject().put("table", it.table).put("id", it.id).put("data", it.data)) }
            val tmp = File(file.path + ".tmp")
            tmp.writeText(JSONObject().put("key", key).put("records", arr).toString())
            tmp.renameTo(file)
        } catch (_: Exception) { }
    }

    private fun loadSaved(key: String) {
        try {
            if (!file.exists()) return
            val o = JSONObject(file.readText())
            if (o.optString("key") != key) return
            val arr = o.getJSONArray("records")
            val records = (0 until arr.length()).map { arr.getJSONObject(it) }.map { Rec(it.getString("table"), it.getString("id"), it.getJSONObject("data")) }
            cached = LibraryIndex(records); cachedAt = file.lastModified(); cachedFor = key
        } catch (_: Exception) { }
    }

    private fun fetch(path: String): String {
        val c = URL(prefs.serverUrl + path).openConnection() as HttpURLConnection
        try {
            c.connectTimeout = 10_000; c.readTimeout = 30_000
            prefs.accessHeaders().forEach { (k, v) -> c.setRequestProperty(k, v) }
            if (prefs.token.isNotEmpty()) c.setRequestProperty("Authorization", "Bearer ${prefs.token}")
            if (c.responseCode != 200) throw IllegalStateException("Server answered ${c.responseCode}")
            return c.inputStream.bufferedReader().use { it.readText() }
        } finally { c.disconnect() }
    }

    fun fileUrl(hash: String) = "${prefs.serverUrl}/api/files/$hash?token=${prefs.token}"
}
