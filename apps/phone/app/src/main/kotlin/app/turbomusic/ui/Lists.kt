// Home, the Library and what a search finds.
package app.turbomusic.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import kotlinx.coroutines.delay
import org.json.JSONObject
import turbonzl.kit.*

val LISTS = listOf("albums", "artists", "songs", "singles", "eras", "playlists")
fun listName(list: String) = list.replaceFirstChar { it.uppercase() }

/** Goes to the top of the page when its place in the dock is pressed again. */
@Composable
fun ToTop(store: Store, top: suspend () -> Unit) { val first = remember { store.tops }; LaunchedEffect(store.tops) { if (store.tops != first) top() } }

@Composable
fun Home(store: Store, room: PaddingValues) {
    val a = answer("home", JSONObject(), store.turn to Deck.now?.id)?.it
    val state = rememberLazyListState()
    ToTop(store) { state.animateScrollToItem(0) }
    val recent = remember(a) { a?.items("recent").orEmpty() }
    val added = remember(a) { a?.items("added").orEmpty() }
    val resume = remember(a) { a?.optJSONObject("resume")?.let { item(it) to it.optDouble("share", 0.0).toFloat() } }
    StaysAtStart(state, listOf(store.status.text.isNotEmpty(), resume != null && !Deck.playing, recent.isNotEmpty(), added.isNotEmpty()))
    LazyColumn(Modifier.fillMaxSize(), state, room) {
        // nothing is said while all is well
        if (store.status.text.isNotEmpty()) item("status") { Row(Modifier.fillMaxWidth().padding(start = 6.dp, top = 4.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { if (store.status.reading) Loading(Modifier.size(24.dp)) else Glyph(R.drawable.ic_cloud_off, null, Modifier.size(20.dp), LocalPalette.current.muted); Small(store.status.text) } }
        if (resume != null && !Deck.playing) item("resume") { Resume(resume.first, resume.second) }
        if (recent.isNotEmpty()) item("recent") { Shelf(store, "Recently played", recent) }
        if (added.isNotEmpty()) item("added") { Shelf(store, "Latest additions", added) }
        if (a != null && recent.isEmpty() && added.isEmpty() && store.status.here && !store.status.reading) item("empty") { Blank(R.drawable.ic_disc_3, "There is no music in your library yet. What you add in TurboMusic on your computer shows up here.") }
    }
}

/** Where you were: one press plays on from there. */
@Composable
private fun Resume(i: Item, share: Float) = Row(Modifier.padding(bottom = 14.dp).fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 18.dp))).clickable(onClickLabel = "Play on") { Deck.resume() }.padding(6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
    Cover(i, 84.dp)
    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Text("Play on", style = MaterialTheme.typography.labelMedium, color = LocalPalette.current.accent)
        Text(i.title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(i.artist, style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Along(share, Modifier.padding(top = 4.dp))
    }
    Glyph(R.drawable.ic_play, null, Modifier.padding(end = 10.dp).size(24.dp), LocalPalette.current.fg)
}

@Composable
fun Library(store: Store, e: Entry, room: PaddingValues) {
    val list = e.place.id.ifEmpty { Prefs.libraryList }
    val along = rememberScrollState()
    WholeList(store, list, e, room, "library") {
        // with its own place in the dock, a list is only that list
        if (e.place.id.isEmpty()) Row(Modifier.fillMaxWidth().horizontalScroll(along).padding(horizontal = 4.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) { for (l in LISTS) Chip(listName(l), l == list) { Prefs.libraryList = l } }
    }
}

/** One kind of thing, all of it or what the words and filters leave, with its order. `place`: whose order it is. */
@Composable
private fun WholeList(store: Store, list: String, e: Entry, room: PaddingValues, place: String, head: @Composable () -> Unit) {
    var words by remember { mutableStateOf(e.words.text) }
    LaunchedEffect(e.words.text) { if (words != e.words.text) { delay(120); words = e.words.text } }
    key(list) {
        var sort by remember { mutableStateOf(Prefs.shown(list, "sort", "")) }
        var desc by remember { mutableStateOf(Prefs.shown(list, "desc", "")) }
        var covers by remember { mutableStateOf(Prefs.shown(list, "covers", if (list == "songs" || list == "playlists") "no" else "yes") == "yes") }
        var hidden by remember { mutableStateOf(Prefs.shown(list, "hidden", "no") == "yes") }
        val chips = e.chips.map { it.second }
        val q = json("list" to list, "words" to words, "chips" to chips, "sort" to sort.ifEmpty { null }, "desc" to if (desc.isEmpty()) null else desc == "yes", "hidden" to hidden)
        val a = answer("list", q, store.turn)?.it
        val state = rememberSaveable(saver = LazyGridState.Saver) { LazyGridState() }
        ToTop(store) { state.animateScrollToItem(0) }
        // another order or another search starts at the top; coming back does not
        val asked = "$words $chips $sort $desc $hidden $covers"
        var seen by rememberSaveable { mutableStateOf(asked) }
        LaunchedEffect(a) { if (seen != asked) { seen = asked; state.scrollToItem(0) } }
        val ids = remember(a) { a?.list("ids")?.texts().orEmpty() }
        val rows = remember(ids, store.turn) { Rows(list, ids) }
        val songs = list == "songs" || list == "singles"
        val from = remember(ids) { json("ids" to ids, "from" to "search", "name" to if (words.isBlank() && chips.isEmpty()) listName(list) else "Search") }
        val above: LazyGridScope.() -> Unit = {
            item("head", { GridItemSpan(maxLineSpan) }) { head() }
            item("order", { GridItemSpan(maxLineSpan) }) {
                val orders = a?.list("orders")?.each { Triple(it.optString("key"), it.optString("label"), it.optBoolean("desc")) }.orEmpty()
                val now = a?.optString("sort")
                val down = a?.optBoolean("desc") == true
                Row(Modifier.fillMaxWidth().heightIn(min = 50.dp).padding(start = 4.dp, top = 6.dp, bottom = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    if (orders.isNotEmpty()) OrderPill(orders.firstOrNull { it.first == now }?.second.orEmpty(), !down, buildList {
                        for ((k, label, _) in orders) add(MenuItem(label, on = k == now) { sort = k; desc = ""; Prefs.show(list, "sort", k); Prefs.show(list, "desc", "") })
                        add(MenuItem("Covers", on = covers, group = true, icon = R.drawable.ic_layout_grid) { covers = true; Prefs.show(list, "covers", "yes") })
                        add(MenuItem("List", on = !covers, icon = R.drawable.ic_list) { covers = false; Prefs.show(list, "covers", "no") })
                        if (hidden || (a?.optInt("left") ?: 0) > 0) add(MenuItem("Show what is hidden", on = hidden, group = true, icon = R.drawable.ic_eye) { hidden = !hidden; Prefs.show(list, "hidden", if (hidden) "yes" else "no") })
                    }, "Change the order", "Turn the order round") { desc = if (down) "no" else "yes"; Prefs.show(list, "desc", desc) }
                    Spacer(Modifier.weight(1f))
                    if (songs && ids.isNotEmpty()) IconKey(R.drawable.ic_shuffle, "Shuffle these songs", size = 40.dp) { Deck.play(JSONObject(from.toString()).put("shuffle", true)) }
                }
            }
            if (a != null && ids.isEmpty()) item("none", { GridItemSpan(maxLineSpan) }) {
                if (store.status.reading || !store.status.here) Row(Modifier.fillMaxWidth().padding(top = 60.dp), horizontalArrangement = Arrangement.Center) { Loading(Modifier.size(36.dp)) }
                else Blank(if (e.searching) R.drawable.ic_search else R.drawable.ic_disc_3, if (e.searching) "Nothing here goes by that" else "There are no $list yet")
            }
        }
        Listing(store, rows, covers, room, state, if (songs && (place == "library" || Prefs.searchAll)) ({ from }) else null, head = above)
    }
}

/** What a search finds, a few of each kind; one kind can be shown whole. */
@Composable
fun Results(store: Store, e: Entry, room: PaddingValues) {
    val whole = e.whole
    if (whole != null) {
        WholeList(store, whole, e, room, "search") { Title(listName(whole)) }
        return
    }
    var words by remember { mutableStateOf(e.words.text) }
    LaunchedEffect(e.words.text) { if (words != e.words.text) { delay(120); words = e.words.text } }
    val a = answer("search", json("words" to words, "chips" to e.chips.map { it.second }, "most" to 6), store.turn)?.it
    val groups = remember(a) { a?.list("groups")?.each { Found(it.optString("list"), it.optString("title"), it.optInt("count"), it.items("rows"), it.list("ids").texts()) }.orEmpty() }
    val state = rememberLazyListState()
    LazyColumn(Modifier.fillMaxSize(), state, room) {
        for (g in groups) {
            item(g.list) { Title(g.title, Modifier.padding(top = 4.dp), if (g.count > g.rows.size) "All ${g.count}" else null) { e.whole = g.list } }
            val from = if (g.list == "songs" && Prefs.searchAll) json("ids" to g.ids, "from" to "search", "name" to "Search") else null
            items(g.rows, key = { "${g.list}/${it.id}" }) { ListRow(store, it, from = from) }
        }
        if (a != null && groups.isEmpty()) item("none") { Blank(R.drawable.ic_search, "Nothing here goes by that") }
    }
}
private class Found(val list: String, val title: String, val count: Int, val rows: List<Item>, val ids: List<String>)
