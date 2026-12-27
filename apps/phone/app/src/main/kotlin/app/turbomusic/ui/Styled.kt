// The player's buttons and its seek bar in the five styles that are not Liquid Glass, as the web app has them: `.btn`, `.btn-accent`, `.bt-range` and
// `.bt-now-transport` in the engine's themes/themes/*/style.css, and its m3eSeek.ts. In Liquid Glass every one of these is the kit's own part, unchanged.
package app.turbomusic.ui

import android.animation.ValueAnimator
import androidx.annotation.DrawableRes
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.*
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.turbomusic.R
import app.turbomusic.play.Deck
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.sin
import kotlinx.coroutines.delay
import turbonzl.kit.*

/** How a button of the style is filled, edged and written on. `strong`: the one that matters most (`.btn-accent`). `down`: under the finger. */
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
 * A button with an icon that wears the style. `circle`: round in every style, as the web's play button. `shape`: the corners it has in a joined row; without one
 * it takes the style's own. `quiet`: a joined row's lower colour in Expressive.
 */
@Composable
fun Key(@DrawableRes icon: Int, name: String, modifier: Modifier = Modifier, wide: Dp = 44.dp, high: Dp = wide, strong: Boolean = false, circle: Boolean = false, shape: RoundedCornerShape? = null, quiet: Boolean = false, glyph: Dp = minOf(wide, high) * 0.46f, tint: Color? = null, enabled: Boolean = true, face: Look = LocalLook.current, run: () -> Unit) {
    val p = LocalPalette.current
    val source = remember { MutableInteractionSource() }
    val down by source.collectIsPressedAsState()
    val d = dress(face, p, strong, down)
    val fill by animateColorAsState(if (quiet && !strong) (if (down) p.ex.s3.mix(p.fg, 0.12f) else p.ex.s3) else d.fill, tween(110), label = "fill")
    val half = high / 2
    // the web's corners in Expressive: 20, and about a third of that under the finger
    val r by animateDpAsState(if (circle) half else if (face.expressive) (if (down) 7.dp else minOf(20.dp, half)) else minOf(face.control, half), spring(dampingRatio = 0.6f, stiffness = 800f), label = "round")
    val give by animateFloatAsState(if (!down || shape != null) 1f else when (face.id) { "jam", "groove" -> 0.97f; "expressive" -> 0.95f; else -> 1f }, spring(dampingRatio = 0.6f, stiffness = 800f), label = "give")
    val s = shape ?: RoundedCornerShape(r.coerceAtLeast(0.dp))
    val line = d.line
    Box(modifier.size(wide, high).graphicsLayer { scaleX = give; scaleY = give; alpha = if (enabled) 1f else 0.4f }.clip(s).background(fill)
        .then(if (line != null) Modifier.border(if (face.id == "groove") 2.dp else 1.dp, line, s) else Modifier)
        .clickable(source, null, enabled, role = Role.Button, onClick = run), contentAlignment = Alignment.Center) {
        Glyph(icon, name, Modifier.size(glyph), tint ?: d.ink)
    }
}

/** Play or pause on the style's strongest button. It turns into a wheel only when the sound is really slow to come. */
@Composable
fun PlayFace(modifier: Modifier = Modifier, wide: Dp, high: Dp = wide, shape: RoundedCornerShape? = null, glyph: Dp = high * 0.42f, face: Look = LocalLook.current) = Box(modifier.size(wide, high), contentAlignment = Alignment.Center) {
    var slow by remember { mutableStateOf(false) }
    LaunchedEffect(Deck.loading) { if (Deck.loading) { delay(400); slow = true } else slow = false }
    Key(if (Deck.playing) R.drawable.ic_pause else R.drawable.ic_play, if (Deck.playing) "Pause" else "Play", wide = wide, high = high, strong = true, circle = shape == null, shape = shape, glyph = glyph, tint = if (slow) Color.Transparent else null, face = face) { Deck.toggle() }
    val p = LocalPalette.current
    if (slow) CompositionLocalProvider(LocalPalette provides p.copy(accent = face.strongInk(p))) { Loading(Modifier.size(high * 0.55f)) }
}

