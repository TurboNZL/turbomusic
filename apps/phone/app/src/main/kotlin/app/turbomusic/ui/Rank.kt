package app.turbomusic.ui

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.fadeIn
import androidx.compose.animation.fadeOut
import androidx.compose.animation.togetherWith
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.spring
import androidx.compose.foundation.gestures.detectDragGestures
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
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.zIndex
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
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

/** Two songs, one swipe for the better one. What is asked is the core's; this lays it on the sweep of a thumb. */
@Composable
fun Rank(store: Store, room: PaddingValues) {
    val a = answer("rank", JSONObject(), Triple(store.turn, Deck.now?.id, store.askTurn))?.it
    val all = remember(a) { a?.list("sections")?.each(::section).orEmpty() }
    val s = all.firstOrNull() ?: return
    /** what was answered just now */
    val said = all.getOrNull(1)?.rows.orEmpty()
    val context = LocalContext.current
    if (s.picks.isEmpty()) return Box(Modifier.fillMaxSize().padding(room)) { Blank((s.icon ?: Icon.Disc3).drawable, s.title) }
    DisposableEffect(Unit) { onDispose { Taste.ready(context, emptyList()) } }
    // both are on their way before either is pressed
    LaunchedEffect(s.rows.map(Item::id)) { Taste.ready(context, s.rows.map(Item::id)) }
    LaunchedEffect(store.full) { if (store.full) Taste.stop() }
    val votes = s.picks.filter { !it.of.isNull("winner") }
    val skip = s.picks.firstOrNull { it.of.isNull("winner") }
    val thumb = Prefs.thumb
    Column(Modifier.fillMaxSize().padding(room)) {
        Title(s.title, Modifier.fillMaxWidth())
        Text("Swipe the better one away. A press plays it.", Modifier.padding(horizontal = 6.dp), style = MaterialTheme.typography.bodySmall, color = LocalPalette.current.muted)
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
            // the room above the cards shows the last answers, as many as fit
            val fit = if (none) 0 else ((maxHeight.value - 385f * k) / 64f).toInt().coerceIn(0, 3)
            Column(Modifier.align(Alignment.TopStart).fillMaxWidth().padding(horizontal = 6.dp)) {
                for (i in said.take(fit)) ListRow(store, i)
            }
            // the next two come in where these were
            AnimatedContent(s.rows, Modifier.fillMaxSize(), transitionSpec = { fadeIn(tween(220)) togetherWith fadeOut(tween(160)) }, contentKey = { it.map(Item::id) }, label = "rank") { two ->
                Box(Modifier.fillMaxSize()) {
                    for ((n, i) in two.withIndex()) {
                        val c = cards[n]
                        val b = votes.getOrNull(n) ?: continue
                        Card(store, i, "${s.label} ${i.title}", b, (c.wide * k).dp, Modifier.at(c.x, c.up, c.wide).graphicsLayer { rotationZ = c.turn * lean }) { Taste.stop(); store.vote(b.of, null) }
                    }
                }
            }
            val (skipAt, undoAt) = when (thumb) { "none" -> At(266f, 8f, 64f, 0f) to At(10f, 8f, 64f, 0f); else -> At(234f, 37f, 64f, 0f) to At(272f, 123f, 48f, 0f) }
            skip?.let { b -> Round(b.label, b.said, true, Modifier.at(skipAt.x, skipAt.up, skipAt.wide)) { Taste.stop(); if (b.deed == Deed.Another) store.tell("another") } }
            Round("Undo", "Take back the last answer", store.votes > 0, Modifier.at(undoAt.x, undoAt.up, undoAt.wide)) { store.takeBack() }
        }
    }
}

/** A cover to press to hear it, as on Home. Dragged far enough, whichever way, it is the answer; let go sooner and it comes back. */
@Composable
private fun Card(store: Store, i: Item, listen: String, pick: Pressed, wide: Dp, modifier: Modifier, choose: () -> Unit) {
    val context = LocalContext.current
    val source = remember { MutableInteractionSource() }
    val round = RoundedCornerShape(minOf(LocalLook.current.card, 26.dp))
    val on = Taste.on == i.id
    val scope = rememberCoroutineScope()
    val moved = remember { Animatable(Offset.Zero, Offset.VectorConverter) }
    var held by remember { mutableStateOf(false) }
    val far = with(LocalDensity.current) { (wide * 0.4f).toPx() }
    val enough by rememberUpdatedState(choose)
    fun share() = (moved.value.getDistance() / far).coerceIn(0f, 1f)
    val drag = Modifier.pointerInput(i.id, far) {
        var to = Offset.Zero
        fun home() { held = false; scope.launch { moved.animateTo(Offset.Zero, spring(dampingRatio = 0.7f, stiffness = 500f)) } }
        detectDragGestures(onDragStart = { held = true; to = moved.value }, onDragCancel = { home() }, onDragEnd = {
            if (to.getDistance() < far) home() else scope.launch {
                moved.animateTo(to * 2.5f, tween(160)); enough()
                // still here: the answer did not change the question
                delay(700); home()
            }
        }) { change, by -> change.consume(); to += by; val now = to; scope.launch { moved.snapTo(now) } }
    }
    Box(modifier.zIndex(if (held) 1f else 0f).then(drag).graphicsLayer { translationX = moved.value.x; translationY = moved.value.y }.semantics { customActions = listOf(CustomAccessibilityAction(pick.said) { choose(); true }) }.squeeze(source).clip(round).semantics { contentDescription = listen; selected = on }.handy({ menuOf(store, i) }, i.title, source) { Taste.press(context, i.id) }) {
        Cover(i, wide, round = 0.dp)
        Column(Modifier.fillMaxWidth().background(Brush.verticalGradient(listOf(Color.Black.copy(alpha = 0.75f), Color.Transparent))).padding(start = 14.dp, end = 14.dp, top = 10.dp, bottom = 26.dp)) {
            Text(i.title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold, color = Color.White, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(i.artist, style = MaterialTheme.typography.bodySmall, color = Color.White.copy(alpha = 0.8f), maxLines = 1, overflow = TextOverflow.Ellipsis)
        }
        Box(Modifier.align(Alignment.Center)) { Heard(on) }
        // what letting go now would say
        Text(pick.label, Modifier.align(Alignment.BottomCenter).padding(12.dp).graphicsLayer { alpha = share() }.clip(CircleShape).background(LocalPalette.current.accent).padding(horizontal = 16.dp, vertical = 8.dp), style = MaterialTheme.typography.labelLarge, fontWeight = FontWeight.SemiBold, color = LocalPalette.current.accentInk)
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
