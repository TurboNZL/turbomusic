@file:OptIn(androidx.compose.foundation.layout.ExperimentalLayoutApi::class)

// The page of one thing: an album, an artist, an era, a playlist, or a list of songs that belongs to one of them. They are all built the same way.
package app.turbomusic.ui

import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.LazyListScope
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.rememberLazyGridState
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import app.turbomusic.R
import app.turbomusic.core.*
import kotlinx.coroutines.launch
import org.json.JSONObject
import turbonzl.kit.*

private class Note(val id: String, val title: String, val text: String)
private fun JSONObject.notes() = list("notes").each { Note(it.optString("id"), it.optString("title"), it.optString("text")) }

/** The top of every page: the picture, the name, one line about it, and Play. `by`: who made it, each one a way to their page. */
@Composable
private fun Head(store: Store, i: Item, by: List<Pair<String, String>>, about: List<String?>, play: () -> Unit, shuffle: () -> Unit) {
    val p = LocalPalette.current
    val type = MaterialTheme.typography
    Column(Modifier.fillMaxWidth().padding(top = 8.dp, bottom = 14.dp), horizontalAlignment = Alignment.CenterHorizontally) {
        Cover(i, 216.dp, round = 14.dp)
        Text(i.title, Modifier.padding(top = 16.dp, start = 10.dp, end = 10.dp).semantics { heading() }, style = type.headlineSmall, fontWeight = FontWeight.Bold, textAlign = TextAlign.Center)
        if (by.isNotEmpty()) FlowRow(horizontalArrangement = Arrangement.Center) {
            for ((id, name) in by) Text(name, Modifier.clip(RoundedCornerShape(10.dp)).clickable { store.go(Place("artist", id)) }.padding(horizontal = 8.dp, vertical = 5.dp), style = type.titleMedium, color = p.accent)
        }
        Row(Modifier.padding(top = 4.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val line = about.filterNot { it.isNullOrBlank() }.joinToString(" · ")
            if (line.isNotEmpty()) Text(line, Modifier.weight(1f, fill = false), style = type.bodyMedium, color = p.muted, textAlign = TextAlign.Center)
            Rated(i)
        }
        Row(Modifier.padding(top = 14.dp).widthIn(max = 420.dp).fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            KButton("Play", Modifier.weight(1f), strong = true, enabled = i.plays, onClick = play)
            KButton("Shuffle", Modifier.weight(1f), enabled = i.plays, onClick = shuffle)
            Dots("page", { menuOf(store, i).drop(if (i.plays) 2 else 0) }, i.title, size = 44.dp, bare = false)
        }
    }
}

/** Waits for the answer, and says so when the thing is gone. */
@Composable
private fun Page(store: Store, a: Answer?, room: PaddingValues, state: LazyListState = rememberLazyListState(), content: LazyListScope.(JSONObject) -> Unit) {
    val here = a?.it
    if (here != null) { ToTop(store) { state.animateScrollToItem(0) }; LazyColumn(Modifier.fillMaxSize(), state, room) { content(here) } }
    else if (a != null && store.status.here && !store.status.reading) Box(Modifier.fillMaxSize().padding(room)) { Blank(R.drawable.ic_disc_3, "This is not in your library any more") }
    else if (a != null) Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Loading(Modifier.size(36.dp)) }
}

private fun LazyListScope.notes(all: List<Note>) {
    if (all.isEmpty()) return
    item("notes") { Title("Notes") }
    items(all.size, { "note/${all[it].id}" }) { n -> NoteText(all[n]) }
}
/** A long note shows its beginning; a press opens it, and the next one folds it again. */
@Composable
private fun NoteText(n: Note) {
    var whole by rememberSaveable { mutableStateOf(false) }
    Column(Modifier.fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 14.dp))).clickable { whole = !whole }.padding(horizontal = 6.dp, vertical = 8.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        if (n.title.isNotBlank()) Text(n.title, style = MaterialTheme.typography.titleSmall)
        Text(n.text, style = MaterialTheme.typography.bodyMedium, color = LocalPalette.current.muted, maxLines = if (whole) Int.MAX_VALUE else 5, overflow = androidx.compose.ui.text.style.TextOverflow.Ellipsis)
    }
}

