// The player's parts for the shared painter: the place in the song, back/play/next, thumbs and memories, the volume, and what stands in the cover's place. Each is
// described by the app's core (`player.rs`) and drawn here in the look that is worn. The five looks besides Liquid Glass are the web app's: `.btn`, `.btn-accent`,
// `.bt-range` and `.bt-now-transport` in the engine's themes/themes/*/style.css, and its m3eSeek.ts.
package turbonzl.kit.paint

import android.animation.ValueAnimator
import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.detectHorizontalDragGestures
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.ProgressBarRangeInfo
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.progressBarRangeInfo
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.setProgress
import androidx.compose.ui.text.PlatformTextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.roundToInt
import kotlin.math.sin
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import org.json.JSONObject
import turbonzl.kit.*

/** What of a player changes by itself, read where it is drawn. The place and the length are in seconds, the volume goes from 0 to 1. */
@Stable
class Live(val at: () -> Float, val length: () -> Float, val playing: () -> Boolean, val loading: () -> Boolean, val volume: () -> Float = { 1f })

// ---- the numbers of each look, to go to looks.json

/** A slider's line: how thick, its thumb, whether the line has round ends, how strong what is left of it is, and a ring around the thumb. `ink`: in the page's own ink, the accent only under the finger. */
private class Rails(val thick: Float, val wide: Float, val high: Float, val soft: Boolean, val rest: Float, val halo: Float = 0f, val ink: Boolean = false)
private val RAILS = mapOf("play" to Rails(3f, 13f, 13f, false, 0.25f), "jam" to Rails(4f, 12f, 12f, true, 0.28f, ink = true), "groove" to Rails(3f, 8f, 24f, false, 0.28f), "wired" to Rails(2f, 14.4f, 14.4f, false, 0.28f, halo = 6f))
/** how wide the line around a button is, and how far it gives way under the finger */
private fun edge(l: Look): Dp = if (l.id == "groove") 2.dp else 1.dp
private fun gives(l: Look): Float = when (l.id) { "jam", "groove" -> 0.97f; "expressive" -> 0.95f; else -> 1f }
/** Expressive: a button's corner, and under the finger; the joined row's height and its corners at the ends, inside, and beside a pressed one */
private val LOOSE = 20.dp; private val LOOSE_DOWN = 7.dp
private val ROW_HIGH = 68.dp; private val ROW_END = 34.dp; private val ROW_IN = 26.dp; private val ROW_DOWN = 16.dp
/** Expressive: the wave of what was played */
private const val WAVE_BAR = 4f; private const val WAVE_HIGH = 1.5f; private const val WAVE_LONG = 40f
/** thumbs and memories take this much beside the name */
val THUMBS_WIDE = 146.dp

// ---- buttons

/** How a button of the look is filled, edged and written on. `strong`: the one that matters most. `down`: under the finger. */
private class Dress(val fill: Color, val line: Color?, val ink: Color)
private fun dress(l: Look, p: Palette, strong: Boolean, down: Boolean): Dress {
    val fill = if (strong) l.strong(p) else l.tonal(p)
    val line = if (strong) l.strongLine(p) else l.tonalLine(p)
    val ink = if (strong) l.strongInk(p) else if (l.expressive) p.ex.onSc else p.fg
    if (!down) return Dress(fill, line, ink)
    return when (l.id) {
        "play" -> Dress(if (strong) p.fg.mix(p.bg, 0.18f) else p.fg.copy(alpha = 0.18f), line, ink)
        "jam" -> Dress(if (strong) fill.mix(Color.White, 0.14f) else fill, if (strong) line else p.fg, ink)
        "groove" -> Dress(if (strong) fill.mix(Color.White, 0.12f) else p.fg.copy(alpha = 0.16f), if (strong) line else p.fg, ink)
        "wired" -> Dress(p.accent, line, p.accentInk)
        else -> Dress(fill.mix(p.fg, 0.12f), line, ink)
    }
}

/**
 * A button with an icon that wears the look; in Liquid Glass it is the kit's own. `circle`: round whatever the look, as the web's play button is in every look but Wired. `shape`: the corners it has in a
 * joined row; without one it takes the look's own. `quiet`: a joined row's lower colour in Expressive.
 */
