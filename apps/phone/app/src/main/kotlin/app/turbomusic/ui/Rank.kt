package app.turbomusic.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.tween
import androidx.compose.foundation.*
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import app.turbomusic.play.Taste
import org.json.JSONObject
import turbonzl.kit.*

/** Where a thing stands: its left edge, how far its lower edge is above the bottom of the page, its width, and how far it leans. */
private class At(val x: Float, val up: Float, val wide: Float, val turn: Float)

/** Two songs, one press for the better one. What is asked is the core's; this lays it on the sweep of a thumb. */
@Composable
fun Rank(store: Store, room: PaddingValues) {
    val a = answer("rank", JSONObject(), Triple(store.turn, Deck.now?.id, store.askTurn))?.it
    val s = remember(a) { a?.list("sections")?.each(::section)?.firstOrNull() } ?: return
    if (s.picks.isEmpty()) return Box(Modifier.fillMaxSize().padding(room)) { Blank((s.icon ?: Icon.Disc3).drawable, s.title) }
    DisposableEffect(Unit) { onDispose { Taste.stop() } }
    LaunchedEffect(store.full) { if (store.full) Taste.stop() }
    val votes = s.picks.filter { !it.of.isNull("winner") }
    val skip = s.picks.firstOrNull { it.of.isNull("winner") }
    val thumb = Prefs.thumb
    Column(Modifier.fillMaxSize().padding(room)) {
        Title(s.title, Modifier.fillMaxWidth())
        BoxWithConstraints(Modifier.weight(1f).fillMaxWidth()) {
            val w = maxWidth
            // drawn for 340 by 430; larger or smaller as the page has room for
            val k = minOf(w.value / 340f, maxHeight.value / 430f)
            val none = thumb == "none"
            val middle = minOf(216f, (maxHeight.value / k - 100f) / 2)
            val cards = if (none) listOf(At((w.value / k - middle) / 2, 94f + middle, middle, 0f), At((w.value / k - middle) / 2, 80f, middle, 0f))
                else listOf(At(146f, 201f, 172f, -7f), At(30f, 41f, 164f, -19f))
            // towards the right edge for a right thumb, the same from the left edge for a left one
            fun across(x: Float, wide: Float): Dp = when (thumb) { "left" -> (340f - x - wide) * k; "right" -> w.value - (340f - x) * k; else -> x * k }.dp
            val lean = if (thumb == "left") -1f else 1f
            fun Modifier.at(x: Float, up: Float, wide: Float) = align(Alignment.BottomStart).offset(across(x, wide), (-up * k).dp).size((wide * k).dp)
            // the next two come in where these were
            AnimatedContent(s.rows, Modifier.fillMaxSize(), transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(160)) }, contentKey = { it.map(Item::id) }, label = "rank") { two ->
                Box(Modifier.fillMaxSize()) {
                    for ((n, i) in two.withIndex()) {
                        val c = cards[n]
                        val b = votes.getOrNull(n) ?: continue
                        Card(store, i, "${s.label} ${i.title}", b.said, (c.wide * k).dp, Modifier.at(c.x, c.up, c.wide).graphicsLayer { rotationZ = c.turn * lean }) { Taste.stop(); store.vote(b.of, null) }
                    }
                }
            }
            val (skipAt, undoAt) = when (thumb) { "none" -> At(266f, 8f, 64f, 0f) to At(10f, 8f, 64f, 0f); else -> At(234f, 37f, 64f, 0f) to At(272f, 123f, 48f, 0f) }
            skip?.let { b -> Round(b.label, b.said, true, Modifier.at(skipAt.x, skipAt.up, skipAt.wide)) { Taste.stop(); if (b.deed == Deed.Another) store.tell("another") } }
            Round("Undo", "Take back the last answer", store.voted, Modifier.at(undoAt.x, undoAt.up, undoAt.wide)) { store.unvote() }
        }
    }
}

/** A cover to press for "this one", with its name on it and a key that lets a few seconds be heard. */
@Composable
private fun Card(store: Store, i: Item, listen: String, pick: String, wide: Dp, modifier: Modifier, press: () -> Unit) {
    val context = LocalContext.current
    val source = remember { MutableInteractionSource() }
    val round = RoundedCornerShape(minOf(LocalLook.current.card, 26.dp))
    val on = Taste.on == i.id
    Box(modifier.squeeze(source).clip(round).semantics { contentDescription = pick }.handy({ menuOf(store, i) }, i.title, source, press)) {
        Cover(i, wide, round = 0.dp)
        Row(Modifier.align(Alignment.BottomCenter).fillMaxWidth().background(Brush.verticalGradient(listOf(Color.Transparent, Color.Black.copy(alpha = 0.75f)))).padding(start = 14.dp, end = 8.dp, top = 30.dp, bottom = 8.dp), verticalAlignment = Alignment.Bottom, horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            Column(Modifier.weight(1f).padding(bottom = 4.dp)) {
                Text(i.title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, color = Color.White, maxLines = 2, overflow = TextOverflow.Ellipsis)
                Text(i.artist, style = MaterialTheme.typography.bodySmall, color = Color.White.copy(alpha = 0.8f), maxLines = 1, overflow = TextOverflow.Ellipsis)
            }
            Box(Modifier.size(48.dp).clip(CircleShape).background(Color.Black.copy(alpha = 0.45f)).semantics { contentDescription = listen; selected = on }.clickable { Taste.press(context, i.id) }, contentAlignment = Alignment.Center) {
                if (on && Taste.loading) Loading(Modifier.size(26.dp)) else Glyph(if (on) R.drawable.ic_pause else R.drawable.ic_play, null, Modifier.size(20.dp), Color.White)
            }
        }
    }
}

/** Skip and Undo: round, and where the thumb rests. */
@Composable
private fun Round(label: String, said: String, on: Boolean, modifier: Modifier, press: () -> Unit) {
    val source = remember { MutableInteractionSource() }
    val p = LocalPalette.current
    Box(modifier.squeeze(source).graphicsLayer { alpha = if (on) 1f else 0.4f }.clip(CircleShape).background(p.raised).semantics { contentDescription = said }.clickable(source, LocalIndication.current, enabled = on, onClick = press), contentAlignment = Alignment.Center) {
        Text(label, style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = p.fg)
    }
}
