package app.turbomusic.ui

import androidx.compose.animation.core.animateFloatAsState
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.detectVerticalDragGestures
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyListState
import androidx.compose.foundation.lazy.LazyRow
import androidx.compose.foundation.lazy.grid.*
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.layout
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.play.Deck
import app.turbomusic.core.*
import org.json.JSONObject
import turbonzl.kit.*

// The parts every page is made of. The same thing is drawn by the same part everywhere, and answers to the same hand.

/** The core's names of the icons, as this app has them. */
val Icon.drawable: Int get() = when (this) {
    Icon.House -> R.drawable.ic_house; Icon.Library -> R.drawable.ic_library; Icon.Disc3 -> R.drawable.ic_disc_3; Icon.Disc -> R.drawable.ic_disc; Icon.User -> R.drawable.ic_user; Icon.Music -> R.drawable.ic_music
    Icon.Clock -> R.drawable.ic_clock; Icon.ListMusic -> R.drawable.ic_list_music; Icon.ListOrdered -> R.drawable.ic_list_ordered; Icon.Settings -> R.drawable.ic_settings; Icon.Play -> R.drawable.ic_play
    Icon.Shuffle -> R.drawable.ic_shuffle; Icon.ListEnd -> R.drawable.ic_list_end; Icon.ListStart -> R.drawable.ic_list_start; Icon.ArrowDownToLine -> R.drawable.ic_arrow_down_to_line; Icon.Trash2 -> R.drawable.ic_trash_2
    Icon.ThumbsUp -> R.drawable.ic_thumbs_up; Icon.ThumbsDown -> R.drawable.ic_thumbs_down; Icon.Plus -> R.drawable.ic_plus; Icon.Minus -> R.drawable.ic_minus; Icon.Info -> R.drawable.ic_info
    Icon.ExternalLink -> R.drawable.ic_external_link; Icon.X -> R.drawable.ic_x; Icon.Timer -> R.drawable.ic_timer; Icon.Brain -> R.drawable.ic_brain; Icon.RefreshCw -> R.drawable.ic_refresh_cw
}

/** Which marks have no buttons in sight and so are in the menu. */
enum class Marks { NONE, MEMORIES, ALL }

/** What can be done to a thing: the core's menu (native/client, menus.rs), the same in every list, on its own page and in the player. Nothing is added or left out here.
 *  `from`: the list it was picked in; `queued`: its place in the queue; `buttons`: Play and Shuffle are in sight. */
fun menuOf(store: Store, i: Item, from: JSONObject? = null, queued: JSONObject? = null, marks: Marks = Marks.MEMORIES, buttons: Boolean = false, player: Boolean = false): List<MenuItem> {
    val q = json("kind" to i.kind, "id" to i.id, "release" to i.release, "plays" to i.plays, "kept" to i.kept, "memories" to i.memories, "pageKind" to store.place.kind, "pageId" to store.place.id,
        "marks" to marks.name.lowercase(), "queued" to (queued != null), "buttons" to buttons, "player" to player)
    return Core.list("menu", q)?.each { m ->
        val act = m.optJSONObject("act")!!
        val of = act.optJSONObject("of")!!
        val deed = Deed.valueOf(act.optString("act"))
        MenuItem(m.optString("label"), group = m.optBoolean("group"), icon = Icon.valueOf(m.optString("icon")).drawable) { when (deed) {
            Deed.Play -> store.play(i, from)
            Deed.Shuffle -> store.play(i, shuffle = true)
            Deed.PlayLast -> store.last(i, from)
            Deed.PlayNext -> store.next(i, from)
            Deed.Keep -> store.keep(i, true)
            Deed.Drop -> store.keep(i, false)
            Deed.ThumbUp -> store.thumb(i, true)
            Deed.ThumbDown -> store.thumb(i, false)
            Deed.Remember -> store.remember(i, true)
            Deed.Forget -> store.remember(i, false)
            Deed.Go -> store.go(Place(of.optString("kind"), of.optString("id")))
            Deed.Info -> store.info = i
            Deed.Unqueue -> if (queued != null) Deck.run("queue.remove", queued)
            Deed.Timing -> store.timing = true
            // not here yet, so the core does not offer it: see parity.rs
            Deed.Web -> {}
            // only on Home, which does it itself
            Deed.Resume, Deed.Vote, Deed.Another, Deed.Listen -> {}
        } }
    }.orEmpty()
}
fun open(store: Store, i: Item) { if (i.kind == "song") store.play(i) else store.go(Place(i.kind, i.id)) }