@Composable
fun WornKey(@DrawableRes icon: Int, name: String, modifier: Modifier = Modifier, wide: Dp = 44.dp, high: Dp = wide, strong: Boolean = false, circle: Boolean = false, shape: RoundedCornerShape? = null, quiet: Boolean = false, glyph: Dp = minOf(wide, high) * 0.46f, tint: Color? = null, enabled: Boolean = true, face: Look = LocalLook.current, onClick: () -> Unit) {
    if (face.glass) { IconKey(icon, name, modifier, size = high, ink = tint, enabled = enabled, onClick = onClick); return }
    val p = LocalPalette.current
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val d = dress(face, p, strong, down)
    val fill by animateColorAsState(if (quiet && !strong) (if (down) p.ex.s3.mix(p.fg, 0.12f) else p.ex.s3) else d.fill, tween(110), label = "fill")
    val half = high / 2
    val r by animateDpAsState(if (circle) half else if (face.expressive) (if (down) LOOSE_DOWN else minOf(LOOSE, half)) else minOf(face.control, half), spring(dampingRatio = 0.6f, stiffness = 800f), label = "round")
    val give by animateFloatAsState(if (!down || shape != null) 1f else gives(face), spring(dampingRatio = 0.6f, stiffness = 800f), label = "give")
    val s = shape ?: RoundedCornerShape(r.coerceAtLeast(0.dp))
    val line = d.line
    Box(modifier.size(wide, high).graphicsLayer { scaleX = give; scaleY = give; alpha = if (enabled) 1f else 0.4f }.clip(s).background(fill)
        .then(if (line != null) Modifier.border(edge(face), line, s) else Modifier)
        .clickable(source, null, enabled, role = Role.Button, onClick = onClick), contentAlignment = Alignment.Center) {
        Glyph(icon, name, Modifier.size(glyph), tint ?: d.ink)
    }
}
/** The picture of a key; one that is on is drawn filled where the app has it so. */
@Composable
private fun picture(key: JSONObject): Int { val k = LocalKitchen.current; val name = key.text("icon"); return (if (key.optBoolean("on")) k.icon(name + "Filled") else null) ?: k.icon(name) ?: error("no icon is called $name") }

/** The key that plays or pauses. It turns into a wheel only when the sound is really slow to come. */
@Composable
private fun ToggleOf(t: JSONObject, desk: Desk, live: Live, modifier: Modifier = Modifier, wide: Dp, high: Dp = wide, shape: RoundedCornerShape? = null, glyph: Dp = high * 0.42f, face: Look = LocalLook.current) = Box(modifier.size(wide, high), contentAlignment = Alignment.Center) {
    val p = LocalPalette.current
    val key = t.getJSONObject(if (live.playing()) "pause" else "play")
    val late = live.loading()
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(late) { if (late) { delay(400); slow = true } else slow = false }
    val run = { key.act()?.let { desk.use(it) }; Unit }
    if (face.glass) {
        if (slow) Loading(Modifier.size(high * 0.6f))
        IconKey(picture(key), key.text("label"), size = high, bare = true, ink = if (slow) Color.Transparent else p.fg, onClick = run)
        return@Box
    }
    WornKey(picture(key), key.text("label"), wide = wide, high = high, strong = true, circle = shape == null && face.id != "wired", shape = shape, glyph = glyph, tint = if (slow) Color.Transparent else null, face = face, onClick = run)
    if (slow) CompositionLocalProvider(LocalPalette provides p.copy(accent = face.strongInk(p))) { Loading(Modifier.size(high * 0.55f)) }
}

