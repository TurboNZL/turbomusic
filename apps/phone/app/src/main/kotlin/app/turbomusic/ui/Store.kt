package app.turbomusic.ui

import android.util.LruCache
import androidx.compose.animation.core.Animatable
import androidx.compose.runtime.*
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import app.turbomusic.Prefs
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

/** One thing in a list, whatever it is: a song, an album, an artist, an era or a playlist. The core says what is in it. */
@Immutable
data class Item(
    val kind: String, val id: String, val title: String, val sub: String, val cover: String?, val covers: List<String>, val round: Boolean, val rating: String?, val average: Boolean,
    val kbps: Int, val plays: Boolean, val kept: Boolean, val hidden: Boolean, val n: Int, val disc: String?, val note: String?, val release: String?, val albumId: String?, val artist: String, val leads: List<Pair<String, String>>,
    /** the colour of the rating, and how often the song was compared */
    val band: String = "none", val count: String = "",
    val memories: Int = 0,
)
fun item(o: JSONObject) = Item(
    o.optString("kind"), o.optString("id"), o.optString("title"), o.text("sub").orEmpty(), o.text("cover"), o.list("covers").texts(), o.optBoolean("round"), o.optJSONObject("badge")?.text("text"), o.optBoolean("average"),
    o.optInt("kbps"), o.optBoolean("plays"), o.optBoolean("kept"), o.optBoolean("hidden"), o.optInt("n"), o.text("disc"), o.text("note"), o.text("release"), o.text("albumId"), o.text("artist").orEmpty(), o.list("leads").each { it.optString("id") to it.optString("title") },
    o.optJSONObject("badge")?.optString("band") ?: "none", o.optJSONObject("badge")?.optString("count").orEmpty(), o.optInt("memories"),
).also { Memory.items.put("${it.kind}/${it.id}", it) }
fun JSONObject.items(k: String): List<Item> = list(k).each(::item)

data class Status(val text: String = "", val reading: Boolean = false, val waiting: Int = 0, val paired: Boolean = true, val here: Boolean = false, val turn: Int = 0, val songs: Int = 0, val albums: Int = 0)

/** What was answered lately. A page somebody comes back to is there at once, and is asked for again behind it. */
object Memory { val answers = LruCache<String, Answer>(60); val items = LruCache<String, Item>(6000) }
/** `it` is null when there is no such thing (any more). */
class Answer(val it: JSONObject?)

/** Asks the core, and asks again when `turn` changes. Null: no answer yet. What was there stays on the screen until the new answer is. */
@Composable
fun answer(op: String, q: JSONObject, turn: Any?): Answer? {
    val key = "$op $q"
    return produceState(Memory.answers.get(key), key, turn) { val a = Answer(withContext(Dispatchers.IO) { Core.get(op, JSONObject(q.toString())) }); Memory.answers.put(key, a); value = a }.value
}

/** The rows of a list that may be thousands long: they are asked for as they come into view, sixty at a time. */
@Stable
class Rows(val list: String, val ids: List<String>) {
    private val here = mutableStateMapOf<Int, List<Item?>>()
    private val kind = when (list) { "songs", "singles" -> "song"; else -> list.dropLast(1) }
    fun at(i: Int): Item? = here[i / PAGE]?.getOrNull(i % PAGE) ?: Memory.items.get("$kind/${ids[i]}")
    suspend fun want(i: Int) {
        val page = i / PAGE
        if (page in here) return
        val part = ids.subList(page * PAGE, minOf(ids.size, (page + 1) * PAGE))
        val got = withContext(Dispatchers.IO) { Core.list("rows", json("list" to list, "ids" to part)) } ?: return
        here[page] = List(part.size) { n -> got.optJSONObject(n)?.let(::item) }
    }
    companion object { const val PAGE = 60 }
}

/** A page: what kind, and of which thing. */
data class Place(val kind: String, val id: String = "", val title: String = "") { val key get() = "$kind/$id" }

