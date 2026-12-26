// Which pages are in the dock and in what order. Holding the dock opens it, and so does its line in the settings.
package app.turbomusic.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.gestures.drag
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.input.pointer.positionChange
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.semantics.CustomAccessibilityAction
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.semantics.customActions
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import androidx.compose.ui.zIndex
import app.turbomusic.Prefs
import app.turbomusic.R
import turbonzl.kit.*
import kotlin.math.roundToInt

/** Everything that can be in the dock: the library as one page, any list of it on its own, and the rest. */
val PAGES = listOf(
    "home" to DockItem(R.drawable.ic_house, "Home"), "library" to DockItem(R.drawable.ic_library, "Library"),
    "albums" to DockItem(R.drawable.ic_disc_3, "Albums"), "artists" to DockItem(R.drawable.ic_user, "Artists"), "songs" to DockItem(R.drawable.ic_music, "Songs"),
    "singles" to DockItem(R.drawable.ic_disc, "Singles"), "eras" to DockItem(R.drawable.ic_clock, "Eras"), "playlists" to DockItem(R.drawable.ic_list_music, "Playlists"),
    "settings" to DockItem(R.drawable.ic_settings, "Settings"),
)
/** More than this and the names no longer fit. */
const val MOST = 5
private fun music(page: String) = page == "library" || page in LISTS

/** The dock as it is set, without what is unknown. The settings and one way to the music are always in it. */
fun dock(set: String = Prefs.dock): List<String> {
    val v = set.split(' ').filter { s -> PAGES.any { it.first == s } }.distinct().toMutableList()
    if (v.none(::music)) v.add(minOf(1, v.size), "library")
    if ("settings" !in v) v.add("settings")
    while (v.size > MOST) v.removeAt(v.indexOfLast { it != "settings" && !(music(it) && v.count(::music) == 1) })
    return v
}

/** A finger that rests on it opens `then`; what lies below no longer gets that finger. `tapped`: a short press, and how far along it was (0 to 1). */
@Composable
fun Modifier.rested(tapped: (Float) -> Unit, then: () -> Unit): Modifier {
    val tap by rememberUpdatedState(tapped)
    val rest by rememberUpdatedState(then)
    return pointerInput(Unit) { awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val early = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
            while (true) {
                val c = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                if ((c.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                if (!c.pressed) { tap(down.position.x / size.width); break }
            }
            true
        }
        if (early != null) return@awaitEachGesture
        rest()
        do { val e = awaitPointerEvent(PointerEventPass.Initial); e.changes.forEach { it.consume() } } while (e.changes.any { it.pressed })
    } }
}

@Composable
fun DockSheet(store: Store) = Sheet({ store.docking = false }, "Dock") {
    val p = LocalPalette.current
    val feel = LocalHapticFeedback.current
    val high = 54.dp
    val step = with(LocalDensity.current) { high.toPx() }
    val on = dock()
    val all = on + PAGES.map { it.first }.filter { it !in on }
    val now by rememberUpdatedState(on)
    var held by remember { mutableStateOf<String?>(null) }
    var y by remember { mutableFloatStateOf(0f) }
    fun move(page: String, to: Int) { if (to in now.indices && now.indexOf(page) != to) { Prefs.dock = now.toMutableList().apply { remove(page); add(to, page) }.joinToString(" "); feel.performHapticFeedback(HapticFeedbackType.SegmentTick) } }
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
    Box(Modifier.fillMaxWidth().height(high * all.size)) {
        for ((id, page) in PAGES) key(id) {
            val at = all.indexOf(id)
            val chosen = at < on.size
            val fixed = id == "settings" || (chosen && music(id) && on.count(::music) == 1)
            val full = !chosen && on.size >= MOST
            val mine = held == id
            val rest = remember { Animatable(at * step) }
            LaunchedEffect(at, mine) { if (mine) return@LaunchedEffect; rest.animateTo(at * step, spring(dampingRatio = 0.75f, stiffness = 500f)) }
            val shape = RoundedCornerShape(minOf(LocalLook.current.card, 16.dp))
            Row(Modifier.zIndex(if (mine) 1f else 0f).graphicsLayer { translationY = if (mine) y else rest.value }.fillMaxWidth().height(high).clip(shape).then(if (mine) Modifier.background(p.raised, shape) else Modifier)
                .toggleable(chosen, enabled = !fixed && !full, role = Role.Checkbox) { yes -> Prefs.dock = (if (yes) on.toMutableList().apply { add(if (last() == "settings") size - 1 else size, id) } else on - id).joinToString(" ") }
                .then(if (!chosen) Modifier else Modifier.semantics { customActions = listOfNotNull(
                    if (at > 0) CustomAccessibilityAction("Move up") { move(id, at - 1); true } else null, if (at < on.lastIndex) CustomAccessibilityAction("Move down") { move(id, at + 1); true } else null) })
                .padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                val ink = if (chosen) p.fg else p.muted
                val dim = if (full) 0.45f else 1f
                Glyph(page.icon, null, Modifier.alpha(dim).size(22.dp), ink)
                Text(page.label, Modifier.alpha(dim).weight(1f), style = MaterialTheme.typography.bodyLarge, color = ink)
                if (chosen) {
                    Glyph(R.drawable.ic_check, null, Modifier.size(20.dp), if (fixed) p.muted else p.accent)
                    Box(Modifier.size(44.dp).pointerInput(id) { awaitEachGesture {
                        val down = awaitFirstDown(); down.consume()
                        y = now.indexOf(id) * step; held = id
                        try { drag(down.id) { c -> y = (y + c.positionChange().y).coerceIn(0f, now.lastIndex * step); c.consume(); move(id, (y / step).roundToInt()) } } finally { held = null }
                    } }, contentAlignment = Alignment.Center) { Glyph(R.drawable.ic_grip_vertical, "Move ${page.label}", Modifier.size(19.dp), p.muted) }
                }
            }
            // let go, it goes on from where the finger had it
            LaunchedEffect(mine) { if (mine) snapshotFlow { y }.collect { rest.snapTo(it) } }
        }
    }
    if (on.size >= MOST) Small("The dock has room for five. Take one out to put another in.")
    Spacer(Modifier.height(16.dp))
    }
}