/** Previous, play and next. Expressive: one joined row that moves as one. The others: three buttons, the middle one round (Wired: square). Liquid Glass: only their icons. */
@Composable
fun TransportOf(p: JSONObject, desk: Desk, live: Live) {
    val l = LocalLook.current
    val back = p.getJSONObject("back"); val next = p.getJSONObject("next"); val toggle = p.getJSONObject("toggle")
    val run = { k: JSONObject -> { k.act()?.let { desk.use(it) }; Unit } }
    if (l.glass) {
        val ink = LocalPalette.current.fg
        Row(Modifier.fillMaxWidth().padding(vertical = 4.dp), horizontalArrangement = Arrangement.SpaceEvenly, verticalAlignment = Alignment.CenterVertically) {
            IconKey(picture(back), back.text("label"), size = 66.dp, bare = true, ink = ink, enabled = back.optBoolean("enabled", true), onClick = run(back))
            ToggleOf(toggle, desk, live, wide = 88.dp)
            IconKey(picture(next), next.text("label"), size = 66.dp, bare = true, ink = ink, enabled = next.optBoolean("enabled", true), onClick = run(next))
        }
        return
    }
    if (!l.expressive) {
        Row(Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 16.dp), Arrangement.spacedBy(18.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
            WornKey(picture(back), back.text("label"), wide = 62.dp, high = 48.dp, glyph = 23.dp, enabled = back.optBoolean("enabled", true), onClick = run(back))
            ToggleOf(toggle, desk, live, wide = 70.dp)
            WornKey(picture(next), next.text("label"), wide = 62.dp, high = 48.dp, glyph = 23.dp, enabled = next.optBoolean("enabled", true), onClick = run(next))
        }
        return
    }
    val held = remember { Held() }
    val fast = spring<Dp>(dampingRatio = 0.6f, stiffness = 800f)
    val calm = spring<Float>(dampingRatio = 0.6f, stiffness = 500f)
    // the middle one's corners, and what the outer two turn to it: they tighten and give way together
    val mid by animateDpAsState(if (held.at == 1) ROW_DOWN else ROW_IN, fast, label = "mid")
    val before by animateDpAsState(when (held.at) { 0 -> 9.dp; 1 -> ROW_DOWN; else -> ROW_IN }, fast, label = "before")
    val after by animateDpAsState(when (held.at) { 2 -> 9.dp; 1 -> ROW_DOWN; else -> ROW_IN }, fast, label = "after")
    val out by animateDpAsState(if (held.at == 0) ROW_DOWN else ROW_END, fast, label = "out")
    val end by animateDpAsState(if (held.at == 2) ROW_DOWN else ROW_END, fast, label = "end")
    val sides = List(2) { n -> animateFloatAsState(if (held.at == n * 2) 1.24f else 1f, calm, label = "side").value }
    val play by animateFloatAsState((if (live.playing()) 2.1f else 1.6f) * (if (held.at == 1) 1.12f else 1f), calm, label = "play")
    BoxWithConstraints(Modifier.fillMaxWidth().padding(top = 10.dp, bottom = 16.dp), contentAlignment = Alignment.Center) {
        val room = minOf(maxWidth, 420.dp) - 8.dp
        val one = room / (sides[0] + sides[1] + play)
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            WornKey(picture(back), back.text("label"), Modifier.held(held, 0), wide = one * sides[0], high = ROW_HIGH, shape = sided(out, before), quiet = true, glyph = 25.dp, onClick = run(back))
            ToggleOf(toggle, desk, live, Modifier.held(held, 1), wide = one * play, high = ROW_HIGH, shape = sided(minOf(mid, before + 7.dp), minOf(mid, after + 7.dp)), glyph = 29.dp)
            WornKey(picture(next), next.text("label"), Modifier.held(held, 2), wide = one * sides[1], high = ROW_HIGH, shape = sided(after, end), quiet = true, glyph = 25.dp, onClick = run(next))
        }
    }
}
/** corners at its start and at its end */
private fun sided(a: Dp, b: Dp) = RoundedCornerShape(a.coerceAtLeast(0.dp), b.coerceAtLeast(0.dp), b.coerceAtLeast(0.dp), a.coerceAtLeast(0.dp))

