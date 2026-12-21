package app.turbomusic.android

import org.json.JSONArray
import org.json.JSONObject

/**
 * The pure part of the app's own "Connect" reporting (see [ConnectReporter]): turning what the native player knows into the snapshot the
 * server's Connect hub expects, and reading what the hub sends back. No Android classes, so it is unit tested on the JVM.
 *
 * Why it exists: the page (web client) reports "now playing" to the server, but with the screen off Android throttles or freezes the page
 * while the native player carries on, so other devices kept showing the old song. When the page has gone quiet the service reports itself.
 */
object ConnectReport {
    /** The page publishes at least every 4 s while playing; this long without a word from it means it is asleep. */
    const val PAGE_QUIET_MS = 7_000L

    class Now(
        val id: String, val title: String, val artist: String, val album: String, val cover: String?,
        val playing: Boolean, val positionMs: Long, val durationMs: Long, val volume: Double?,
        /** the ids still to come in the player's window, in order */
        val upcoming: List<String>,
        /** every id in the player's window (before, current and after) */
        val window: List<String>,
    )

    sealed class Command {
        object Play : Command(); object Pause : Command(); object Toggle : Command(); object Next : Command(); object Prev : Command(); object Report : Command()
        class Seek(val seconds: Double) : Command()
        class Volume(val value: Double) : Command()
    }

    /** The hash of a file link (`…/api/files/<64 hex>?token=…`); null for anything else. */
    fun fileHash(url: String?): String? = url?.let { Regex("/api/files/([0-9a-f]{64})").find(it)?.groupValues?.get(1) }

    fun pageIsAwake(lastPageAt: Long, now: Long): Boolean = lastPageAt > 0 && now - lastPageAt <= PAGE_QUIET_MS

    /**
     * The snapshot to post. It starts from the last one the page published (so the queue you built, where it came from and the labels survive)
     * and moves it to what the player is doing now. Without a template the queue is just the player's own window.
     */
    fun snapshot(template: String?, n: Now): String {
        val t = try { template?.let { JSONObject(it) } } catch (e: Exception) { null } ?: JSONObject()
        val q = t.optJSONObject("queue") ?: JSONObject()
        val userBefore = ids(q.optJSONArray("user"))
        val upcoming = n.upcoming.toSet()
        val window = n.window.toSet()
        // a song you queued that the player has already played (it is in the window but no longer ahead) is gone from your queue
        val user = userBefore.filter { it in upcoming || it !in window }
        val history = ids(t.optJSONArray("history")).toMutableList()
        val before = t.optString("trackId")
        if (before.isNotEmpty() && before != n.id) history.add(before)
        val out = JSONObject()
        out.put("trackId", n.id)
        out.put("queue", JSONObject().put("user", JSONArray(user)).put("active", JSONArray(n.upcoming)).put("currentId", n.id))
        out.put("source", t.optJSONObject("source") ?: JSONObject().put("type", "track").put("id", JSONObject.NULL))
        out.put("history", JSONArray(history.takeLast(50)))
        out.put("position", n.positionMs.coerceAtLeast(0) / 1000.0)
        out.put("duration", n.durationMs.coerceAtLeast(0) / 1000.0)
        out.put("playing", n.playing)
        out.put("volume", (n.volume ?: t.optDouble("volume", 0.8)).coerceIn(0.0, 1.0))
        out.put("meta", JSONObject().put("title", n.title).put("artist", n.artist).put("album", n.album).put("cover", n.cover ?: JSONObject.NULL))
        t.optJSONObject("labels")?.let { out.put("labels", it) }
        return out.toString()
    }

    /** What the hub sends down the stream: `{"type":"command","from":…,"command":{…}}` (other events are ignored). */
    fun parseEvent(data: String): Command? {
        val o = try { JSONObject(data) } catch (e: Exception) { return null }
        if (o.optString("type") != "command") return null
        val c = o.optJSONObject("command") ?: return null
        return when (c.optString("type")) {
            "play" -> Command.Play
            "pause" -> Command.Pause
            "toggle" -> Command.Toggle
            "next" -> Command.Next
            "prev" -> Command.Prev
            "report" -> Command.Report
            "seek" -> if (c.has("time")) Command.Seek(c.getDouble("time").coerceAtLeast(0.0)) else null
            "volume" -> if (c.has("value")) Command.Volume(c.getDouble("value").coerceIn(0.0, 1.0)) else null
            else -> null // transfer and enqueue need the page's queue; they wait for it
        }
    }

    /** Reads a server-sent-events body line by line: yields (event name, data) for every complete event. */
    class SseParser(private val onEvent: (String, String) -> Unit) {
        private var event = "message"
        private val data = StringBuilder()
        fun line(l: String) {
            when {
                l.isEmpty() -> { if (data.isNotEmpty()) onEvent(event, data.toString()); event = "message"; data.setLength(0) }
                l.startsWith(":") -> {}
                l.startsWith("event:") -> event = l.substring(6).trim()
                l.startsWith("data:") -> { if (data.isNotEmpty()) data.append('\n'); data.append(l.substring(5).trimStart()) }
            }
        }
    }

    private fun ids(a: JSONArray?): List<String> = if (a == null) emptyList() else (0 until a.length()).mapNotNull { a.optString(it).ifEmpty { null } }
}