/** Pressing does what the thing is for; holding opens its menu at the finger. */
@OptIn(ExperimentalFoundationApi::class)
@Composable
fun Modifier.handy(menu: () -> List<MenuItem>, title: String, source: MutableInteractionSource? = null, press: () -> Unit): Modifier {
    val menus = LocalMenus.current
    val finger = remember { Finger() }
    val spot = remember { Spot() }
    val shown = if (source == null) LocalIndication.current else null
    return spot(spot).follow(finger).combinedClickable(source ?: remember { MutableInteractionSource() }, shown, onLongClick = {
        val at = spot.rect.topLeft + finger.at
        menus.open = MenuSpec(Rect(at, Size(1f, 1f)), menu(), title)
    }, onClick = press)
}

/** The three dots at the end of a row: the same menu, for who does not know about holding. */
@Composable
fun Dots(key: String, menu: () -> List<MenuItem>, name: String, modifier: Modifier = Modifier, size: Dp = 40.dp, bare: Boolean = true) {
    val menus = LocalMenus.current
    val spot = remember { Spot() }
    Box(modifier.spot(spot)) {
        IconKey(R.drawable.ic_ellipsis_vertical, "More for $name", if (bare) Modifier else Modifier.lent(key), size = size, bare = bare) {
            menus.open = if (menus.open?.key == key) null else MenuSpec(spot.rect, menu(), key = key, glassy = !bare)
        }
    }
}

/** The rating badge: a star, the number in the colour of its band and, small, how often the song was compared. One size everywhere. An album's or an artist's is the average of its songs, and says so. */
@Composable
fun Rated(i: Item, more: Int = 0) {
    val p = LocalPalette.current
    val text = i.rating ?: return
    val ink = when (i.band) { "top" -> p.top; "good" -> p.good; "warn" -> p.warn; "bad" -> p.bad; else -> p.muted }
    // a thumb that the library does not have yet counts at once
    val count = if (more == 0 || i.count.endsWith("+")) i.count else ((i.count.toIntOrNull() ?: 0) + more).takeIf { it > 0 }?.toString().orEmpty()
    val tight = MaterialTheme.typography.labelMedium.copy(platformStyle = PlatformTextStyle(includeFontPadding = false), lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.Both), fontFeatureSettings = "tnum")
    Row(Modifier.width(66.dp).height(26.dp).clip(RoundedCornerShape(100.dp)).background(p.surface.copy(alpha = 0.55f)).border(1.dp, p.line, RoundedCornerShape(100.dp)), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
        if (i.average) Text("AVG", Modifier.padding(end = 4.dp), style = tight.copy(fontSize = 8.sp), color = p.muted)
        Glyph(R.drawable.ic_star, null, Modifier.size(11.dp), ink.copy(alpha = 0.6f))
        Text(text, Modifier.widthIn(min = 26.dp), style = tight.copy(fontSize = 12.sp), fontWeight = FontWeight.Bold, color = ink, textAlign = TextAlign.Center, maxLines = 1)
        if (count.isNotEmpty()) Text(count, Modifier.width(15.dp), style = tight.copy(fontSize = when (count.length) { 1 -> 10.sp; 2 -> 9.sp; else -> 7.5.sp }), color = p.muted, textAlign = TextAlign.Center, maxLines = 1)
    }
}