/** The same in the player bar: play and next (Liquid Glass: previous too), and a key of the app's own at the end. `on`: what it opens is open. */
@Composable
fun RowScope.BarKeysOf(p: JSONObject, desk: Desk, live: Live, @DrawableRes icon: Int, name: String, on: Boolean, open: () -> Unit) {
    val l = LocalLook.current; val c = LocalPalette.current
    val next = p.getJSONObject("next"); val toggle = p.getJSONObject("toggle")
    val skip = { next.act()?.let { desk.use(it) }; Unit }
    if (l.expressive) {
        val held = remember { Held() }
        val fast = spring<Dp>(dampingRatio = 0.6f, stiffness = 800f)
        val a by animateDpAsState(if (held.at == 0) 8.dp else 14.dp, fast, label = "a")
        val b by animateDpAsState(when (held.at) { 1 -> 5.dp; 0 -> 14.dp; else -> 8.dp }, fast, label = "b")
        val e by animateDpAsState(if (held.at == 1) 10.dp else 22.dp, fast, label = "e")
        Row(horizontalArrangement = Arrangement.spacedBy(3.dp), verticalAlignment = Alignment.CenterVertically) {
            ToggleOf(toggle, desk, live, Modifier.held(held, 0), wide = 54.dp, high = 44.dp, shape = sided(a, a), glyph = 20.dp)
            WornKey(picture(next), next.text("label"), Modifier.held(held, 1), wide = 42.dp, high = 40.dp, shape = sided(b, e), glyph = 19.dp, onClick = skip)
        }
        Spacer(Modifier.width(6.dp))
        WornKey(icon, name, wide = 40.dp, circle = true, strong = on, glyph = 19.dp, onClick = open)
        Spacer(Modifier.width(4.dp))
        return
    }
    // on the bar Jam's play button has the page's own ink, not the accent: just what Play has
    // Liquid Glass has the same three keys here as in the full player, only smaller
    if (l.glass) {
        val back = p.getJSONObject("back")
        IconKey(picture(back), back.text("label"), size = 42.dp, bare = true, ink = c.fg, enabled = back.optBoolean("enabled", true)) { back.act()?.let { desk.use(it) } }
        ToggleOf(toggle, desk, live, wide = 42.dp)
    } else ToggleOf(toggle, desk, live, Modifier.padding(horizontal = 4.dp), wide = 44.dp, face = if (l.id == "jam") lookOf("play") else l)
    val size = if (l.glass) 42.dp else 46.dp
    IconKey(picture(next), next.text("label"), size = size, bare = true, ink = c.fg, onClick = skip)
    IconKey(icon, name, size = size, bare = true, ink = if (on) c.accent else c.fg, onClick = open)
}

// ---- thumbs and memories