/** Previous, play and next. Expressive: one joined row that moves as one. The others: three buttons, the middle one round. */
@Composable
fun Transport() {
    val l = LocalLook.current
    if (!l.expressive) {
        Row(Modifier.fillMaxWidth(), Arrangement.spacedBy(18.dp, Alignment.CenterHorizontally), Alignment.CenterVertically) {
            Key(R.drawable.ic_skip_back, "Previous", wide = 62.dp, high = 48.dp, glyph = 23.dp) { Deck.previous() }
            PlayFace(wide = 70.dp)
            Key(R.drawable.ic_skip_forward, "Next", wide = 62.dp, high = 48.dp, glyph = 23.dp) { Deck.next() }
        }
        return
    }
    val held = remember { Held() }
    val fast = spring<Dp>(dampingRatio = 0.6f, stiffness = 800f)
    val calm = spring<Float>(dampingRatio = 0.6f, stiffness = 500f)
    // the middle one's corners, and what the outer two turn to it: they tighten and give way together
    val mid by animateDpAsState(if (held.at == 1) 16.dp else 26.dp, fast, label = "mid")
    val before by animateDpAsState(when (held.at) { 0 -> 9.dp; 1 -> 16.dp; else -> 26.dp }, fast, label = "before")
    val after by animateDpAsState(when (held.at) { 2 -> 9.dp; 1 -> 16.dp; else -> 26.dp }, fast, label = "after")
    val out by animateDpAsState(if (held.at == 0) 16.dp else 34.dp, fast, label = "out")
    val end by animateDpAsState(if (held.at == 2) 16.dp else 34.dp, fast, label = "end")
    val sides = List(2) { n -> animateFloatAsState(if (held.at == n * 2) 1.24f else 1f, calm, label = "side").value }
    val play by animateFloatAsState((if (Deck.playing) 2.1f else 1.6f) * (if (held.at == 1) 1.12f else 1f), calm, label = "play")
    fun corners(a: Dp, b: Dp) = RoundedCornerShape(a.coerceAtLeast(0.dp), b.coerceAtLeast(0.dp), b.coerceAtLeast(0.dp), a.coerceAtLeast(0.dp))
    BoxWithConstraints(Modifier.fillMaxWidth(), contentAlignment = Alignment.Center) {
        val room = minOf(maxWidth, 420.dp) - 8.dp
        val one = room / (sides[0] + sides[1] + play)
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp), verticalAlignment = Alignment.CenterVertically) {
            Key(R.drawable.ic_skip_back, "Previous", Modifier.held(held, 0), wide = one * sides[0], high = 68.dp, shape = corners(out, before), quiet = true, glyph = 25.dp) { Deck.previous() }
            PlayFace(Modifier.held(held, 1), wide = one * play, high = 68.dp, shape = corners(minOf(mid, before + 7.dp), minOf(mid, after + 7.dp)), glyph = 29.dp)
            Key(R.drawable.ic_skip_forward, "Next", Modifier.held(held, 2), wide = one * sides[1], high = 68.dp, shape = corners(after, end), quiet = true, glyph = 25.dp) { Deck.next() }
        }
    }
}

/** The bar's buttons: play on the style's own round button, and in Expressive the web's joined pair with the queue beside it. */
@Composable
fun RowScope.BarKeys(queue: Boolean, open: () -> Unit) {
    val l = LocalLook.current
    val p = LocalPalette.current
    if (l.expressive) {
        val held = remember { Held() }
        val fast = spring<Dp>(dampingRatio = 0.6f, stiffness = 800f)
        val a by animateDpAsState(if (held.at == 0) 8.dp else 14.dp, fast, label = "a")
        val b by animateDpAsState(when (held.at) { 1 -> 5.dp; 0 -> 14.dp; else -> 8.dp }, fast, label = "b")
        val c by animateDpAsState(if (held.at == 1) 10.dp else 22.dp, fast, label = "c")
        Row(horizontalArrangement = Arrangement.spacedBy(3.dp), verticalAlignment = Alignment.CenterVertically) {
            PlayFace(Modifier.held(held, 0), wide = 54.dp, high = 44.dp, shape = RoundedCornerShape(a.coerceAtLeast(0.dp)), glyph = 20.dp)
            Key(R.drawable.ic_skip_forward, "Next", Modifier.held(held, 1), wide = 42.dp, high = 40.dp, shape = RoundedCornerShape(b.coerceAtLeast(0.dp), c.coerceAtLeast(0.dp), c.coerceAtLeast(0.dp), b.coerceAtLeast(0.dp)), glyph = 19.dp) { Deck.next() }
        }
        Spacer(Modifier.width(6.dp))
        Key(R.drawable.ic_list_music, "Queue", wide = 40.dp, circle = true, strong = queue, glyph = 19.dp, run = open)
        Spacer(Modifier.width(4.dp))
        return
    }
    // Jam's play button is the page's own ink on the bar, not the accent (`.bt-player .btn-accent`): just what Play has
    PlayFace(Modifier.padding(horizontal = 4.dp), wide = 44.dp, face = if (l.id == "jam") lookOf("play") else l)
    IconKey(R.drawable.ic_skip_forward, "Next", size = 46.dp, bare = true, ink = p.fg) { Deck.next() }
    IconKey(R.drawable.ic_list_music, "Queue", size = 46.dp, bare = true, ink = if (queue) p.accent else p.fg, run = open)
}

