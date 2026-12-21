package app.turbomusic.android

import org.json.JSONArray
import org.json.JSONObject

/**
 * The queue's rules, in Kotlin: a port of packages/core/src/queue.ts (`ruleFor`, `advance`) and of the player's Previous. The service holds the queue
 * and moves it along itself, so a long drive does not depend on a web page being awake. Pure (no Android classes), so it is tested on the JVM.
 */
object QueueBrain {
    data class Rule(val a: String, val b: String, val albumOnly: Boolean)
    data class Src(val type: String, val id: String?)
    data class Parked(val source: Src, val ids: List<String>)
    data class State(val user: List<String> = emptyList(), val active: List<String> = emptyList(), val currentId: String? = null, val parked: List<Parked> = emptyList())
    /** `source` is the list now being played: it changes when a parked lineup carries on. */
    data class Step(val state: State, val source: Src)

    fun ruleFor(rules: List<Rule>, id: String, source: String?): Rule? {
        val r = rules.firstOrNull { it.a == id } ?: return null
        return if (r.albumOnly && source != "album") null else r
    }

    /** core `advance`: your queue first, then the rest of the list, then a lineup that was set aside; a "play B after A" rule puts B in front. */
    fun advance(state: State, rules: List<Rule>, source: Src): Step {
        var user = state.user; var active = state.active
        var parked = state.parked.filter { it.ids.isNotEmpty() }
        var src = source
        val next: String? = when {
            user.isNotEmpty() -> user.first().also { user = user.drop(1) }
            active.isNotEmpty() -> active.first().also { active = active.drop(1) }
            parked.isNotEmpty() -> { val g = parked.first(); parked = parked.drop(1); src = g.source; active = g.ids.drop(1); g.ids.first() }
            else -> null
        }
        if (next == null) return Step(State(user, active, null, parked), src)
        val rule = ruleFor(rules, next, src.type)
        if (rule != null && user.firstOrNull() != rule.b && active.firstOrNull() != rule.b) user = listOf(rule.b) + user
        return Step(State(user, active, next, parked), src)
    }

    /** The player's Previous: back to the last track played; the one left goes to the front of the rest of the list (not into the play-next queue). */
    fun back(state: State, history: List<String>, rules: List<Rule>, source: Src): Pair<State, List<String>>? {
        val id = history.lastOrNull() ?: return null
        val cur = state.currentId
        var user = state.user
        val active = if (cur != null) listOf(cur) + state.active.filter { it != cur } else state.active
        val rule = ruleFor(rules, id, source.type)
        if (rule != null && user.firstOrNull() != rule.b && active.firstOrNull() != rule.b) user = listOf(rule.b) + user
        return State(user, active, id, state.parked) to history.dropLast(1)
    }

    /** What plays after the current track, in order, up to `n` tracks the player can play; stops at one only the page can play (reported as `pageOnly`). */
    class Ahead(val ids: List<String>, val stoppedAt: String?, val stepsAdvanced: Int)

    fun ahead(state: State, rules: List<Rule>, source: Src, n: Int, playable: (String) -> Boolean, pageOnly: (String) -> Boolean): Ahead {
        var s = state; var src = source
        val out = ArrayList<String>()
        var steps = 0
        while (out.size < n && steps < n + 200) {
            val st = advance(s, rules, src); s = st.state; src = st.source; steps++
            val id = s.currentId ?: break
            if (pageOnly(id)) return Ahead(out, id, steps)
            if (playable(id)) out.add(id) // a track with no audio at all is skipped, as the page's own player skips it
        }
        return Ahead(out, null, steps)
    }

    // ---- JSON (the page hands the queue over, and gets it back after every change the service made)

    private fun strings(a: JSONArray?): List<String> = if (a == null) emptyList() else (0 until a.length()).map { a.getString(it) }
    fun src(o: JSONObject?): Src = Src(o?.optString("type") ?: "track", if (o == null || o.isNull("id")) null else o.optString("id").ifEmpty { null })
    fun srcJson(s: Src): JSONObject = JSONObject().put("type", s.type).put("id", s.id ?: JSONObject.NULL)

    fun stateFrom(o: JSONObject): State {
        val parked = o.optJSONArray("parked")
        return State(strings(o.optJSONArray("user")), strings(o.optJSONArray("active")), if (o.isNull("currentId")) null else o.optString("currentId").ifEmpty { null },
            if (parked == null) emptyList() else (0 until parked.length()).map { Parked(src(parked.getJSONObject(it).optJSONObject("source")), strings(parked.getJSONObject(it).optJSONArray("ids"))) })
    }

    fun stateJson(s: State): JSONObject = JSONObject().put("user", JSONArray(s.user)).put("active", JSONArray(s.active)).put("currentId", s.currentId ?: JSONObject.NULL)
        .put("parked", JSONArray(s.parked.map { JSONObject().put("source", srcJson(it.source)).put("ids", JSONArray(it.ids)) }))

    fun rulesFrom(a: JSONArray?): List<Rule> = if (a == null) emptyList() else (0 until a.length()).map { val o = a.getJSONObject(it); Rule(o.optString("trackAId"), o.optString("trackBId"), o.optBoolean("applyToAlbumSource", false)) }
}