/** Memories above, and the thumbs beside the rating below: two rows of one width. */
@Composable
fun ThumbsOf(p: JSONObject, desk: Desk) {
    val c = LocalPalette.current; val l = LocalLook.current
    val m = p.getJSONObject("memories"); val pressed = p.optInt("pressed")
    @Composable fun small(key: JSONObject, ink: Color? = null) {
        val run = { key.act()?.let { desk.use(it) }; Unit }
        if (l.glass) IconKey(picture(key), key.text("label"), size = 40.dp, bare = true, ink = ink ?: c.fg, enabled = key.optBoolean("enabled", true), onClick = run)
        else WornKey(picture(key), key.text("label"), wide = 37.dp, high = 34.dp, glyph = 17.dp, tint = ink, enabled = key.optBoolean("enabled", true), onClick = run)
    }
    Column(Modifier.width(THUMBS_WIDE), verticalArrangement = Arrangement.spacedBy(if (l.glass) 0.dp else 6.dp)) {
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            small(m.getJSONObject("less"))
            Text(m.text("count"), Modifier.semantics { contentDescription = m.text("said") }, style = MaterialTheme.typography.titleMedium.copy(fontFeatureSettings = "tnum"), fontWeight = FontWeight.SemiBold)
            small(m.getJSONObject("more"))
        }
        Row(Modifier.fillMaxWidth(), Arrangement.SpaceBetween, Alignment.CenterVertically) {
            small(p.getJSONObject("down"), if (pressed < 0) c.bad else null)
            p.optJSONObject("badge")?.let { BadgeOf(it.text("text"), it.text("mark"), it.text("count")) }
            small(p.getJSONObject("up"), if (pressed > 0) c.good else null)
        }
    }
}
/** The rating badge: a star, the number in the colour of its band and, small, how often the song was compared. One size everywhere. `before`: a word in front, for an average. */
@Composable
fun BadgeOf(text: String, mark: String, count: String, before: String = "") {
    val p = LocalPalette.current; val star = LocalKitchen.current.icon("Star")
    val ink = when (mark) { "top" -> p.top; "good" -> p.good; "warn" -> p.warn; "bad" -> p.bad; else -> p.muted }
    val tight = MaterialTheme.typography.labelMedium.copy(platformStyle = PlatformTextStyle(includeFontPadding = false), lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, LineHeightStyle.Trim.Both), fontFeatureSettings = "tnum")
    Row(Modifier.width(66.dp).height(26.dp).clip(RoundedCornerShape(100.dp)).background(p.surface.copy(alpha = 0.55f)).border(1.dp, p.line, RoundedCornerShape(100.dp)), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.Center) {
        if (before.isNotEmpty()) Text(before, Modifier.padding(end = 4.dp), style = tight.copy(fontSize = 8.sp), color = p.muted)
        if (star != null) Glyph(star, null, Modifier.size(11.dp), ink.copy(alpha = 0.6f))
        Text(text, Modifier.widthIn(min = 26.dp), style = tight.copy(fontSize = 12.sp), fontWeight = FontWeight.Bold, color = ink, textAlign = TextAlign.Center, maxLines = 1)
        if (count.isNotEmpty()) Text(count, Modifier.width(15.dp), style = tight.copy(fontSize = when (count.length) { 1 -> 10.sp; 2 -> 9.sp; else -> 7.5.sp }), color = p.muted, textAlign = TextAlign.Center, maxLines = 1)
    }
}

// ---- in the cover's place

/** What can stand in the cover's place. The mark flows from one to the other, and fades where it is when the one that is on is pressed again. */
@Composable
fun FacesOf(p: JSONObject, desk: Desk, on: String) {
    val l = LocalLook.current; val c = LocalPalette.current; val k = LocalKitchen.current
    val all = remember(p) { p.optJSONArray("options").objects() }
    val act = p.act() ?: return
    val lit = all.indexOfFirst { it.text("id") == on }
    val at = remember { Animatable(lit.coerceAtLeast(0).toFloat()) }
    val seen = remember { Animatable(if (lit < 0) 0f else 1f) }
    LaunchedEffect(lit) {
        if (lit < 0) { seen.animateTo(0f, tween(200)); return@LaunchedEffect }
        if (seen.value < 0.1f) at.snapTo(lit.toFloat()) else launch { at.animateTo(lit.toFloat(), spring(dampingRatio = 0.72f, stiffness = 380f)) }
        seen.animateTo(1f, tween(160))
    }
    val track = RoundedCornerShape(if (l.expressive) 20.dp else minOf(l.control, 23.dp))
    val mark = RoundedCornerShape(if (l.expressive) 16.dp else minOf(l.control, 19.dp))
    val line = if (l.glass) null else l.tonalLine(c)
    val round = if (l.glass) null else l.strongLine(c)
    Box(Modifier.size(52.dp * all.size + 8.dp, 46.dp).then(if (l.glass) Modifier.glassy(RoundedCornerShape(100.dp)) else Modifier.clip(track).background(if (l.expressive) c.ex.s3 else l.tonal(c)).then(if (line != null) Modifier.border(edge(l), line, track) else Modifier))) {
        Box(Modifier.padding(4.dp).size(52.dp, 38.dp).graphicsLayer { translationX = at.value * 52.dp.toPx(); alpha = seen.value }.clip(mark).background(if (l.glass) c.fg.copy(alpha = 0.24f) else l.strong(c)).then(if (round != null) Modifier.border(1.dp, round, mark) else Modifier))
        Row(Modifier.fillMaxSize().padding(4.dp)) {
            for ((n, f) in all.withIndex()) {
                val ink = if (l.glass) c.fg.copy(alpha = if (lit < 0 || lit == n) 1f else 0.7f) else if (lit == n) l.strongInk(c) else if (l.expressive) c.ex.onSc else c.fg
                Box(Modifier.size(52.dp, 38.dp).semantics { selected = lit == n }.clickable(remember { MutableInteractionSource() }, null, role = Role.Button) { desk.use(act, if (lit == n) "" else f.text("id")) }, contentAlignment = Alignment.Center) { k.icon(f.text("icon"))?.let { Glyph(it, f.text("label"), Modifier.size(20.dp), ink) } }
            }
        }
    }
}