/** The seek bar as the style draws it: `share` of it played, `held` under the finger. */
@Composable
fun Rail(share: Float, held: Boolean, modifier: Modifier) {
    val l = LocalLook.current
    val p = LocalPalette.current
    if (l.expressive) { Wave(share, held, modifier); return }
    val big by animateFloatAsState(if (held) 1.3f else 1f, spring(dampingRatio = 0.6f, stiffness = 600f), label = "big")
    // Jam's turns to the accent while it is touched
    val played by animateColorAsState(if (l.id == "jam" && !held) p.fg else p.accent, tween(140), label = "played")
    val rest = p.fg.copy(alpha = if (l.id == "play") 0.25f else 0.28f)
    Canvas(modifier) {
        val y = size.height / 2
        val thick = when (l.id) { "jam" -> 4.dp; "wired" -> 2.dp; else -> 3.dp }.toPx()
        val round = if (l.id == "jam") CornerRadius(thick / 2) else CornerRadius.Zero
        val half = when (l.id) { "groove" -> 4.dp; "wired" -> 7.dp; "jam" -> 6.dp; else -> 6.5.dp }.toPx()
        val x = (size.width * share).coerceIn(half, (size.width - half).coerceAtLeast(half))
        drawRoundRect(rest, Offset(0f, y - thick / 2), Size(size.width, thick), round)
        drawRoundRect(played, Offset(0f, y - thick / 2), Size(x, thick), round)
        when (l.id) {
            "groove" -> { val high = 24.dp.toPx() * big; drawRect(p.fg, Offset(x - half, y - high / 2), Size(half * 2, high)) }
            "wired" -> { drawCircle(p.accent.copy(alpha = 0.25f), half + 6.dp.toPx() * big, Offset(x, y)); drawCircle(p.accent, half, Offset(x, y)) }
            else -> drawCircle(if (l.id == "jam") p.fg else p.accent, half * big, Offset(x, y))
        }
    }
}

/** What it is drawn from; every value goes to its goal by itself. */
private class Swell { var grow = 0f; var bloom = 0f; var amp = 0f; var turn = 0f; var phase = 0f; var x = Float.NaN }
/** Expressive: a wave while it plays, flat when it does not, and a disc that blooms into a cookie under the finger and rolls as far as it is moved. */
@Composable
private fun Wave(share: Float, held: Boolean, modifier: Modifier) {
    val p = LocalPalette.current
    val s = remember { Swell() }
    var turn by remember { mutableIntStateOf(0) }
    val lively = remember { ValueAnimator.areAnimatorsEnabled() }
    val playing = Deck.playing
    LaunchedEffect(playing, held) {
        val grow = if (held) 1f else 0f; val amp = if (playing && lively) 1f else 0f
        if (!lively) { s.grow = grow; s.bloom = grow; s.amp = amp; turn++; return@LaunchedEffect }
        var last = 0L
        while (true) {
            withFrameNanos { now ->
                val dt = if (last == 0L) 0.016f else ((now - last) / 1e9f).coerceAtMost(0.05f); last = now
                fun to(from: Float, goal: Float, slow: Float) = from + (goal - from) * (1 - exp(-dt / slow))
                s.grow = to(s.grow, grow, 0.06f); s.bloom = to(s.bloom, grow, 0.07f); s.amp = to(s.amp, amp, 0.2f)
                if (playing) s.phase = (s.phase + dt * 40f) % 40f
                turn++
            }
            if (!playing && !held && s.grow < 0.01f && s.bloom < 0.01f && s.amp < 0.01f) { s.grow = 0f; s.bloom = 0f; s.amp = 0f; turn++; break }
        }
    }
    val rest = remember(p) { p.bg.mix(p.accent, 0.22f) }
    val path = remember { Path() }
    Canvas(modifier) {
        turn
        val k = 1.dp.toPx(); val y = size.height / 2; val bar = 4 * k
        val r = k * (5 + 2 * s.grow + 1.2f * s.bloom)
        val lobe = 0.11f * s.bloom
        val reach = r * (1 + lobe)
        val x = (size.width * share).coerceIn(reach, (size.width - reach).coerceAtLeast(reach))
        if (s.bloom > 0.2f && !s.x.isNaN()) s.turn += (x - s.x) / r
        s.x = x
        val gap = reach + 3.2f * k + bar / 2
        fun high(at: Float) = y + 1.5f * k * s.amp * sin(2 * PI.toFloat() * (at / k - s.phase) / 40f)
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

/** Behind the player in these styles: the page's own colour with a breath of the cover's, as the web's blurred cover under its veil. */
@Composable
fun Veiled(m: Mood) {
    val p = LocalPalette.current
    // the patches are dark, for white letters; on a light page they are taken up to their full brightness
    val lit = remember(m, p.dark) { if (p.dark) m else m.copy(inks = m.inks.map { val top = maxOf(it.red, it.green, it.blue, 0.01f); Color(it.red / top, it.green / top, it.blue / top) }) }
    Box(Modifier.fillMaxSize().background(p.bg)) { Box(Modifier.fillMaxSize().graphicsLayer { alpha = if (p.dark) 0.5f else 0.24f }) { Patches(lit) } }
}