/** Memories above, and the thumbs beside the rating below: two rows of one width. */
@Composable
fun Marking(store: Store, i: Item) {
    val p = LocalPalette.current
    val m = answer("mark", json("id" to i.id), store.markTurn to store.turn)?.it
    val n = m?.optInt("memories") ?: i.memories
    val last = m?.optInt("last") ?: 0
    Column(Modifier.width(MARKING)) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            IconKey(R.drawable.ic_minus, "Remove a memory", Modifier.alpha(if (n > 0) 1f else 0.3f), size = 40.dp, bare = true, ink = p.fg) { if (n > 0) store.remember(i, false, quiet = true) }
            Text("$n", Modifier.semantics { contentDescription = if (n == 1) "1 memory" else "$n memories" }, style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"), fontWeight = FontWeight.SemiBold)
            IconKey(R.drawable.ic_plus, "Add a memory", size = 40.dp, bare = true, ink = p.fg) { store.remember(i, true, quiet = true) }
        }
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            IconKey(if (last < 0) R.drawable.ic_thumbs_down_on else R.drawable.ic_thumbs_down, "Thumbs down", size = 40.dp, bare = true, ink = if (last < 0) p.bad else p.fg) { store.thumb(i, false, quiet = true) }
            Rated(i, m?.optInt("pressed") ?: 0)
            IconKey(if (last > 0) R.drawable.ic_thumbs_up_on else R.drawable.ic_thumbs_up, "Thumbs up", size = 40.dp, bare = true, ink = if (last > 0) p.good else p.fg) { store.thumb(i, true, quiet = true) }
        }
    }
}
val MARKING = 146.dp

/** The one row of every list. `lead`: a number in place of the picture (an album's songs). `sub` null: what the thing says of itself. */
@Composable
fun ListRow(store: Store, i: Item, modifier: Modifier = Modifier, from: JSONObject? = null, numbered: Boolean = false, sub: String? = null, queued: JSONObject? = null, end: (@Composable () -> Unit)? = null, press: () -> Unit = { if (from != null && i.kind == "song") store.play(i, from) else open(store, i) }) {
    val p = LocalPalette.current
    val on = i.kind == "song" && Deck.now?.id == i.id
    val menu = { menuOf(store, i, from, queued) }
    Row(modifier.fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 14.dp))).handy(menu, i.title, press = press).heightIn(min = 60.dp).padding(start = 6.dp, top = 5.dp, bottom = 5.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
        val pale = if (i.plays) 1f else 0.45f
        if (numbered) Box(Modifier.width(28.dp).alpha(pale), contentAlignment = Alignment.Center) { if (on) Playing() else Text("${i.n}", style = MaterialTheme.typography.bodyMedium, color = p.muted) }
        else Box(Modifier.alpha(pale), contentAlignment = Alignment.Center) { Cover(i, 48.dp); if (on) Box(Modifier.size(48.dp).clip(RoundedCornerShape(6.7.dp)).background(Color.Black.copy(alpha = 0.5f)), contentAlignment = Alignment.Center) { Playing(Color.White) } }
        Column(Modifier.weight(1f).alpha(pale)) {
            Text(i.title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium, color = if (on) p.accent else p.fg, maxLines = 1, overflow = TextOverflow.Ellipsis)
            val under = sub ?: i.sub
            if (under.isNotEmpty() || i.kept) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                if (i.kept) Glyph(R.drawable.ic_arrow_down_to_line, "On this phone", Modifier.size(12.dp), p.accent)
                Text(under, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodySmall, color = p.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (Prefs.bitrates && i.kbps > 0) Text("${i.kbps}", style = MaterialTheme.typography.labelSmall, color = p.muted.copy(alpha = 0.7f), maxLines = 1)
            }
        }
        Row(verticalAlignment = Alignment.CenterVertically) { Rated(i); if (end != null) end() else Dots("${i.kind}/${i.id}", menu, i.title) }
    }
}

/** Three bars that move while the song does. */
@Composable
fun Playing(ink: Color = LocalPalette.current.accent) {
    val t by produceState(0f, Deck.playing) { if (Deck.playing) while (true) withFrameMillis { value = it % 100_000 / 1000f } }
    Row(Modifier.size(16.dp, 14.dp), horizontalArrangement = Arrangement.spacedBy(2.dp), verticalAlignment = Alignment.Bottom) {
        for (n in 0..2) Box(Modifier.weight(1f).fillMaxHeight().graphicsLayer { val h = if (t == 0f) 0.3f else 0.35f + 0.6f * kotlin.math.abs(kotlin.math.sin(t * (4.1f + n * 1.7f) + n)); scaleY = h; translationY = (1 - h) * size.height / 2 }.background(ink, RoundedCornerShape(1.dp)))
    }
}