// ---- lines that are pulled

private fun clock(seconds: Float): String { val s = seconds.coerceAtLeast(0f).toInt(); return if (s >= 3600) "%d:%02d:%02d".format(s / 3600, s / 60 % 60, s % 60) else "%d:%02d".format(s / 60, s % 60) }

/** Follows a finger along its width: `move` while it is down, `done` when it lets go, `stop` when something else took it. */
private fun Modifier.pulled(key: Any?, move: (Float) -> Unit, done: () -> Unit, stop: () -> Unit) = this
    .pointerInput(key) { detectTapGestures(onPress = { move((it.x / size.width).coerceIn(0f, 1f)); if (tryAwaitRelease()) done() else stop() }) }
    .pointerInput(key) { detectHorizontalDragGestures(onDragStart = { move((it.x / size.width).coerceIn(0f, 1f)) }, onDragEnd = { done() }, onDragCancel = { stop() }) { c, _ -> c.consume(); move((c.position.x / size.width).coerceIn(0f, 1f)) } }

/** The place in the song. It only jumps when the finger lets go. */
@Composable
fun SeekOf(p: JSONObject, desk: Desk, live: Live) {
    val c = LocalPalette.current
    val act by rememberUpdatedState(p.act())
    val now by rememberUpdatedState(live)
    var at by remember { mutableFloatStateOf(live.at()) }
    var long by remember { mutableFloatStateOf(live.length()) }
    LaunchedEffect(Unit) { while (true) { at = now.at(); long = now.length(); delay(200) } }
    var held by remember { mutableStateOf<Float?>(null) }
    val share = { held ?: if (long > 0f) (at / long).coerceIn(0f, 1f) else 0f }
    fun to(x: Float) { if (long > 0f) { at = x * long; act?.let { desk.use(it, at) } } }
    // only what is written follows every second; the line itself is drawn anew without the page
    val said by remember { derivedStateOf { (share() * 200).roundToInt() / 200f } }
    val here by remember { derivedStateOf { clock(share() * long) } }
    val left by remember { derivedStateOf { if (long > 0f) "-" + clock(long - (share() * long).toInt()) else "" } }
    Column(Modifier.fillMaxWidth()) {
        val touch = Modifier.fillMaxWidth().height(34.dp).semantics { contentDescription = p.text("label"); progressBarRangeInfo = ProgressBarRangeInfo(said, 0f..1f); setProgress { to(it); true } }
            .pulled(Unit, { held = it }, { held?.let(::to); held = null }, { held = null })
        LineOf(share, held != null, live.playing(), touch)
        Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.SpaceBetween) {
            Text(here, style = MaterialTheme.typography.labelMedium, color = c.muted)
            Text(left, style = MaterialTheme.typography.labelMedium, color = c.muted)
        }
    }
}

/** How loud it is, always open. */
@Composable
fun VolumeOf(p: JSONObject, desk: Desk, live: Live, modifier: Modifier = Modifier) = Row(modifier, verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
    val c = LocalPalette.current; val l = LocalLook.current
    val act = p.act() ?: return@Row
    LocalKitchen.current.icon(p.text("icon"))?.let { Glyph(it, null, Modifier.size(19.dp), c.muted) }
    if (l.glass) { Level(live.volume(), { desk.use(act, it) }, { desk.use(act, it) }, Modifier.weight(1f).semantics { contentDescription = p.text("label") }, 100); return@Row }
    var held by remember { mutableStateOf(false) }
    val touch = Modifier.weight(1f).height(34.dp).semantics { contentDescription = p.text("label"); progressBarRangeInfo = ProgressBarRangeInfo(live.volume(), 0f..1f); setProgress { desk.use(act, it); true } }
        .pulled(act.toString(), { held = true; desk.use(act, it) }, { held = false }, { held = false })
    if (l.expressive) Thick(live.volume, held, touch) else LineOf(live.volume, held, false, touch)
}

