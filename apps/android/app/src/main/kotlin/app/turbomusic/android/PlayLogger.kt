package app.turbomusic.android

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.security.SecureRandom
import java.util.concurrent.Executors

/**
 * Writes the listening history for plays the service itself moved through (the track ran out, or Next/Previous from the notification,
 * a headset or the car), so the history does not depend on a web page being awake. A play is a `playbackLogs` record, pushed to the server
 * like the page's. Records that could not be sent (no network) are kept and sent with the next one.
 */
class PlayLogger(context: Context) {
    private val prefs = ServerPrefs(context)
    private val store = context.applicationContext.getSharedPreferences("playlog", Context.MODE_PRIVATE)
    private val net = Executors.newSingleThreadExecutor()
    private val rnd = SecureRandom()

    /** `seconds` heard of a track `length` seconds long; a play of under a second is not a play (nothing was heard). */
    fun log(trackId: String, seconds: Double, length: Double, isSkip: Boolean, sourceType: String, sourceId: String?, now: Long = System.currentTimeMillis()) {
        if (trackId.isEmpty() || seconds < 1.0) return
        val data = JSONObject().put("trackId", trackId).put("timestamp", now).put("duration", seconds)
            .put("length", if (length > 0) Math.round(length) else JSONObject.NULL)
            .put("sourceType", sourceType).put("sourceId", sourceId ?: JSONObject.NULL).put("isSkip", isSkip)
        val rec = JSONObject().put("table", "playbackLogs").put("id", newId(now)).put("updatedAt", now).put("deviceId", prefs.deviceId).put("deleted", false).put("data", data)
        net.execute { enqueue(rec); flush() }
    }

    @Synchronized private fun enqueue(rec: JSONObject) {
        val a = JSONArray(store.getString("pending", "[]"))
        a.put(rec)
        // never grow without bound if the server stays away for weeks
        val keep = JSONArray(); for (i in maxOf(0, a.length() - 500) until a.length()) keep.put(a.get(i))
        store.edit().putString("pending", keep.toString()).apply()
    }

    @Synchronized fun flush() {
        if (!prefs.configured) return
        val a = JSONArray(store.getString("pending", "[]"))
        if (a.length() == 0) return
        try {
            val c = URL(prefs.serverUrl + "/api/sync/push").openConnection() as HttpURLConnection
            try {
                c.requestMethod = "POST"; c.doOutput = true; c.connectTimeout = 10_000; c.readTimeout = 20_000
                c.setRequestProperty("Content-Type", "application/json")
                c.setRequestProperty("Authorization", "Bearer ${prefs.token}")
                prefs.accessHeaders().forEach { (k, v) -> c.setRequestProperty(k, v) }
                c.outputStream.use { it.write(JSONObject().put("records", a).toString().toByteArray(Charsets.UTF_8)) }
                if (c.responseCode in 200..299) store.edit().putString("pending", "[]").apply()
            } finally { c.disconnect() }
        } catch (e: Exception) { /* offline: kept for the next play */ }
    }

    companion object {
        /** UUIDv7, like core's `newId`: the time first so ids sort by it. */
        fun newId(now: Long, rand: ByteArray = ByteArray(10).also { SecureRandom().nextBytes(it) }): String {
            fun hex(n: Long, len: Int) = n.toString(16).padStart(len, '0')
            val ts = hex(now, 12)
            val r = rand.joinToString("") { (it.toInt() and 0xff).toString(16).padStart(2, '0') }
            val variant = ((r.substring(4, 6).toInt(16) and 0x3f) or 0x80).toString(16).padStart(2, '0')
            return "${ts.substring(0, 8)}-${ts.substring(8, 12)}-7${r.substring(0, 3)}-${variant}${r.substring(6, 8)}-${r.substring(8, 20)}"
        }
    }
}
