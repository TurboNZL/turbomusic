// The song that is on: the bar at the bottom and the player over the whole screen, with its lyrics and the queue.
package app.turbomusic.ui

import android.app.Activity
import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.*
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.*
import androidx.compose.foundation.interaction.DragInteraction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.Canvas
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlendMode
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import androidx.core.view.WindowCompat
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import app.turbomusic.play.Song
import com.kyant.backdrop.backdrops.LayerBackdrop
import kotlin.math.abs
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import turbonzl.kit.*

/** The song that is on as every list knows it; until the core has said so, what the player knows. */
@Composable
private fun current(store: Store, s: Song): Item {
    val a = answer("song", json("id" to s.id), store.turn)?.it
    return remember(a, s) { a?.let(::item) ?: Item("song", s.id, s.title, s.artist, s.cover, emptyList(), false, null, false, 0, true, false, false, 0, null, null, null, null, s.artist, emptyList()) }
}

/** Pulled aside it is the next song, or the one before. It follows the finger, leaves on that side and the new one comes in from the other. */
@Composable
private fun Modifier.sideways(key: Any?): Modifier {
    val x = remember { Animatable(0f) }
    val scope = rememberCoroutineScope()
    return pointerInput(key) {
        val far = 64.dp.toPx()
        // where the finger has it: the drawn value arrives later than a quick swipe ends
        var at = 0f
        detectHorizontalDragGestures(onDragStart = { at = x.value }, onDragEnd = { val v = at; scope.launch {
            if (abs(v) > far) {
                x.animateTo(if (v > 0) size.width.toFloat() else -size.width.toFloat(), tween(140))
                if (v > 0) Deck.previous() else Deck.next()
                x.snapTo(if (v > 0) -size.width * 0.4f else size.width * 0.4f)
            }
            x.animateTo(0f, spring(dampingRatio = 0.8f, stiffness = 420f))
        } }, onDragCancel = { scope.launch { x.animateTo(0f) } }) { c, d -> c.consume(); at += d; val to = at; scope.launch { x.snapTo(to) } }
    }.graphicsLayer { translationX = x.value; alpha = 1f - (abs(x.value) / size.width.coerceAtLeast(1f)).coerceIn(0f, 1f) * 0.9f }
}