/** A slider's line in the look that is worn, `share` of it done. */
@Composable
private fun LineOf(share: () -> Float, held: Boolean, playing: Boolean, modifier: Modifier) {
    val l = LocalLook.current; val p = LocalPalette.current
    if (l.expressive) { Wave(share, held, playing, modifier); return }
    if (l.glass) {
        // thin, without a thumb; under the finger it grows
        val thick by animateDpAsState(if (held) 9.dp else 4.dp, spring(dampingRatio = 0.6f, stiffness = 500f), label = "thick")
        Canvas(modifier) {
            val h = thick.toPx(); val y = (size.height - h) / 2; val r = CornerRadius(h / 2); val s = share()
            drawRoundRect(p.fg.copy(alpha = 0.26f), Offset(0f, y), Size(size.width, h), r)
            if (s > 0f) drawRoundRect(p.fg.copy(alpha = 0.92f), Offset(0f, y), Size((size.width * s).coerceAtLeast(h), h), r)
        }
        return
    }
    val r = RAILS[l.id] ?: RAILS.getValue("play")
    val big by animateFloatAsState(if (held) 1.3f else 1f, spring(dampingRatio = 0.6f, stiffness = 600f), label = "big")
    val played by animateColorAsState(if (r.ink && !held) p.fg else p.accent, tween(140), label = "played")
    Canvas(modifier) {
        val y = size.height / 2
        val thick = r.thick.dp.toPx(); val half = r.wide.dp.toPx() / 2; val round = if (r.soft) CornerRadius(thick / 2) else CornerRadius.Zero
        val x = (size.width * share()).coerceIn(half, (size.width - half).coerceAtLeast(half))
        drawRoundRect(p.fg.copy(alpha = r.rest), Offset(0f, y - thick / 2), Size(size.width, thick), round)
        drawRoundRect(played, Offset(0f, y - thick / 2), Size(x, thick), round)
        if (r.halo > 0f) drawCircle(p.accent.copy(alpha = 0.25f), half + r.halo.dp.toPx() * big, Offset(x, y))
        if (r.high > r.wide) { val high = r.high.dp.toPx() * big; drawRect(p.fg, Offset(x - half, y - high / 2), Size(half * 2, high)) }
        else drawCircle(if (r.ink) p.fg else p.accent, half * (if (r.halo > 0f) 1f else big), Offset(x, y))
    }
}
/** Expressive's volume: a thick bar, and a thin handle that stands free of both sides. */
@Composable
private fun Thick(share: () -> Float, held: Boolean, modifier: Modifier) {
    val p = LocalPalette.current
    val thin by animateDpAsState(if (held) 2.dp else 4.dp, spring(dampingRatio = 0.6f, stiffness = 800f), label = "thin")
    Canvas(modifier) {
        val h = 16.dp.toPx(); val high = 30.dp.toPx(); val w = thin.toPx(); val gap = 5.dp.toPx(); val y = size.height / 2
        val x = (size.width * share()).coerceIn(w / 2, size.width - w / 2)
        val r = CornerRadius(h / 2)
        if (x - gap > h / 2) drawRoundRect(p.accent, Offset(0f, y - h / 2), Size(x - gap, h), r)
        if (size.width - x - gap > h / 2) drawRoundRect(p.bg.mix(p.accent, 0.22f), Offset(x + gap, y - h / 2), Size(size.width - x - gap, h), r)
        drawRoundRect(p.accent, Offset(x - w / 2, y - high / 2), Size(w, high), CornerRadius(w / 2))
    }
}