@Composable
fun AlbumPage(store: Store, id: String, room: PaddingValues) {
    var release by rememberSaveable { mutableStateOf<String?>(null) }
    val a = answer("album", json("id" to id, "release" to release), store.turn)
    val state = rememberLazyListState()
    val scope = rememberCoroutineScope()
    val here = a?.it
    val songs = remember(a) { here?.items("songs").orEmpty() }
    val editions = remember(a) { here?.list("editions")?.each { it to Item("album", id, it.optString("title"), it.text("sub").orEmpty(), it.text("cover"), emptyList(), false, null, false, 0, true, false, false, 0, null, null, it.optString("id"), null, "", emptyList()) }.orEmpty() }
    val me = remember(a) { here?.let(::item)?.let { i -> i.copy(release = editions.firstOrNull { it.first.optBoolean("on") }?.second?.release ?: if (here.optBoolean("allSongs")) "all" else null) } }
    val singles = remember(a) { here?.items("singles").orEmpty() }
    val eras = remember(a) { here?.items("eras").orEmpty() }
    val notes = remember(a) { here?.notes().orEmpty() }
    fun choose(r: String) { release = r; scope.launch { state.animateScrollToItem(0) } }
    Page(store, a, room, state) { v ->
        val i = me ?: return@Page
        val from = json("kind" to "album", "id" to id, "release" to i.release)
        item("head") { Head(store, i, i.leads, listOf(v.text("date"), v.text("length"), if (v.optBoolean("vault")) "From the vault" else null), { store.play(i) }, { store.play(i, shuffle = true) }) }
        itemsIndexed(songs, key = { n, s -> "song/${s.id} $n" }) { _, s ->
            if (s.disc != null) Text(s.disc, Modifier.padding(start = 10.dp, top = 14.dp, bottom = 4.dp).semantics { heading() }, style = MaterialTheme.typography.titleSmall, color = LocalPalette.current.muted)
            ListRow(store, s, from = from, numbered = true, sub = if (s.sub == v.text("artist") || s.leads == i.leads) "" else s.sub)
        }
        item("gap") { Spacer(Modifier.height(14.dp)) }
        val others = editions.filter { !it.first.optBoolean("on") }.map { it.second } + if (v.optBoolean("offerAll") && !v.optBoolean("allSongs")) listOf(i.copy(title = "All songs", sub = "", release = "all")) else emptyList()
        if (others.isNotEmpty()) item("editions") { Shelf(store, "Other releases", others) { it.release?.let(::choose) } }
        if (singles.isNotEmpty()) item("singles") { Shelf(store, "Singles", singles) }
        if (eras.isNotEmpty()) item("eras") { Shelf(store, "Eras", eras) }
        notes(notes)
        val genres = v.list("genres").texts()
        if (genres.isNotEmpty()) item("genres") { Box(Modifier.padding(6.dp)) { Small(genres.joinToString(", ")) } }
    }
}

@Composable
fun ArtistPage(store: Store, id: String, room: PaddingValues) {
    val a = answer("artist", json("id" to id), store.turn)
    val here = a?.it
    val shelves = remember(a) { listOf("albums" to "Albums", "singles" to "Singles", "eras" to "Eras", "vault" to "From the vault").map { (k, name) -> Triple(k, name, here?.items(k).orEmpty()) } }
    val top = remember(a) { here?.items("top").orEmpty() }
    val notes = remember(a) { here?.notes().orEmpty() }
    val me = remember(a) { here?.let(::item) }
    val songs = remember(a) { here?.list("songs")?.texts().orEmpty() }
    val features = remember(a) { Rows("songs", here?.list("features")?.texts().orEmpty()) }
    Page(store, a, room) { v ->
        val i = me ?: return@Page
        val also = v.list("aliases").texts()
        item("head") { Head(store, i, emptyList(), listOf(if (also.isEmpty()) null else "Also " + also.take(3).joinToString(", ")), { store.play(i) }, { store.play(i, shuffle = true) }) }
        fun shelf(n: Int) { val (k, name, all) = shelves[n]; if (all.isNotEmpty()) item(k) { Shelf(store, name, all) } }
        shelf(0)
        shelf(1)
        if (top.isNotEmpty()) {
            item("songs") { Title("Songs", more = if (songs.size > top.size) "All ${songs.size}" else null) { store.go(Place("songs", id, i.title)) } }
            items(top.size, { "song/${top[it].id}" }) { n -> ListRow(store, top[n], from = json("ids" to songs, "from" to "artist", "fromId" to id, "name" to i.title)) }
        }
        if (features.ids.isNotEmpty()) {
            item("features") { Title("Appears on", Modifier.padding(top = 8.dp), if (features.ids.size > 5) "All ${features.ids.size}" else null) { store.go(Place("features", id, i.title)) } }
            items(minOf(5, features.ids.size), { "feature/${features.ids[it]}" }) { n -> LaunchedEffect(features) { features.want(n) }; features.at(n)?.let { ListRow(store, it) } ?: Spacer(Modifier.height(60.dp)) }
        }
        item("gap") { Spacer(Modifier.height(10.dp)) }
        shelf(2)
        shelf(3)
        notes(notes)
    }
}

