// Home, the Library and what a search finds.
package app.turbomusic.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridItemSpan
import androidx.compose.foundation.lazy.grid.LazyGridScope
import androidx.compose.foundation.lazy.grid.LazyGridState
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import app.turbomusic.play.Taste
import kotlinx.coroutines.delay
import org.json.JSONObject
import turbonzl.kit.*


/** Goes to the top of the page when its place in the dock is pressed again. */
@Composable
fun ToTop(store: Store, top: suspend () -> Unit) { val first = remember { store.tops }; LaunchedEffect(store.tops) { if (store.tops != first) top() } }

/** One part of a page, as the core describes it (`home.rs`). */
private class Section(val id: String, val part: Part, val title: String, val icon: Icon?, val rows: List<Item>, val label: String, val text: String, val quiet: Boolean, val act: JSONObject?, val picks: List<Pressed>)
/** What can be pressed in it besides. With an icon it stands beside the title. */
private class Pressed(val label: String, val icon: Icon?, val said: String, val deed: Deed, val of: JSONObject)
private fun section(o: JSONObject) = Section(o.optString("id"), Part.valueOf(o.optString("part")), o.optString("title"), o.text("icon")?.let(Icon::valueOf), o.items("rows"), o.optString("label"), o.optString("text"), o.optBoolean("quiet"), o.optJSONObject("act")?.optJSONObject("of"),
    o.list("picks").each { val a = it.getJSONObject("act"); Pressed(it.optString("label"), it.text("icon")?.let(Icon::valueOf), it.optString("said"), Deed.valueOf(a.optString("act")), a.optJSONObject("of") ?: JSONObject()) })

