// Which pages are in the dock and in what order. Holding the dock opens it, and so does its line in the settings.
package app.turbomusic.ui

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.spring
import androidx.compose.foundation.background
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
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
import app.turbomusic.core.*
import turbonzl.kit.*
import kotlin.math.roundToInt

/** A page that can be in the dock. Which there are, their names and the rules of the dock are the core's (native/client, places.rs). */
class DockPlace(val id: String, val label: String, val icon: Icon, val list: Boolean)
val PAGES: List<DockPlace> by lazy { Core.list("places")!!.each { DockPlace(it.optString("id"), it.optString("label"), Icon.valueOf(it.optString("icon")), it.optBoolean("list")) } }
/** the lists of the library, in the order of its row */
val LISTS: List<String> by lazy { PAGES.filter { it.list }.map { it.id } }
fun listName(l: String) = PAGES.first { it.id == l }.label

private val known = HashMap<String, List<String>>()
private fun asked(set: String, vararg more: Pair<String, Any?>) = Core.list("dock", json("set" to set.split(' '), *more))!!.texts()
/** The dock as it is set. */
fun dock(set: String = Prefs.dock): List<String> = known.getOrPut(set) { asked(set) }

/** A finger that rests on it opens `then`; what lies below no longer gets that finger. */
@Composable
fun Modifier.rested(then: () -> Unit): Modifier {
    val rest by rememberUpdatedState(then)
    return pointerInput(Unit) { awaitEachGesture {
        val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
        val early = withTimeoutOrNull(viewConfiguration.longPressTimeoutMillis) {
            while (true) {
                val c = awaitPointerEvent(PointerEventPass.Initial).changes.firstOrNull { it.id == down.id } ?: break
                if ((c.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                if (!c.pressed) break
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
    val set = Prefs.dock
    val all = remember(set) { Core.list("dock.choices", json("set" to set.split(' ')))!!.each { it } }
    val on = all.count { it.optBoolean("on") }
    var held by remember { mutableStateOf<String?>(null) }
    var y by remember { mutableFloatStateOf(0f) }
    fun move(page: String, to: Int) { val now = dock(); if (to in now.indices && now.indexOf(page) != to) { Prefs.dock = asked(Prefs.dock, "do" to "shift", "id" to page, "to" to to).joinToString(" "); feel.performHapticFeedback(HapticFeedbackType.SegmentTick) } }
    Column(Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState())) {
    val list = remember { Grips() }
    Box(Modifier.fillMaxWidth().height(high * all.size).grips(list)) {
        for (page in PAGES.filter { p -> all.any { it.optString("id") == p.id } }) key(page.id) {
            val id = page.id
            val at = all.indexOfFirst { it.optString("id") == id }
            val (chosen, fixed, full) = listOf("on", "fixed", "full").map { all[at].optBoolean(it) }
            val mine = held == id
            val rest = remember { Animatable(at * step) }
            LaunchedEffect(at, mine) { if (mine) return@LaunchedEffect; rest.animateTo(at * step, spring(dampingRatio = 0.75f, stiffness = 500f)) }
            val shape = RoundedCornerShape(minOf(LocalLook.current.card, 16.dp))
            Row(Modifier.zIndex(if (mine) 1f else 0f).graphicsLayer { translationY = if (mine) y else rest.value }.fillMaxWidth().height(high).clip(shape).then(if (mine) Modifier.background(p.raised, shape) else Modifier)
                .toggleable(chosen, enabled = !fixed && !full, role = Role.Checkbox) { Prefs.dock = asked(Prefs.dock, "do" to "flip", "id" to id).joinToString(" ") }
                .then(if (!chosen) Modifier else Modifier.semantics { customActions = listOfNotNull(
                    if (at > 0) CustomAccessibilityAction("Move up") { move(id, at - 1); true } else null, if (at < on - 1) CustomAccessibilityAction("Move down") { move(id, at + 1); true } else null) })
                .padding(start = 10.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(14.dp)) {
                val ink = if (chosen) p.fg else p.muted
                val dim = if (full) 0.45f else 1f
                Glyph(page.icon.drawable, null, Modifier.alpha(dim).size(22.dp), ink)
                Text(page.label, Modifier.alpha(dim).weight(1f), style = MaterialTheme.typography.bodyLarge, color = ink)
                if (chosen) {
                    Glyph(R.drawable.ic_check, null, Modifier.size(20.dp), if (fixed) p.muted else p.accent)
                    Box(Modifier.size(44.dp).grip(list, id) {
                        val from = dock().indexOf(id) * step
                        y = from; held = id
                        Hand({ gone -> y = (from + gone).coerceIn(0f, dock().lastIndex * step); move(id, (y / step).roundToInt()) }) { held = null }
                    }, contentAlignment = Alignment.Center) { Glyph(R.drawable.ic_grip_vertical, "Move ${page.label}", Modifier.size(19.dp), p.muted) }
                }
            }
            // let go, it goes on from where the finger had it
            LaunchedEffect(mine) { if (mine) snapshotFlow { y }.collect { rest.snapTo(it) } }
        }
    }
    if (all.any { it.optBoolean("full") }) Small("The dock has room for five. Take one out to put another in.")
    Spacer(Modifier.height(16.dp))
    }
}
