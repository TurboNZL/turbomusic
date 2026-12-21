package app.turbomusic.android

import androidx.media3.common.Player
import org.json.JSONArray
import org.json.JSONObject

/**
 * The queue, held by the service. The web page edits it (a tap on a song, "play next", reordering) and hands it over whole, with the
 * playback rules, the history and what it knows about every track in it; from then on the service moves it along by itself: when a track
 * ends or Next/Previous is pressed on the notification, a headset or in the car, it advances the queue (rules included), keeps the player
 * stocked with what comes next, writes the listening history, and tells the page (when there is one) what the queue now is.
 * Nothing here waits for the page, so a long drive does not depend on a rendered WebView.
 *
 * Tracks the app's player cannot play (a Spotify song, a copy kept only on this device) end the stretch it plays: the page takes over there.
 * Tracks with no audio at all are skipped, as the page's own player skips them.
 */
object NativeQueue {
    /** how many songs after the current one the player holds; topped up on every change, so this is a window that follows the queue, not a limit */
    const val AHEAD = 8

    @Volatile var state = QueueBrain.State()
    @Volatile var history: List<String> = emptyList()
    @Volatile var source = QueueBrain.Src("track", null)
    @Volatile var rules: List<QueueBrain.Rule> = emptyList()
    private val items = HashMap<String, NativeAudio.Item>()
    private var pageOnly: Set<String> = emptySet()
    /** a track was heard from here; for the listening history */
    private var logger: PlayLogger? = null

    fun attachLogger(l: PlayLogger) { logger = l }

    private fun isPlayable(id: String) = items.containsKey(id)
    private fun isPageOnly(id: String) = pageOnly.contains(id)

    /** The page's queue. `o` = `{queue, history, source, rules, items[], pageOnly[]}`. */
    @Synchronized fun load(o: JSONObject) {
        o.optJSONObject("queue")?.let { state = QueueBrain.stateFrom(it) }
        o.optJSONArray("history")?.let { a -> history = (0 until a.length()).map { a.getString(it) } }
        o.optJSONObject("source")?.let { source = QueueBrain.src(it) }
        o.optJSONArray("rules")?.let { rules = QueueBrain.rulesFrom(it) }
        o.optJSONArray("items")?.let { a ->
            items.clear()
            for (i in 0 until a.length()) { val j = a.getJSONObject(i); items[j.getString("id")] = NativeAudio.item(j) }
        }
        o.optJSONArray("pageOnly")?.let { a -> pageOnly = (0 until a.length()).map { a.getString(it) }.toSet() }
    }

    @Synchronized fun item(id: String): NativeAudio.Item? = items[id]

    /** The player's window: the song before, the current one, and the next [AHEAD] it can play. */
    @Synchronized fun window(): List<NativeAudio.Item> {
        val cur = state.currentId?.let { items[it] } ?: return emptyList()
        val out = ArrayList<NativeAudio.Item>()
        history.lastOrNull()?.let { items[it]?.let { p -> out.add(p) } }
        out.add(cur)
        val a = QueueBrain.ahead(state, rules, source, AHEAD, { isPlayable(it) }, { isPageOnly(it) })
        a.ids.forEach { id -> items[id]?.let { out.add(it) } }
        return out
    }

    /**
     * The player moved to [id] on its own (it ended, or Next/Previous was pressed): bring the queue along, write the play that ended to the
     * history, and report the new queue. Returns the queue as JSON for the page, or null when nothing changed.
     */
    @Synchronized fun moved(id: String, auto: Boolean, leftId: String?, leftSeconds: Double, leftLength: Double): JSONObject? {
        if (state.currentId == id) return null
        val wasSkip = !auto
        if (leftId != null) logger?.log(leftId, leftSeconds, leftLength, wasSkip, source.type, source.id)
        val prevId = history.lastOrNull()
        if (id == prevId && !auto) {
            QueueBrain.back(state, history, rules, source)?.let { (s, h) -> state = s; history = h }
        } else {
            var s = state; var h = history; var src = source; var steps = 0
            while (s.currentId != id && steps++ < 2000) {
                val left = s.currentId
                val st = QueueBrain.advance(s, rules, src); s = st.state; src = st.source
                if (left != null) h = (h + left).takeLast(100)
                if (s.currentId == null) break
            }
            if (s.currentId == id) { state = s; history = h; source = src }
            else state = QueueBrain.State(currentId = id) // chosen somewhere else (Android Auto): carry on from there
        }
        return json("native")
    }

    /** Replace what follows the current song in the player with what the queue says comes next (the player keeps playing). */
    fun topUp(player: Player) {
        val wanted = synchronized(this) { window() }
        if (wanted.isEmpty()) return
        val index = player.currentMediaItemIndex
        val have = (0 until player.mediaItemCount).map { player.getMediaItemAt(it).mediaId }
        val curAt = wanted.indexOfFirst { it.id == player.currentMediaItem?.mediaId }
        if (curAt < 0) return
        val after = wanted.subList(curAt + 1, wanted.size)
        val haveAfter = have.drop(index + 1)
        if (haveAfter == after.map { it.id }) return
        if (index + 1 < player.mediaItemCount) player.removeMediaItems(index + 1, player.mediaItemCount)
        if (after.isNotEmpty()) player.addMediaItems(after.map { NativeAudio.mediaItem(it) })
    }

    @Synchronized fun json(reason: String): JSONObject = JSONObject().put("t", "queue").put("reason", reason).put("queue", QueueBrain.stateJson(state))
        .put("history", JSONArray(history)).put("source", QueueBrain.srcJson(source))
}