/** What it is drawn from; every value goes to its goal by itself. */
private class Swell { var grow = 0f; var bloom = 0f; var amp = 0f; var turn = 0f; var phase = 0f; var x = Float.NaN }
/** Expressive: a wave while it plays, flat when it does not, and a disc that blooms into a cookie under the finger and rolls as far as it is moved. */
@Composable
private fun Wave(share: () -> Float, held: Boolean, playing: Boolean, modifier: Modifier) {
    val p = LocalPalette.current
    val s = remember { Swell() }
    var turn by remember { mutableIntStateOf(0) }
    val lively = remember { ValueAnimator.areAnimatorsEnabled() }
    LaunchedEffect(playing, held) {
        val grow = if (held) 1f else 0f; val amp = if (playing && lively) 1f else 0f
        if (!lively) { s.grow = grow; s.bloom = grow; s.amp = amp; turn++; return@LaunchedEffect }
        var last = 0L
        while (true) {
            withFrameNanos { now ->
                val dt = if (last == 0L) 0.016f else ((now - last) / 1e9f).coerceAtMost(0.05f); last = now
                fun to(from: Float, goal: Float, slow: Float) = from + (goal - from) * (1 - exp(-dt / slow))
                s.grow = to(s.grow, grow, 0.06f); s.bloom = to(s.bloom, grow, 0.07f); s.amp = to(s.amp, amp, 0.2f)
                if (playing) s.phase = (s.phase + dt * WAVE_LONG) % WAVE_LONG
                turn++
            }
            if (!playing && !held && s.grow < 0.01f && s.bloom < 0.01f && s.amp < 0.01f) { s.grow = 0f; s.bloom = 0f; s.amp = 0f; turn++; break }
        }
    }
    val rest = remember(p) { p.bg.mix(p.accent, 0.22f) }
    val path = remember { Path() }
    Canvas(modifier) {
        turn
        val k = 1.dp.toPx(); val y = size.height / 2; val bar = WAVE_BAR * k
        val r = k * (5 + 2 * s.grow + 1.2f * s.bloom)
        val lobe = 0.11f * s.bloom
        val reach = r * (1 + lobe)
        val x = (size.width * share()).coerceIn(reach, (size.width - reach).coerceAtLeast(reach))
        if (s.bloom > 0.2f && !s.x.isNaN()) s.turn += (x - s.x) / r
        s.x = x
        val gap = reach + 3.2f * k + bar / 2
        fun high(at: Float) = y + WAVE_HIGH * k * s.amp * sin(2 * PI.toFloat() * (at / k - s.phase) / WAVE_LONG)
        if (x + gap < size.width - bar / 2) drawLine(rest, Offset(x + gap, y), Offset(size.width - bar / 2, y), bar, StrokeCap.Round)
        val end = x - gap
        if (end > bar / 2) {
            path.rewind(); path.moveTo(bar / 2, high(bar / 2))
            var at = bar / 2; while (at < end) { at = minOf(at + 3 * k, end); path.lineTo(at, high(at)) }
            drawPath(path, p.accent, style = Stroke(bar, cap = StrokeCap.Round))
        }
        cookie(path, Offset(x, y), r, lobe, s.turn); drawPath(path, p.accent)
    }
}
private fun DrawScope.cookie(path: Path, at: Offset, r: Float, lobe: Float, turn: Float) {
    path.rewind()
    for (i in 0..120) {
        val a = i / 120f * 2 * PI.toFloat(); val far = r * (1 + lobe * cos(9 * (a + turn)))
        val x = at.x + far * cos(a); val y = at.y + far * sin(a)
        if (i == 0) path.moveTo(x, y) else path.lineTo(x, y)
    }
    path.close()
}

// ---- behind it all. Not a part: the app says what lies here

/** The page's own colour with a breath of the cover's, `cover` drawing those; as the web's blurred cover under its veil. Not for Liquid Glass, which takes every colour from the cover. */
@Composable
fun Veiled(cover: @Composable () -> Unit) {
    val p = LocalPalette.current
    Box(Modifier.fillMaxSize().background(p.bg)) { Box(Modifier.fillMaxSize().graphicsLayer { alpha = if (p.dark) 0.5f else 0.24f }) { cover() } }
}