/** A page that is open, with what is in the search field on it. Going back finds both as they were. */
@Stable
class Entry(val place: Place, val tab: String, val depth: Int) {
    var words by mutableStateOf(TextFieldValue(""))
    /** filters picked from the suggestions, by their label */
    val chips = mutableStateListOf<Pair<String, JSONObject>>()
    /** the one kind of result that is shown whole */
    var whole by mutableStateOf<String?>(null)
    val searching get() = words.text.isNotBlank() || chips.isNotEmpty()
    /** everything is searched, except where the field narrows the page itself */
    val results get() = searching && place.kind != "library" && place.kind != "settings"
    fun clear() { words = TextFieldValue(""); chips.clear(); whole = null }
}

class Said(val text: String, val undo: (() -> Unit)? = null)

class Store : ViewModel() {
    private var asked by mutableStateOf(dock().first())
    /** the open place of the dock; one that was taken out of it gives way to the library, or to the first */
    val tab: String get() = dock().let { d -> if (asked in d) asked else if ("library" in d) "library" else d.first() }
    // a list that has its own place is the library's page, held to that list
    private val stacks = PAGES.associate { it.id to mutableStateListOf(Entry(if (it.list) Place("library", it.id) else Place(it.id), it.id, 0)) }
    private val pages get() = stacks.getValue(tab)
    val here get() = pages.last()
    /** the sheet that chooses the dock's pages */
    var docking by mutableStateOf(false)
    val place get() = here.place
    /** goes up when the dock is pressed on the page that is open already: it goes to its top */
    var tops by mutableIntStateOf(0)

    var status by mutableStateOf(read()); private set
    var queueTurn by mutableIntStateOf(0); private set
    var offlineTurn by mutableIntStateOf(0); private set
    var lyricsTurn by mutableIntStateOf(0); private set
    /** goes up when a thumb or a memory was given or taken back */
    var markTurn by mutableIntStateOf(0); private set
    /** goes up when Home asks about two other songs */
    var askTurn by mutableIntStateOf(0); private set
    /** pages are asked for again when the library or what is on this phone changes */
    val turn get() = status.turn to offlineTurn

    /** the full-screen player */
    var full by mutableStateOf(false)
    var face by mutableStateOf("cover")
    var queue by mutableStateOf(false)
    /** "Play on a device" */
    var casting by mutableStateOf(false)
    /** how far the player is up: 0 the bar, 1 the whole screen. A finger on the bar pulls it. */
    val up = Animatable(0f)
    /** lineups of the queue that are folded away, by their name */
    val folded = mutableStateListOf<String>()
    var info by mutableStateOf<Item?>(null)
    /** what is said at the bottom for a moment, and how to undo it if it can be */
    var said by mutableStateOf<Said?>(null)
    /** the last thing saved was an answer, so there is one to take back */
    var votes by mutableIntStateOf(0); private set
    var notice: String?
        get() = said?.text
        set(v) { said = v?.let { Said(it) } }
    /** a pairing code that was shared to the app */
    var offered by mutableStateOf<String?>(null)
    var pairing by mutableStateOf(false); private set
    var pairError by mutableStateOf<String?>(null)
    /** the small sheet that moves the lyrics earlier or later */
    var timing by mutableStateOf(false)

    init {
        viewModelScope.launch { Core.news.collect { when (it) {
            "queue" -> queueTurn++
            "offline" -> offlineTurn++
            "lyrics" -> lyricsTurn++
            "marks" -> markTurn++
            "question" -> askTurn++
            "devices" -> Deck.hearOthers()
            else -> status = withContext(Dispatchers.IO) { read() }
        } } }
        viewModelScope.launch { status = withContext(Dispatchers.IO) { read() } }
    }
    private fun read() = Core.get("status")!!.let { Status(it.optString("text"), it.optBoolean("reading"), it.optInt("waiting"), it.optBoolean("paired"), it.optBoolean("here"), it.optInt("turn"), it.optInt("songs"), it.optInt("albums")) }

    fun go(to: Place) { full = false; queue = false; info = null; if (to != place || here.results) pages.add(Entry(to, tab, here.depth + 1)) }
    fun visit(t: String) { val s = stacks.getValue(t); if (t != tab) asked = t else if (s.size > 1) s.removeRange(1, s.size) else if (here.searching) here.clear() else tops++ }
    /** false: there is nothing left to go back from */
    val canBack get() = here.searching || here.depth > 0 || tab != dock().first()
    fun back() { val e = here; if (e.whole != null) e.whole = null else if (e.searching) e.clear() else if (e.depth > 0) pages.removeAt(pages.lastIndex) else asked = dock().first() }