/** A cover with its name under it, for shelves and grids. No box around it. */
@Composable
fun Tile(store: Store, i: Item, size: Dp, modifier: Modifier = Modifier, sub: String? = null, press: () -> Unit = { open(store, i) }) {
    val source = remember { MutableInteractionSource() }
    val p = LocalPalette.current
    val menu = { menuOf(store, i) }
    Column(modifier.width(size).squeeze(source).handy(menu, i.title, source, press), horizontalAlignment = if (i.round) Alignment.CenterHorizontally else Alignment.Start) {
        Cover(i, size)
        Row(Modifier.padding(top = 7.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            if (i.kept) Glyph(R.drawable.ic_arrow_down_to_line, "On this phone", Modifier.size(12.dp), p.accent)
            Text(i.title, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.Medium, maxLines = 1, overflow = TextOverflow.Ellipsis, textAlign = if (i.round) TextAlign.Center else null)
        }
        val under = sub ?: i.sub
        if (under.isNotEmpty()) Text(under, style = MaterialTheme.typography.bodySmall, color = p.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
}

@Composable
fun Title(text: String, modifier: Modifier = Modifier, more: String? = null, onMore: () -> Unit = {}) = Row(modifier.fillMaxWidth().heightIn(min = 44.dp).padding(start = 6.dp), verticalAlignment = Alignment.CenterVertically) {
    Text(text, Modifier.weight(1f).semantics { heading() }, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
    if (more != null) Row(Modifier.clip(RoundedCornerShape(20.dp)).clickable(onClick = onMore).padding(horizontal = 10.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) { Text(more, style = MaterialTheme.typography.labelLarge, color = LocalPalette.current.accent) }
}
/** A list that is at its start stays there when something new comes in front. By itself it would hold on to what was first, and hide the new. */
@Composable
fun StaysAtStart(state: LazyListState, what: Any?) {
    val was = remember(state) { arrayOf(what) }
    SideEffect { if (was[0] != what) { was[0] = what; if (state.firstVisibleItemIndex == 0 && state.firstVisibleItemScrollOffset == 0) state.requestScrollToItem(0) } }
}
/** Covers side by side. It runs to the edges of the screen, past the page's own margin. */
@Composable
fun Shelf(store: Store, title: String, all: List<Item>, margin: Dp = 14.dp, sub: (Item) -> String = { it.sub }, press: (Item) -> Unit = { open(store, it) }) {
    if (all.isEmpty()) return
    Column {
        Title(title)
        val state = rememberLazyListState()
        StaysAtStart(state, remember(all) { all.map { "${it.kind}/${it.id}/${it.release}" } })
        LazyRow(Modifier.layoutWide(margin), state, contentPadding = PaddingValues(horizontal = margin + 6.dp), horizontalArrangement = Arrangement.spacedBy(12.dp)) { items(all, key = { "${it.kind}/${it.id}/${it.release}" }) { Tile(store, it, 132.dp, sub = sub(it)) { press(it) } } }
        Spacer(Modifier.height(10.dp))
    }
}
private fun Modifier.layoutWide(margin: Dp) = layout { m, c ->
    val more = margin.roundToPx() * 2
    val box = m.measure(c.copy(minWidth = 0, maxWidth = c.maxWidth + more))
    layout(c.maxWidth, box.height) { box.place(-margin.roundToPx(), 0) }
}

/** Something of the core's that did not come. */
@Composable
fun Nothing(text: String, icon: Int = R.drawable.ic_music) = Column(Modifier.fillMaxWidth().padding(top = 70.dp), horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp)) {
    Glyph(icon, null, Modifier.size(38.dp), LocalPalette.current.muted)
    Text(text, Modifier.widthIn(max = 280.dp), style = MaterialTheme.typography.bodyMedium, color = LocalPalette.current.muted, textAlign = TextAlign.Center)
}

/**
 * A list of any length, as rows or as covers, with what stands above it in `head`. Both are one grid, so a page is built in one way only.
 */
@Composable
fun Listing(store: Store, rows: Rows, covers: Boolean, room: PaddingValues, state: LazyGridState, from: (() -> JSONObject)? = null, sub: ((Item) -> String)? = null, head: LazyGridScope.() -> Unit) {
    BoxWithConstraints(Modifier.fillMaxSize()) {
        val wide = maxWidth
        val columns = if (covers) ((wide - 28.dp) / 120.dp).toInt().coerceAtLeast(2) else 1
        val tile = (wide - 28.dp - 12.dp * (columns - 1) - 12.dp) / columns
        LazyVerticalGrid(GridCells.Fixed(columns), Modifier.fillMaxSize(), state, room, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            head()
            items(rows.ids.size, key = { "${rows.ids[it]} $it" }, contentType = { covers }) { n ->
                LaunchedEffect(rows, n / Rows.PAGE) { rows.want(n) }
                val i = rows.at(n)
                if (i == null) Spacer(Modifier.height(if (covers) tile + 58.dp else 60.dp))
                else if (covers) Tile(store, i, tile, Modifier.offset(x = 6.dp - 12.dp * (n % columns) / columns).padding(bottom = 14.dp), sub = sub?.invoke(i))
                else ListRow(store, i, from = if (i.kind == "song") from?.invoke() else null, sub = sub?.invoke(i))
            }
        }
        if (rows.ids.size > 80) Thumb(state, Modifier.align(Alignment.TopEnd).padding(top = room.calculateTopPadding(), bottom = room.calculateBottomPadding()))
    }
}

/** Where a long list is, and a way to get anywhere in it: it shows while the list moves and can be dragged. */
@Composable
private fun Thumb(state: LazyGridState, modifier: Modifier) {
    var held by remember { mutableStateOf(false) }
    var lately by remember { mutableStateOf(false) }
    var goal by remember { mutableIntStateOf(-1) }
    LaunchedEffect(state.isScrollInProgress, held) { if (state.isScrollInProgress || held) lately = true else { kotlinx.coroutines.delay(1200); lately = false } }
    LaunchedEffect(goal) { if (goal >= 0) state.scrollToItem(goal) }
    val shown by animateFloatAsState(if (lately) 1f else 0f, label = "thumb")
    BoxWithConstraints(modifier.fillMaxHeight().width(26.dp)) {
        val high = constraints.maxHeight.toFloat()
        fun to(y: Float) { val n = state.layoutInfo.totalItemsCount; goal = (y / high * n).toInt().coerceIn(0, (n - 1).coerceAtLeast(0)) }
        Box(Modifier.fillMaxSize().then(if (lately) Modifier.pointerInput(high) { detectVerticalDragGestures({ held = true; to(it.y) }, { held = false }, { held = false }) { c, _ -> to(c.position.y); c.consume() } } else Modifier))
        Box(Modifier.align(Alignment.TopEnd).padding(end = 4.dp).size(if (held) 7.dp else 4.dp, 48.dp).graphicsLayer {
            val l = state.layoutInfo
            val share = state.firstVisibleItemIndex / (l.totalItemsCount - l.visibleItemsInfo.size).coerceAtLeast(1).toFloat()
            translationY = (high - size.height) * share.coerceIn(0f, 1f); alpha = shown
        }.background(LocalPalette.current.fg.copy(alpha = 0.45f), RoundedCornerShape(4.dp)))
    }
}

/** What a finger on a handle moves: how far it is from where it came down, and that it is gone. */
class Hand(val moved: (Float) -> Unit, val let: () -> Unit)

/** A list whose rows are moved by their handles (`grip`). The list follows the finger, not the handle: the handle moves along, and cannot tell how far. */
class Grips { internal var hand: Hand? = null }
fun Modifier.grips(g: Grips): Modifier = pointerInput(g) { awaitEachGesture {
    // the handle has seen it first and said what it moves
    val down = awaitFirstDown(requireUnconsumed = false)
    val hand = g.hand ?: return@awaitEachGesture
    g.hand = null
    try {
        while (true) {
            val c = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
            c.consume() // or the list would scroll
            hand.moved(c.position.y - down.position.y)
            if (!c.pressed) break
        }
    } finally { hand.let() }
} }
/** The handle of a row. It takes the finger at once: resting on it is not a long press on the row. */
@Composable
fun Modifier.grip(g: Grips, key: Any, taken: () -> Hand): Modifier {
    val take by rememberUpdatedState(taken)
    return pointerInput(g, key) { awaitEachGesture { awaitFirstDown().consume(); g.hand = take() } }
}