@Composable
fun PlayerBar(store: Store, s: Song, behind: LayerBackdrop) {
    val p = LocalPalette.current
    val look = LocalLook.current
    val i = current(store, s)
    val menu = { menuOf(store, i, marks = Marks.ALL) }
    val shape = if (look.grouped) RoundedCornerShape(28.dp, 28.dp, 8.dp, 8.dp) else null
    val root = LocalView.current.rootView
    val scope = rememberCoroutineScope()
    Row(Modifier.padding(horizontal = if (look.glass || look.grouped) 0.dp else 8.dp).fillMaxWidth().bar(behind, shape, pane = 2).pointerInput(Unit) {
        // the player comes up with the finger
        val high = root.height.toFloat().coerceAtLeast(1f)
        var at = 0f
        fun let() { if (at > 0.1f) store.full = true else scope.launch { store.up.animateTo(0f, spring(stiffness = 500f)) } }
        detectVerticalDragGestures(onDragStart = { at = store.up.value }, onDragEnd = ::let, onDragCancel = ::let) { c, d -> c.consume(); at = (at - d / high).coerceIn(0f, 1f); val to = at; scope.launch { store.up.snapTo(to) } }
    }.handy(menu, s.title) { store.full = true }.padding(start = 9.dp, end = 6.dp, top = 7.dp, bottom = 7.dp), verticalAlignment = Alignment.CenterVertically) {
        Row(Modifier.weight(1f).sideways(Unit), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(11.dp)) {
            Cover(i, 44.dp)
            Column(Modifier.weight(1f)) {
                Text(s.title, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                Text(s.artist, style = MaterialTheme.typography.bodySmall, color = p.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
        }
        if (!look.glass) { BarKeys(store.queue) { store.queue = !store.queue }; return@Row }
        PlayKey(46.dp, p.fg)
        IconKey(R.drawable.ic_skip_forward, "Next", size = 46.dp, bare = true, ink = p.fg) { Deck.next() }
        IconKey(R.drawable.ic_list_music, "Queue", size = 46.dp, bare = true, ink = if (store.queue) p.accent else p.fg) { store.queue = !store.queue }
    }
}
@Composable
private fun PlayKey(size: Dp, ink: Color) = Box(Modifier.size(size), contentAlignment = Alignment.Center) {
    // it only turns into a wheel when the sound is really slow to come
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(Deck.loading) { if (Deck.loading) { delay(400); slow = true } else slow = false }
    if (slow) Loading(Modifier.size(size * 0.6f))
    IconKey(if (Deck.playing) R.drawable.ic_pause else R.drawable.ic_play, if (Deck.playing) "Pause" else "Play", size = size, bare = true, ink = if (slow) Color.Transparent else ink) { Deck.toggle() }
}

/** Over everything, on the cover's own colours. Pulled down or with Back it goes the way it came. */
@Composable
fun FullPlayer(store: Store) {
    val s = Deck.now
    val up = store.up
    LaunchedEffect(store.full, s == null) { if (s == null) store.full = false; up.animateTo(if (store.full && s != null) 1f else 0f, spring(dampingRatio = 1f, stiffness = 330f)) }
    val away by remember { derivedStateOf { up.value == 0f } }
    if (s != null && (store.full || !away)) Player(store, s) { up.value }
}

@Composable
private fun Player(store: Store, s: Song, up: () -> Float) {
    val i = current(store, s)
    val m = mood(s.cover)
    val worn = LocalPalette.current
    // Liquid Glass takes every colour from the cover; the other styles keep the theme's own, as in the web app
    val glass = LocalLook.current.glass
    val p = remember(worn, m, glass) { if (glass) worn.within(m) else worn }
    val scope = rememberCoroutineScope()
    val pull = remember { Animatable(0f) }
    val view = LocalView.current
    if (store.full) BackHandler { if (store.face != "cover") store.face = "cover" else store.full = false }
    // the clock is white on the cover's colours, whatever the page is
    DisposableEffect(worn.dark, glass) {
        if (!glass) return@DisposableEffect onDispose { }
        val bars = (view.context as? Activity)?.window?.let { WindowCompat.getInsetsController(it, view) }
        bars?.isAppearanceLightStatusBars = false; bars?.isAppearanceLightNavigationBars = false
        onDispose { bars?.isAppearanceLightStatusBars = !worn.dark; bars?.isAppearanceLightNavigationBars = !worn.dark }
    }
    val watching = store.full && store.face == "lyrics" && Deck.playing
    DisposableEffect(watching) { view.keepScreenOn = watching; onDispose { view.keepScreenOn = false } }
    CompositionLocalProvider(LocalPalette provides p, LocalContentColor provides p.fg) {
        Box(Modifier.fillMaxSize().graphicsLayer {
            val open = up()
            translationY = (1 - open) * size.height + pull.value
            val round = 34.dp.toPx() * maxOf(1 - open, (pull.value / 60.dp.toPx()).coerceIn(0f, 1f))
            shape = RoundedCornerShape(round); clip = round > 0.5f
        }.pointerInput(Unit) {
            var at = 0f
            detectVerticalDragGestures(onDragStart = { at = pull.value }, onDragEnd = { if (at > 110.dp.toPx()) store.full = false else scope.launch { pull.animateTo(0f, spring(stiffness = 500f)) } }, onDragCancel = { scope.launch { pull.animateTo(0f) } }) { c, d -> c.consume(); at = (at + d).coerceAtLeast(0f); val to = at; scope.launch { pull.snapTo(to) } }
        }) {
            if (glass) Patches(m) else Veiled(m)
            BoxWithConstraints(Modifier.fillMaxSize().systemBarsPadding().displayCutoutPadding()) {
                val flat = maxWidth > maxHeight
                // the thumbs and memories stand beside the name while it has enough room left; otherwise they are in the menu
                val beside = store.face == "cover" && (if (flat) (maxWidth - 80.dp) * 0.55f else maxWidth - 48.dp) >= MARKING + 160.dp
                val menu = { menuOf(store, i, marks = if (beside) Marks.NONE else Marks.ALL).drop(if (i.plays) 1 else 0) + MenuItem("Lyrics timing", group = true, icon = R.drawable.ic_timer) { store.timing = true } }
                Column(Modifier.fillMaxSize().padding(horizontal = 24.dp)) {
                    Row(Modifier.fillMaxWidth().padding(top = 6.dp), horizontalArrangement = Arrangement.SpaceBetween) {
                        if (glass) IconKey(R.drawable.ic_chevron_down, "Close the player") { store.full = false } else Key(R.drawable.ic_chevron_down, "Close the player") { store.full = false }
                        Dots("player", menu, s.title, size = 44.dp, bare = false)
                    }
                    if (flat) Row(Modifier.weight(1f).padding(bottom = 10.dp), horizontalArrangement = Arrangement.spacedBy(32.dp)) {
                        BigCover(store, i, Modifier.weight(0.8f).fillMaxHeight())
                        Column(Modifier.weight(1f)) {
                            if (store.face == "cover") Spacer(Modifier.weight(1f)) else Face(store, s, Modifier.weight(1f))
                            Names(store, i, beside); Controls(store, s)
                        }
                    }
                    else {
                        AnimatedContent(store.face, Modifier.weight(1f), label = "face", transitionSpec = { (fadeIn(tween(260)) + scaleIn(tween(320), 0.94f)) togetherWith fadeOut(tween(160)) }) { face ->
                            if (face == "cover") BigCover(store, i, Modifier.fillMaxSize())
                            else Column(Modifier.fillMaxSize()) {
                                Row(Modifier.fillMaxWidth().padding(vertical = 14.dp).clickable(remember { MutableInteractionSource() }, null, onClickLabel = "Show the cover") { store.face = "cover" }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                                    Cover(i, 60.dp)
                                    Column(Modifier.weight(1f)) {
                                        Text(s.title, style = MaterialTheme.typography.titleMedium, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                        Text(s.artist, style = MaterialTheme.typography.bodyMedium, color = p.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
                                    }
                                }
                                Face(store, s, Modifier.weight(1f), face)
                            }
                        }
                        AnimatedVisibility(store.face == "cover") { Names(store, i, beside) }
                        Controls(store, s)
                    }
                }
            }
        }
    }
}
@Composable
private fun Face(store: Store, s: Song, modifier: Modifier, face: String = store.face) = Box(modifier.fillMaxWidth()) { if (face == "queue") QueueList(store) else key(s.id) { Lyrics(store, s) } }

@Composable
private fun BigCover(store: Store, i: Item, modifier: Modifier) = BoxWithConstraints(modifier, contentAlignment = Alignment.Center) {
    // it draws back a little while nothing plays
    val share by animateFloatAsState(if (Deck.playing) 1f else 0.86f, spring(dampingRatio = 0.62f, stiffness = 260f), label = "cover")
    val side = minOf(maxWidth, maxHeight - 24.dp).coerceAtLeast(40.dp)
    val look = LocalLook.current
    val round = if (look.glass) 16.dp else minOf(look.card, 20.dp)
    Box(Modifier.sideways(Unit)) { Cover(i, side, Modifier.graphicsLayer { scaleX = share; scaleY = share; shadowElevation = 22.dp.toPx(); shape = RoundedCornerShape(round); clip = true }, round = round) }
}
@Composable
private fun Names(store: Store, i: Item, beside: Boolean) = Row(Modifier.fillMaxWidth().padding(bottom = 10.dp), verticalAlignment = Alignment.CenterVertically) {
    Column(Modifier.weight(1f)) {
        val album = i.albumId
        Text(i.title, Modifier.clip(RoundedCornerShape(8.dp)).then(if (album != null) Modifier.clickable(onClickLabel = "Go to the album") { store.go(Place("album", album)) } else Modifier), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold, maxLines = 1, overflow = TextOverflow.Ellipsis)
        val by = i.leads.firstOrNull()
        Text(i.artist, Modifier.clip(RoundedCornerShape(8.dp)).then(if (by != null) Modifier.clickable(onClickLabel = "Go to the artist") { store.go(Place("artist", by.first)) } else Modifier).padding(vertical = 3.dp), style = MaterialTheme.typography.titleMedium, color = LocalPalette.current.muted, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
    if (beside) Marking(store, i) else Rated(i)
}
@Composable
private fun Controls(store: Store, s: Song) = Column(Modifier.fillMaxWidth().padding(bottom = 14.dp)) {
    SeekBar(s)
    if (!LocalLook.current.glass) Box(Modifier.padding(top = 10.dp, bottom = 16.dp)) { Transport() }
    else Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
        IconKey(R.drawable.ic_skip_back, "Previous", size = 66.dp, bare = true, ink = Color.White) { Deck.previous() }
        PlayKey(88.dp, Color.White)
        IconKey(R.drawable.ic_skip_forward, "Next", size = 66.dp, bare = true, ink = Color.White) { Deck.next() }
    }
    Box(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) { Faces(store) }
}
/** Lyrics or the queue in place of the cover. The mark flows from one to the other, and fades where it is when the one that is on is pressed again. */
@Composable
private fun Faces(store: Store) {
    val on = when (store.face) { "lyrics" -> 0; "queue" -> 1; else -> null }
    val at = remember { Animatable((on ?: 0).toFloat()) }
    val seen = remember { Animatable(if (on == null) 0f else 1f) }
    LaunchedEffect(on) {
        if (on == null) { seen.animateTo(0f, tween(200)); return@LaunchedEffect }
        if (seen.value < 0.1f) at.snapTo(on.toFloat()) else launch { at.animateTo(on.toFloat(), spring(dampingRatio = 0.72f, stiffness = 380f)) }
        seen.animateTo(1f, tween(160))
    }
    val l = LocalLook.current
    val p = LocalPalette.current
    val track = RoundedCornerShape(if (l.expressive) 20.dp else minOf(l.control, 23.dp))
    val mark = RoundedCornerShape(if (l.expressive) 16.dp else minOf(l.control, 19.dp))
    val line = l.tonalLine(p)
    val on2 = l.strongLine(p)
    Box(Modifier.size(112.dp, 46.dp).then(if (l.glass) Modifier.glassy(RoundedCornerShape(100.dp)) else Modifier.clip(track).background(if (l.expressive) p.ex.s3 else l.tonal(p)).then(if (line != null) Modifier.border(if (l.id == "groove") 2.dp else 1.dp, line, track) else Modifier))) {
        Box(Modifier.padding(4.dp).size(52.dp, 38.dp).graphicsLayer { translationX = at.value * 52.dp.toPx(); alpha = seen.value }.clip(mark).background(if (l.glass) Color.White.copy(alpha = 0.24f) else l.strong(p)).then(if (!l.glass && on2 != null) Modifier.border(1.dp, on2, mark) else Modifier))
        Row(Modifier.fillMaxSize().padding(4.dp)) {
            for ((n, f) in listOf(Triple("lyrics", "Lyrics", R.drawable.ic_mic_vocal), Triple("queue", "Queue", R.drawable.ic_list_music)).withIndex()) {
                val ink = if (l.glass) Color.White.copy(alpha = if (on == null || on == n) 1f else 0.7f) else if (on == n) l.strongInk(p) else if (l.expressive) p.ex.onSc else p.fg
                Box(Modifier.size(52.dp, 38.dp).semantics { selected = on == n }.clickable(remember { MutableInteractionSource() }, null, role = Role.Button) { store.face = if (on == n) "cover" else f.first }, contentAlignment = Alignment.Center) { Glyph(f.third, f.second, Modifier.size(20.dp), ink) }
            }
        }
    }
}

private fun clock(ms: Long): String { val s = ms.coerceAtLeast(0) / 1000; return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60) }

/** Thin, without a handle; under the finger it grows. The song only jumps when the finger lets go. */
@Composable
private fun SeekBar(s: Song) {
    val p = LocalPalette.current
    var at by remember(s.id) { mutableLongStateOf(Deck.position) }
    var long by remember(s.id) { mutableLongStateOf(Deck.length) }
    LaunchedEffect(s.id) { while (true) { at = Deck.position; long = Deck.length; delay(200) } }
    var held by remember { mutableStateOf<Float?>(null) }
    val thick by animateDpAsState(if (held != null) 9.dp else 4.dp, spring(dampingRatio = 0.6f, stiffness = 500f), label = "thick")
    val share = held ?: if (long > 0) (at / long.toFloat()).coerceIn(0f, 1f) else 0f
    fun to(x: Float) { if (long > 0) { at = (x * long).toLong(); Deck.seek(at) } }
    Column(Modifier.fillMaxWidth()) {
        val touch = Modifier.fillMaxWidth().height(34.dp).semantics { contentDescription = "Place in the song"; progressBarRangeInfo = ProgressBarRangeInfo(share, 0f..1f); setProgress { to(it); true } }
            .pointerInput(s.id) { detectTapGestures(onPress = { held = (it.x / size.width).coerceIn(0f, 1f); if (tryAwaitRelease()) held?.let(::to); held = null }) }
            .pointerInput(s.id) { detectHorizontalDragGestures(onDragStart = { held = (it.x / size.width).coerceIn(0f, 1f) }, onDragEnd = { held?.let(::to); held = null }, onDragCancel = { held = null }) { c, _ -> c.consume(); held = (c.position.x / size.width).coerceIn(0f, 1f) } }
        if (!LocalLook.current.glass) Rail(share, held != null, touch) else Canvas(touch) {
            val h = thick.toPx(); val y = (size.height - h) / 2; val r = CornerRadius(h / 2)
            drawRoundRect(Color.White.copy(alpha = 0.26f), Offset(0f, y), Size(size.width, h), r)
            if (share > 0f) drawRoundRect(Color.White.copy(alpha = 0.92f), Offset(0f, y), Size((size.width * share).coerceAtLeast(h), h), r)
        }
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            val here = (share * long).toLong()
            Text(clock(here), style = MaterialTheme.typography.labelMedium, color = p.muted)
            Text(if (long > 0) "-" + clock(long - here) else "", style = MaterialTheme.typography.labelMedium, color = p.muted)
        }
    }
}

// ---- lyrics

private fun Modifier.fades() = graphicsLayer { compositingStrategy = CompositingStrategy.Offscreen }.drawWithContent { drawContent(); drawRect(Brush.verticalGradient(0f to Color.Transparent, 0.07f to Color.Black, 0.82f to Color.Black, 1f to Color.Transparent), blendMode = BlendMode.DstIn) }

@Composable
private fun Lyrics(store: Store, s: Song) {
    val a by produceState<JSONObject?>(null, store.lyricsTurn) { val seconds = Deck.length / 1000.0; value = withContext(Dispatchers.IO) { Core.get("lyrics", json("id" to s.id, "seconds" to seconds)) } }
    val lines = remember(a) { a?.optJSONArray("lines")?.let { x -> List(x.length()) { n -> x.getJSONArray(n).let { it.getDouble(0) to it.getString(1) } } }.orEmpty() }
    val big = MaterialTheme.typography.headlineSmall.copy(fontSize = 27.sp, lineHeight = 34.sp, fontWeight = FontWeight.ExtraBold)
    when (a?.optString("state")) {
        "timed" -> Timed(lines, a?.optDouble("early", 0.0) ?: 0.0, big)
        "plain" -> LazyColumn(Modifier.fillMaxSize().fades(), contentPadding = PaddingValues(top = 26.dp, bottom = 90.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
            items(lines.size) { Text(lines[it].second, style = big.copy(fontSize = 21.sp, lineHeight = 28.sp), color = LocalPalette.current.fg.copy(alpha = 0.92f)) }
        }
        null, "loading" -> { var slow by remember { mutableStateOf(false) }; LaunchedEffect(Unit) { delay(500); slow = true }; if (slow) Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Loading(Modifier.size(36.dp)) } }
        else -> Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) { Text(a?.text("text").orEmpty(), style = MaterialTheme.typography.titleMedium, color = LocalPalette.current.muted, textAlign = TextAlign.Center) }
    }
}

/** The line that is sung is bright and stands at a quarter from the top; the others are fainter and softer the further away they are. Scrolled by hand they all come clear, and a little later the song takes over again. */
@Composable
private fun Timed(lines: List<Pair<Double, String>>, early: Double, big: androidx.compose.ui.text.TextStyle) = BoxWithConstraints(Modifier.fillMaxSize()) {
    val state = rememberLazyListState()
    var now by remember { mutableIntStateOf(-1) }
    var hand by remember { mutableStateOf(false) }
    LaunchedEffect(lines) { while (true) { val t = Deck.position / 1000.0 + early + Prefs.lyricsEarly; now = lines.indexOfLast { it.first <= t }; delay(50) } }
    LaunchedEffect(state) { state.interactionSource.interactions.collectLatest { when (it) { is DragInteraction.Start -> hand = true; is DragInteraction.Stop, is DragInteraction.Cancel -> { delay(4000); hand = false } } } }
    var first by remember { mutableStateOf(true) }
    LaunchedEffect(now, hand) {
        if (hand) return@LaunchedEffect
        val to = now.coerceAtLeast(0)
        val there = state.layoutInfo.visibleItemsInfo.firstOrNull { it.index == to }
        if (first) state.scrollToItem(to) else if (there != null) state.animateScrollBy(there.offset.toFloat(), tween(620, easing = CubicBezierEasing(0.3f, 0f, 0.15f, 1f))) else state.animateScrollToItem(to)
        first = false
    }
    LazyColumn(Modifier.fillMaxSize().fades(), state, PaddingValues(top = maxHeight * 0.25f, bottom = maxHeight * 0.65f), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        itemsIndexed(lines) { n, l ->
            val far = abs(n - now)
            val strong by animateFloatAsState(if (n == now) 1f else if (hand) 0.72f else (0.62f - 0.075f * far).coerceAtLeast(0.26f), tween(420), label = "strong")
            val soft by animateDpAsState(if (n == now || hand) 0.dp else (0.5f + 0.7f * far).coerceAtMost(3.6f).dp, tween(420), label = "soft")
            Text(l.second.ifBlank { "♪" }, Modifier.fillMaxWidth().graphicsLayer { alpha = strong }.blur(soft, BlurredEdgeTreatment.Unbounded).clickable(remember { MutableInteractionSource() }, null, onClickLabel = "Play from here") { hand = false; Deck.seek(((l.first - early - Prefs.lyricsEarly).coerceAtLeast(0.0) * 1000).toLong() + 20) }.padding(vertical = 5.dp), style = big)
        }
    }
}

/** For words that come too late or too early, on this phone. */
@Composable
fun TimingSheet(store: Store) = Sheet({ store.timing = false }, "Lyrics timing") {
    Row(Modifier.fillMaxWidth().padding(bottom = 18.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { Timing() }
}
@Composable
fun RowScope.Timing() {
    fun by(d: Float) { Prefs.lyricsEarly = (Prefs.lyricsEarly + d).coerceIn(-10f, 10f) }
    val v = Prefs.lyricsEarly
    KButton("Later", Modifier.weight(1f)) { by(-0.25f) }
    Text(if (v == 0f) "On time" else "%.2f s %s".format(abs(v), if (v > 0) "earlier" else "later"), Modifier.width(112.dp), style = MaterialTheme.typography.bodyMedium, textAlign = TextAlign.Center)
    KButton("Earlier", Modifier.weight(1f)) { by(0.25f) }
}

// ---- the queue

@Composable
fun QueueSheet(store: Store) {
    val whole = remember { Grown() }
    Sheet({ store.queue = false }, "Queue", whole) { Box(Modifier.weight(1f, fill = false)) { QueueList(store) } }
}

/** One line of the queue: the heading of a lineup (`item` null) or a song. `part` and `at`: where the core has it. `unseen`: songs of the lineup that are not drawn. */
private class Line(val key: String, val part: String, val at: Int, val item: Item?, val head: Head? = null)
private class Head(val text: String, val name: String, val count: Int, val fold: String, val folded: Boolean, val unseen: Int)

/** Every lineup in the order they play. What they are and how they are called is the core's (`library::lineups`). */
@Composable
private fun QueueList(store: Store) {
    val a = answer("queue", json("most" to 200), store.queueTurn to store.turn)?.it ?: return
    val folds = store.folded.toList()
    val told = remember(a, folds) { buildList {
        val seen = HashMap<String, Int>()
        fun key(of: String) = "$of ${seen.merge(of, 1, Int::plus)}"
        a.list("lineups").each { g ->
            val part = g.optString("part"); val from = g.optInt("from"); val count = g.optInt("count")
            val head = key("lineup/${g.optString("heading")} ${g.optString("name")}")
            val folded = head in folds
            val songs = if (folded) emptyList() else g.items("songs")
            add(Line(head, part, from, null, Head(g.optString("heading"), g.optString("name"), count, head, folded, count - songs.size)))
            songs.forEachIndexed { n, i -> add(Line(key(i.id), part, from + n, i)) }
        }
    } }
    // one and the same memory all along: a finger that began on an older list still moves this one
    var lines by remember { mutableStateOf(told) }
    LaunchedEffect(told) { lines = told }
    val state = rememberLazyListState()
    var held by remember { mutableStateOf<String?>(null) }
    var letting by remember { mutableStateOf(false) }
    // where the upper edge of the row that is held is, in the list as it is seen
    var top by remember { mutableFloatStateOf(0f) }
    val scope = rememberCoroutineScope()
    val edge = with(LocalDensity.current) { 56.dp.toPx() }

    /** Puts the row where it is held. False: it is there, or that cannot be said before the last move is on the screen. */
    fun swap(): Boolean {
        val shown = state.layoutInfo.visibleItemsInfo
        val me = shown.firstOrNull { it.key == held } ?: return false
        val from = lines.indexOfFirst { it.key == held }
        if (me.index != from) return true
        val mid = top + me.size / 2
        val to = shown.firstOrNull { it.key != held && mid >= it.offset && mid <= it.offset + it.size } ?: return false
        // nothing goes above the first heading
        if (to.index == 0 || to.index >= lines.size) return false
        lines = lines.toMutableList().apply { add(to.index, removeAt(from)) }
        return true
    }
    fun drop() {
        val n = lines.indexOfFirst { it.key == held }
        held = null; letting = false
        if (n < 0) return
        val l = lines[n]
        val part = lines[(n downTo 0).first { lines[it].head != null }].part
        // how many songs of that part come before it, the ones that are not drawn too
        var at = 0; var unseen = 0; var closed = false
        for (x in lines.subList(0, n)) if (x.head != null) { if (x.part == part) at += unseen; unseen = if (x.part == part) x.head.unseen else 0; closed = x.head.folded } else if (x.part == part) at++
        if (closed) at += unseen
        if (part != l.part || at != l.at) Deck.run("queue.move", json("from" to l.part, "a" to l.at, "to" to part, "b" to at))
    }
    // held at an edge, the list moves under it
    LaunchedEffect(held) {
        while (held != null) {
            withFrameMillis { }
            val v = state.layoutInfo
            val me = v.visibleItemsInfo.firstOrNull { it.key == held } ?: continue
            swap()
            val by = if (letting) 0f else if (top < v.viewportStartOffset + edge * 0.3f) -11f else if (top + me.size > v.viewportEndOffset - edge * 0.3f) 11f else 0f
            if (by != 0f) state.scrollBy(by)
        }
    }
    if (held == null) StaysAtStart(state, remember(lines) { lines.map { it.key } })
    val list = remember { Grips() }
    LazyColumn(Modifier.fillMaxWidth().grips(list), state, PaddingValues(bottom = 20.dp)) {
        items(lines.size, { lines[it].key }) { n ->
            val l = lines[n]
            val where = json("from" to l.part, "a" to l.at)
            val mine = held == l.key
            Box((if (mine) Modifier.zIndex(1f).graphicsLayer { translationY = top - (state.layoutInfo.visibleItemsInfo.firstOrNull { it.key == l.key }?.offset ?: 0); scaleX = 1.02f; scaleY = 1.02f } else Modifier.animateItem()).fillMaxWidth()) {
                if (l.head != null) LineupHead(l.head, { if (!store.folded.remove(l.head.fold)) store.folded.add(l.head.fold) }, json("from" to l.part, "a" to l.at, "count" to l.head.count))
                else if (l.item != null) ListRow(store, l.item, first = listOf(MenuItem("Remove from the queue", icon = R.drawable.ic_x) { Deck.run("queue.remove", where) }), end = {
                    Box(Modifier.size(44.dp).grip(list, l.key) {
                        val from = (state.layoutInfo.visibleItemsInfo.firstOrNull { it.key == l.key }?.offset ?: 0).toFloat()
                        top = from; held = l.key; letting = false
                        // let go, it takes the place it is over, also when the screen is behind the finger
                        Hand({ gone -> top = from + gone; swap() }) { letting = true; scope.launch { for (i in 0 until 5) { if (held != l.key || !swap()) break; withFrameMillis { } }; if (letting) drop() } }
                    }, contentAlignment = Alignment.Center) { Glyph(R.drawable.ic_grip_vertical, "Move ${l.item.title}", Modifier.size(19.dp), LocalPalette.current.muted) }
                }) { Deck.run("queue.jump", where) }
            }
        }
        if (lines.isEmpty()) item("none") { Box(Modifier.fillMaxWidth().padding(vertical = 40.dp), contentAlignment = Alignment.Center) { Text("Nothing is queued after this song", style = MaterialTheme.typography.bodyLarge, color = LocalPalette.current.muted) } }
    }
}
/** LINEUP · FROM ALBUM: Love Sick. Pressing it folds the lineup. */
@Composable
private fun LineupHead(h: Head, fold: () -> Unit, all: JSONObject) = Row(Modifier.fillMaxWidth().heightIn(min = 46.dp), verticalAlignment = Alignment.CenterVertically) {
    val p = LocalPalette.current
    val turn by animateFloatAsState(if (h.folded) -90f else 0f, spring(dampingRatio = 0.7f, stiffness = 500f), label = "fold")
    Row(Modifier.weight(1f).clip(RoundedCornerShape(minOf(LocalLook.current.card, 14.dp))).clickable(onClickLabel = if (h.folded) "Unfold this lineup" else "Fold this lineup", onClick = fold).padding(vertical = 10.dp).semantics(mergeDescendants = true) { heading() }, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
        Glyph(R.drawable.ic_chevron_down, null, Modifier.size(17.dp).graphicsLayer { rotationZ = turn }, p.muted)
        Text(h.text, style = MaterialTheme.typography.labelMedium, fontWeight = FontWeight.SemiBold, letterSpacing = 0.6.sp, color = p.muted, maxLines = 1)
        Text(h.name, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold, maxLines = 1, overflow = TextOverflow.Ellipsis)
    }
    if (h.count > 1) IconKey(R.drawable.ic_shuffle, "Shuffle this lineup", size = 40.dp, bare = true) { Deck.run("queue.mix", all) }
    IconKey(R.drawable.ic_trash_2, "Clear this lineup", size = 40.dp, bare = true) { Deck.run("queue.clear", all) }
}