@Composable
fun EraPage(store: Store, id: String, room: PaddingValues) {
    val a = answer("era", json("id" to id, "sort" to "released", "desc" to false), store.turn)
    val here = a?.it
    val me = remember(a) { here?.let(::item) }
    val all = remember(a) { here?.items("items").orEmpty() }
    val lists = remember(a) { here?.items("playlists").orEmpty() }
    val notes = remember(a) { here?.notes().orEmpty() }
    Page(store, a, room) { v ->
        val i = me ?: return@Page
        item("head") { Head(store, i.copy(plays = v.list("ids").length() > 0), emptyList(), listOf(i.sub), { store.play(i) }, { store.play(i, shuffle = true) }) }
        v.text("text")?.let { t -> item("text") { Words(t) } }
        items(all.size, { "${all[it].kind}/${all[it].id}" }) { n -> ListRow(store, all[n]) }
        item("gap") { Spacer(Modifier.height(14.dp)) }
        if (lists.isNotEmpty()) item("playlists") { Shelf(store, "Playlists", lists) }
        notes(notes)
    }
}

@Composable
fun PlaylistPage(store: Store, id: String, room: PaddingValues) {
    val a = answer("playlist", json("id" to id), store.turn)
    val here = a?.it
    val me = remember(a) { here?.let(::item) }
    val all = remember(a) { here?.items("items").orEmpty() }
    val notes = remember(a) { here?.notes().orEmpty() }
    val from = remember(id) { json("kind" to "playlist", "id" to id) }
    Page(store, a, room) { v ->
        val i = me ?: return@Page
        item("head") { Head(store, i.copy(plays = v.list("ids").length() > 0), emptyList(), emptyList(), { store.play(i) }, { store.play(i, shuffle = true) }) }
        v.text("text")?.let { t -> item("text") { Words(t) } }
        itemsIndexed(all, key = { n, x -> "${x.id} $n" }) { _, x ->
            Column {
                ListRow(store, x, from = if (x.kind == "song") from else null)
                if (x.note != null) Text(x.note, Modifier.padding(start = 66.dp, end = 12.dp, bottom = 8.dp), style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
            }
        }
        if (all.isEmpty()) item("none") { Blank(R.drawable.ic_list_music, "There is nothing in this playlist yet") }
        item("gap") { Spacer(Modifier.height(14.dp)) }
        notes(notes)
    }
}
@Composable
private fun Words(text: String) = Text(text, Modifier.padding(start = 6.dp, end = 6.dp, bottom = 12.dp), style = MaterialTheme.typography.bodyMedium, color = LocalPalette.current.muted)

/** Every song of an artist, or every one they appear on. */
@Composable
fun SongsPage(store: Store, at: Place, room: PaddingValues) {
    val a = answer("artist", json("id" to at.id), store.turn)
    val ids = remember(a) { a?.it?.list(at.kind)?.texts().orEmpty() }
    val rows = remember(ids) { Rows("songs", ids) }
    val from = remember(ids) { json("ids" to ids, "from" to "artist", "fromId" to at.id, "name" to at.title) }
    val state = rememberLazyGridState()
    ToTop(store) { state.animateScrollToItem(0) }
    Listing(store, rows, false, room, state, { from }) { item("head", { GridItemSpan(maxLineSpan) }) { Title(if (at.kind == "features") "${at.title} appears on" else "Songs by ${at.title}") } }
}

/** What there is to know about a song, for who asks. */
@Composable
fun InfoSheet(store: Store, i: Item) {
    val a = answer("info", json("id" to i.id), store.turn)?.it
    Sheet({ store.info = null }, i.title) {
        val state = rememberScrollState()
        Column(Modifier.weight(1f, fill = false).verticalScroll(state).padding(bottom = 16.dp)) {
            for (l in a?.optJSONArray("lines")?.let { x -> List(x.length()) { x.optJSONArray(it) } }.orEmpty()) if (l != null) Row(Modifier.fillMaxWidth().padding(horizontal = 6.dp, vertical = 7.dp), horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Text(l.optString(0), Modifier.width(122.dp), style = MaterialTheme.typography.bodyMedium, color = LocalPalette.current.muted)
                Text(l.optString(1), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
            }
            val who = remember(a) { a?.items("credits").orEmpty() }
            if (who.isNotEmpty()) Title("Credits")
            for (w in who) ListRow(store, w)
            val notes = remember(a) { a?.notes().orEmpty() }
            if (notes.isNotEmpty()) Title("Notes")
            for (n in notes) NoteText(n)
        }
    }
}