    fun tell(op: String, q: JSONObject = JSONObject(), then: (JSONObject?) -> Unit = {}) { viewModelScope.launch { then(withContext(Dispatchers.IO) { Core.get(op, q) }) } }
    fun sync() { if (status.paired) tell("sync") }
    fun prefs() { viewModelScope.launch(Dispatchers.IO) { Prefs.tell() } }

    fun pair(q: JSONObject) { pairing = true; pairError = null; tell("pair", q) { a -> pairing = false; pairError = a?.text("error") ?: if (a == null) "The code could not be read" else null; if (pairError == null) { offered = null; Memory.answers.evictAll() } } }
    fun leave() { Deck.player?.run { stop(); clearMediaItems() }; tell("leave") { Memory.answers.evictAll(); Memory.items.evictAll() } }

    // ---- playing

    /** `from`: the list a song was picked in; it plays on from there. */
    fun play(i: Item, from: JSONObject? = null, shuffle: Boolean = false) {
        if (!i.plays) { notice = if (i.kind == "song") "There is no sound file for this song yet" else "There is nothing to play in here yet"; return }
        val q = if (from != null) JSONObject(from.toString()).put("first", i.id) else of(i)
        Deck.play(q.apply { if (shuffle) put("shuffle", true) })
    }
    fun of(i: Item) = json("kind" to i.kind, "id" to i.id, "release" to i.release, "title" to i.title, "name" to i.title)
    /** the same, with the list a song was picked in: a lineup says where it is from */
    private fun out(i: Item, from: JSONObject?) = of(i).apply { if (from != null) { val whole = from.text("from") == null; put("from", from.text(if (whole) "kind" else "from")); put("fromId", from.text(if (whole) "id" else "fromId")); put("name", from.text("name")) } }
    fun next(i: Item, from: JSONObject? = null) { Deck.run("next", out(i, from)); notice = "${i.title} plays next" }
    fun last(i: Item, from: JSONObject? = null) { Deck.run("last", out(i, from)); notice = "${i.title} plays last" }

    // ---- thumbs and memories

    fun thumb(i: Item, up: Boolean) = marked("thumb", i, up, if (up) "Thumbs up for ${i.title}" else "Thumbs down for ${i.title}")
    fun remember(i: Item, more: Boolean) = marked("memory", i, more, if (more) "A memory added to ${i.title}" else "A memory removed from ${i.title}")
    private fun marked(op: String, i: Item, more: Boolean, words: String?) = saved(op, json("id" to i.id, "more" to more), words)
    /** The same on buttons in sight, which show it themselves. */
    fun mark(op: String, id: String, more: Boolean) = saved(op, json("id" to id, "more" to more), null)
    /** An answer to which of two songs is better. */
    fun vote(of: JSONObject, said: String?) = saved("vote", of, said)
    fun unvote() = tell("unmark") { b -> counted(b); b?.text("error")?.let { notice = it } }
    /** The last answer about two, also when a thumb was given since. */
    fun takeBack() = tell("unmark", json("vote" to true)) { b -> counted(b); b?.text("error")?.let { notice = it } }
    /** Every ranking answer this installation ever gave, at home too once it is sent. */
    fun takeBackAll(then: () -> Unit) = tell("answers", json("all" to true)) { a ->
        counted(a)
        notice = a?.text("error") ?: a?.optInt("taken")?.let { if (it == 1) "1 answer was taken back" else "$it answers were taken back" }
        then()
    }
    private fun counted(a: JSONObject?) { if (a?.has("votes") == true) votes = a.optInt("votes") }
    private fun saved(op: String, q: JSONObject, words: String?) = tell(op, q) { a ->
        val wrong = a?.text("error")
        counted(a)
        if (wrong != null) notice = wrong else if (a != null && words != null) said = Said(words) { said = null; unvote() }
    }

    fun keep(i: Item, on: Boolean) { tell(if (on) "keep" else "drop", of(i)); if (on) notice = "${i.title} is being kept on this phone" }
}
