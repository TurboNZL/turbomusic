// A cover's own colours, as the light behind the full-screen player: a few large, very soft patches that drift slowly.
package app.turbomusic.ui

import android.animation.ValueAnimator
import android.graphics.Bitmap
import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.CompositingStrategy
import androidx.compose.ui.graphics.TransformOrigin
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.unit.dp
import app.turbomusic.play.Deck
import kotlin.math.PI
import kotlin.math.exp
import kotlin.math.sin
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import turbonzl.kit.Palette
import turbonzl.kit.mix

/** Six colours, the most of the cover first, all of them dark enough for white letters. */
@Immutable
data class Mood(val inks: List<Color>, val weights: List<Float>) {
    private fun part(f: (Color) -> Float): Float { var sum = 0f; for (i in inks.indices) sum += f(inks[i]) * weights[i]; return sum / weights.sum() }
    val mean: Color = Color(part { it.red }, part { it.green }, part { it.blue })
    companion object { val none = Mood(List(6) { behindText(Color(0.22f, 0.22f, 0.26f)) }, List(6) { 0.17f }) }
}

private fun behindText(c: Color): Color {
    val grey = 0.213f * c.red + 0.715f * c.green + 0.072f * c.blue
    var rgb = listOf(c.red, c.green, c.blue).map { (grey + (it - grey) * 0.88f).coerceIn(0f, 1f) }
    // never quite black: glass on it would not be seen
    val top = rgb.max()
    if (top < 0.16f) rgb = rgb.map { it + 0.16f - top }
    fun made() = Color(rgb[0], rgb[1], rgb[2])
    var n = 0
    while (made().luminance() > 0.105f && n++ < 80) rgb = rgb.map { it * 0.97f }
    return made()
}

private const val N = 20
fun moodOf(b: Bitmap): Mood {
    // the cover made very small, so that single dots do not count
    val px = IntArray(N * N).also { Bitmap.createScaledBitmap(b, N, N, true).getPixels(it, 0, N, 0, 0, N, N) }
    val dots = px.map { floatArrayOf((it shr 16 and 255) / 255f, (it shr 8 and 255) / 255f, (it and 255) / 255f) }
    fun far(a: FloatArray, c: FloatArray) = (0..2).sumOf { ((a[it] - c[it]) * (a[it] - c[it])).toDouble() }
    val mean = FloatArray(3) { k -> dots.map { it[k] }.average().toFloat() }
    // each new start is the colour furthest from those there are
    val seeds = mutableListOf(dots.minBy { far(it, mean) }.copyOf())
    while (seeds.size < 5) { val c = dots.maxBy { d -> seeds.minOf { far(it, d) } }; if (seeds.minOf { far(it, c) } < 0.01) break; seeds += c.copyOf() }
    var many = IntArray(seeds.size)
    repeat(8) {
        val groups = dots.groupBy { d -> seeds.indices.minBy { far(seeds[it], d) } }
        many = IntArray(seeds.size) { groups[it]?.size ?: 0 }
        for ((i, g) in groups) seeds[i] = FloatArray(3) { k -> g.map { it[k] }.average().toFloat() }
    }
    val found = seeds.indices.map { seeds[it] to many[it] / dots.size.toFloat() }.filter { it.second > 0.015f }.sortedByDescending { it.second }
    // what takes much of the cover takes several patches
    val share = found.map { it.second }.toMutableList()
    val six = List(6) { val i = share.indices.maxBy { share[it] }; share[i] *= 0.5f; found[i] }
    return Mood(six.map { behindText(Color(it.first[0], it.first[1], it.first[2])) }, six.map { it.second })
}

@Composable
fun mood(cover: String?): Mood = produceState(Mood.none, cover) { value = cover?.let { c -> Covers.load(c, 170)?.let { withContext(Dispatchers.Default) { moodOf(it) } } } ?: Mood.none }.value

/** The colours in the player: everything takes its tint from the background, not from the app's accent. */
fun Palette.within(m: Mood): Palette {
    val top = maxOf(m.mean.red, m.mean.green, m.mean.blue, 0.01f)
    val bright = Color(m.mean.red / top, m.mean.green / top, m.mean.blue / top)
    val quiet = bright.mix(Color.White, 0.62f)
    return copy(dark = true, bg = m.mean, surface = m.mean, raised = m.mean.mix(Color.White, 0.25f), line = Color.White.copy(alpha = 0.2f), fg = Color.White, muted = quiet, accent = Color.White, accentInk = m.mean.mix(Color.Black, 0.4f), top = quiet)
}

private val AT = listOf(0.36f to 0.30f, 0.90f to 0.92f, 0.98f to 0.12f, 0.04f to 0.95f, 0.62f to 0.62f, 0.05f to 0.10f)
/** a soft hill, so that no patch has an edge */
private val HILL = List(7) { it / 6f to exp(-(it / 6f) * (it / 6f) * 4.2f) - 0.015f }

private const val SMALL = 8f
@Composable
fun Patches(m: Mood) {
    val inks = m.inks.map { animateColorAsState(it, tween(1100), label = "patch") }
    var drift by remember { mutableFloatStateOf(0f) }
    LaunchedEffect(Deck.playing) { if (Deck.playing && ValueAnimator.areAnimatorsEnabled()) while (true) { delay(50); drift += 0.05f } }
    // nothing in it is sharp, so it is painted small and made large: a sixty-fourth of the work, twenty times a second
    BoxWithConstraints(Modifier.fillMaxSize().clipToBounds()) {
        Canvas(Modifier.requiredSize(maxWidth / SMALL + 1.dp, maxHeight / SMALL + 1.dp).align(Alignment.TopStart).graphicsLayer { transformOrigin = TransformOrigin(0f, 0f); scaleX = SMALL; scaleY = SMALL; compositingStrategy = CompositingStrategy.Offscreen }) {
            drawRect(inks[0].value)
            val wide = maxOf(size.width, size.height)
            for (i in 5 downTo 0) {
                fun way(slow: Float, off: Float) = sin(drift / slow * 2 * PI.toFloat() + off)
                val at = Offset(size.width * (AT[i].first + 0.13f * way(31f + 5 * i, i * 1.9f)), size.height * (AT[i].second + 0.15f * way(43f - 4 * i, i * 2.7f + 1)))
                val r = wide * (0.62f + 0.06f * way(27f + 3 * i, i.toFloat()))
                val c = inks[i].value
                drawRect(Brush.radialGradient(*HILL.map { (t, a) -> t to c.copy(alpha = a.coerceIn(0f, 1f) * 0.92f) }.toTypedArray(), center = at, radius = r))
            }
        }
    }
}