/** What is on it, in which order and with which words is the core's; this only draws it. */
@Composable
fun Home(store: Store, room: PaddingValues) {
    val a = answer("home", JSONObject(), Triple(store.turn, Deck.now?.id, store.askTurn))?.it
    val state = rememberLazyListState()
    ToTop(store) { state.animateScrollToItem(0) }
    val all = remember(a) { a?.list("sections")?.each(::section).orEmpty() }.filter { !it.quiet || !Deck.playing }
    StaysAtStart(state, listOf(store.status.text.isNotEmpty()) + all.map { it.id })
    LazyColumn(Modifier.fillMaxSize(), state, room, verticalArrangement = Arrangement.spacedBy(14.dp)) {
        // nothing is said while all is well
        if (store.status.text.isNotEmpty()) item("status") { Row(Modifier.fillMaxWidth().padding(start = 6.dp, top = 4.dp, bottom = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { if (store.status.reading) Loading(Modifier.size(24.dp)) else Glyph(R.drawable.ic_cloud_off, null, Modifier.size(20.dp), LocalPalette.current.muted); Small(store.status.text) } }
        for (s in all) item(s.id) { when (s.part) {
            Part.Resume -> s.rows.firstOrNull()?.let { Resume(it, s, Modifier.animateItem()) }
            Part.Shelf -> Box(Modifier.animateItem()) { Shelf(store, s.title, s.rows) }
            Part.Rows -> Column(Modifier.animateItem().padding(bottom = 10.dp)) { Title(s.title); for (i in s.rows) ListRow(store, i, from = s.act) }
            Part.Mix -> Mix(s, Modifier.animateItem().padding(bottom = 10.dp))
            Part.Note -> s.rows.firstOrNull()?.let { FromNote(it, s, Modifier.animateItem()) }
            Part.Duel -> Duel(store, s, Modifier.animateItem().padding(bottom = 10.dp))
            Part.Blank -> Blank((s.icon ?: Icon.Disc3).drawable, s.title)
        } }
    }
}

/** Where you were, in the colours of its cover: one press anywhere on it goes on from there, with its album. */
@Composable
private fun Resume(i: Item, s: Section, modifier: Modifier) {
    val own = mood(i.cover).inks.distinct()
    val ink = List(3) { animateColorAsState(own.getOrElse(it) { own.last() }, tween(400), label = "ink").value }
    val source = remember { MutableInteractionSource() }
    val round = maxOf(LocalLook.current.card, 4.dp) * 1.2f
    val dark = Color(0xFF1B0F1C)
    Column(modifier.fillMaxWidth().squeeze(source, 0.985f).clip(RoundedCornerShape(round)).drawBehind {
        // the first colour lies over the middle, the others come in from two corners
        drawRect(ink[0])
        val far = 0.95f * maxOf(size.width, size.height)
        for ((at, c) in listOf(Offset.Zero to ink[1], Offset(size.width, size.height) to ink[2])) drawRect(Brush.radialGradient(*List(7) { val t = 1 - it / 6f; it / 6f to c.copy(alpha = t * t * (3 - 2 * t)) }.toTypedArray(), center = at, radius = far))
    }.clickable(source, LocalIndication.current, onClickLabel = s.label) { s.act?.let { Deck.run("resume", JSONObject(it.toString())) } }.padding(18.dp), verticalArrangement = Arrangement.spacedBy(16.dp)) {
        val soft = Color.White.copy(alpha = 0.82f)
        Text(s.title, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = soft)
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            Cover(i, 132.dp, round = maxOf(round - 10.dp, 0.dp))
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(i.title, style = MaterialTheme.typography.headlineSmall, fontWeight = FontWeight.Bold, color = Color.White, maxLines = 3, overflow = TextOverflow.Ellipsis)
                Text(i.artist, style = MaterialTheme.typography.bodyMedium, color = soft, maxLines = 2, overflow = TextOverflow.Ellipsis)
            }
        }
        // drawn as a button; the whole card is one
        Row(Modifier.clip(RoundedCornerShape(minOf(LocalLook.current.control, 24.dp))).background(Color.White).height(48.dp).padding(start = 18.dp, end = 22.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(9.dp)) {
            Glyph(R.drawable.ic_play, null, Modifier.size(18.dp), dark)
            Text(s.label, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.Bold, color = dark, maxLines = 1)
        }
    }
}

/** Two covers beside each other: pressed, a few seconds of the song are heard. Under them what can be answered. */
@Composable
private fun Duel(store: Store, s: Section, modifier: Modifier) = Column(modifier.fillMaxWidth()) {
    val run = { b: Pressed -> when (b.deed) { Deed.Vote -> { Taste.stop(); store.vote(b.of, b.said) }; Deed.Another -> { Taste.stop(); store.tell("another") }; else -> {} } }
    DisposableEffect(Unit) { onDispose { Taste.stop() } }
    LaunchedEffect(store.full) { if (store.full) Taste.stop() }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
        Title(s.title, Modifier.weight(1f))
        for (b in s.picks) if (b.icon != null) IconKey(b.icon.drawable, b.label, bare = true) { run(b) }
    }
    // the next two come in where these were, and nothing around them moves
    AnimatedContent(s.rows, Modifier.padding(horizontal = 6.dp), transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(160)) }, contentKey = { it.map(Item::id) }, label = "question") { two ->
        Row(horizontalArrangement = Arrangement.spacedBy(14.dp)) {
            // each answer for a song is the width of its cover, right under it
            for ((n, i) in two.withIndex()) Column(Modifier.weight(1f)) {
                Listen(store, i, "${s.label} ${i.title}", Modifier.fillMaxWidth())
                s.picks.filter { it.icon == null && !it.of.isNull("winner") }.getOrNull(n)?.let { b -> KButton(b.label, Modifier.fillMaxWidth().padding(top = 10.dp).semantics { contentDescription = b.said }) { run(b) } }
            }
        }
    }
    for (b in s.picks) if (b.icon == null && b.of.isNull("winner")) KButton(b.label, Modifier.align(Alignment.CenterHorizontally).padding(top = 8.dp).semantics { contentDescription = b.said }) { run(b) }
}
@Composable
private fun Listen(store: Store, i: Item, name: String, modifier: Modifier) {
    val context = LocalContext.current
    val source = remember { MutableInteractionSource() }
    val on = Taste.on == i.id
    val dim by animateFloatAsState(if (on) 1f else 0f, tween(180), label = "heard")
    Column(modifier.squeeze(source).semantics { contentDescription = name; selected = on }.handy({ menuOf(store, i) }, i.title, source) { Taste.press(context, i.id) }) {
        BoxWithConstraints(Modifier.fillMaxWidth().aspectRatio(1f), contentAlignment = Alignment.Center) {
            Cover(i, maxWidth, round = minOf(LocalLook.current.card, 14.dp))
            if (dim > 0f) Box(Modifier.size(64.dp).graphicsLayer { alpha = dim }.background(Color.Black.copy(alpha = 0.55f), CircleShape), contentAlignment = Alignment.Center) {
                if (Taste.loading) Loading(Modifier.size(34.dp)) else {
                    var share by remember { mutableFloatStateOf(0f) }
                    LaunchedEffect(on) { while (on) withFrameNanos { share = Taste.share } }
                    Canvas(Modifier.fillMaxSize().padding(5.dp)) {
                        val line = Stroke(3.dp.toPx(), cap = StrokeCap.Round)
                        drawArc(Color.White.copy(alpha = 0.25f), 0f, 360f, false, style = line)
                        drawArc(Color.White, -90f, 360f * share, false, style = line)
                    }
                    Glyph(R.drawable.ic_pause, null, Modifier.size(22.dp), Color.White)
                }
            }
        }
        Text(i.title, Modifier.padding(top = 8.dp), style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        Text(i.artist, style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

/** A few covers over each other, what they are, and one button. */
@Composable
private fun Mix(s: Section, modifier: Modifier) = Row(modifier.fillMaxWidth().padding(horizontal = 6.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
    val p = LocalPalette.current
    Row(horizontalArrangement = Arrangement.spacedBy((-24).dp)) { for ((n, i) in s.rows.withIndex()) Box(if (n == 0) Modifier else Modifier.drawBehind { val e = 3.dp.toPx(); drawRoundRect(p.bg, Offset(-e, -e), Size(size.width + 2 * e, size.height + 2 * e), CornerRadius(12.dp.toPx())) }) { Cover(i, 56.dp, round = 10.dp) } }
    Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        Text(s.title, Modifier.semantics { heading() }, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
        Small(s.text)
    }
    IconKey(R.drawable.ic_play, s.label, size = 48.dp, on = true) { s.act?.let { Deck.play(JSONObject(it.toString())) } }
}

/** A note: three lines of it, and the rest where it stands when it is pressed. */
@Composable
private fun FromNote(i: Item, s: Section, modifier: Modifier) = Column(modifier) {
    Title(s.title)
    var whole by rememberSaveable(i.id) { mutableStateOf(false) }
    var more by remember { mutableStateOf(false) }
    Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 14.dp))).then(if (more || whole) Modifier.clickable { whole = !whole } else Modifier).padding(6.dp).animateContentSize(spring(dampingRatio = 0.9f, stiffness = 400f)), horizontalArrangement = Arrangement.spacedBy(14.dp)) {
        Cover(i, 64.dp)
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(i.title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, maxLines = 2, overflow = TextOverflow.Ellipsis)
            Text(s.text, style = MaterialTheme.typography.bodyMedium, color = LocalPalette.current.fg.mix(LocalPalette.current.muted, 0.35f), maxLines = if (whole) Int.MAX_VALUE else 3, overflow = TextOverflow.Ellipsis, onTextLayout = { if (!whole) more = it.hasVisualOverflow })
        }
    }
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
