@file:OptIn(ExperimentalLayoutApi::class)

// The window: the search field along the top, the page, and the player and the places along the bottom.
package app.turbomusic.ui

import androidx.activity.compose.BackHandler
import androidx.compose.animation.*
import androidx.compose.animation.core.spring
import androidx.compose.foundation.*
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.runtime.saveable.rememberSaveableStateHolder
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.hapticfeedback.HapticFeedback
import androidx.compose.ui.hapticfeedback.HapticFeedbackType
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalHapticFeedback
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.res.painterResource
import androidx.compose.ui.semantics.clearAndSetSemantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import com.kyant.backdrop.backdrops.LayerBackdrop
import com.kyant.backdrop.backdrops.layerBackdrop
import com.kyant.backdrop.backdrops.rememberLayerBackdrop
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.delay
import kotlinx.coroutines.withContext
import org.json.JSONObject
import turbonzl.feedback.Feedback
import turbonzl.feedback.FeedbackToolbar
import turbonzl.kit.*
import turbonzl.kit.paint.LocalKitchen
import turbonzl.kit.paint.WornKey

private object Still : HapticFeedback { override fun performHapticFeedback(hapticFeedbackType: HapticFeedbackType) {} }

@Composable
fun App(store: Store) {
    val context = LocalContext.current
    val palettes = remember { readPalettes(context.assets.open("palettes.json").bufferedReader().use { it.readText() }) }
    val phone = LocalHapticFeedback.current
    KitTheme(Prefs.style, Prefs.palette, Prefs.follow, palettes) {
        val d = LocalDensity.current
        CompositionLocalProvider(LocalDensity provides Density(d.density * Prefs.size, d.fontScale), LocalHapticFeedback provides if (Prefs.haptics) phone else Still) {
            Box(Modifier.fillMaxSize().ticks().background(LocalPalette.current.bg)) {
                // kept while the switch is on, so marks stay from page to page
                val feedback = if (Prefs.feedback) remember { Feedback(context.applicationContext, "TurboMusic") } else null
                if (!store.status.paired) Pairing(store) else Shell(store, palettes)
                store.offered?.let { code ->
                    Ask({ store.offered = null }, "Pair this phone?", R.drawable.ic_link_2, confirm = { KButton("Pair", strong = true, enabled = !store.pairing) { store.pair(json("code" to code)) } }) {
                        Text(store.pairError ?: ("Only say yes if you made this code yourself." + if (store.status.paired) " It replaces the home this phone has now." else ""))
                    }
                }
                // last, so that it lies over everything. A page goes by its kind, never by what is on it.
                feedback?.let { FeedbackToolbar(it, if (store.full) "player" else if (store.queue) "queue" else store.here.place.kind, Prefs.feedbackRepo, Prefs.feedbackToken) { Prefs.feedback = false } }
            }
        }
    }
}

/** A light tick when something is pressed. A finger that scrolls presses nothing. */
@Composable
private fun Modifier.ticks(): Modifier {
    val feel by rememberUpdatedState(LocalHapticFeedback.current)
    return pointerInput(Unit) {
        awaitEachGesture {
            val down = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            while (true) {
                val c = awaitPointerEvent(PointerEventPass.Final).changes.firstOrNull { it.id == down.id } ?: break
                if ((c.position - down.position).getDistance() > viewConfiguration.touchSlop) break
                if (!c.pressed) { if (c.isConsumed && c.uptimeMillis - down.uptimeMillis < viewConfiguration.longPressTimeoutMillis) feel.performHapticFeedback(HapticFeedbackType.ContextClick); break }
            }
        }
    }
}

@Composable
private fun Shell(store: Store, palettes: List<Palette>) {
    val behind = rememberLayerBackdrop()
    val menus = remember { Menus() }
    val layers = remember { Layers() }
    val nowhere = remember { FocusRequester() }
    val density = LocalDensity.current
    val look = LocalLook.current
    // Groove, Jam, Play and Wired have their bar along the edge of the screen; Expressive joins the player and the bar at a seam
    val attached = !look.glass && !look.grouped
    var top by remember { mutableIntStateOf(0) }
    var bottom by remember { mutableIntStateOf(0) }
    val typing = WindowInsets.isImeVisible
    if (look.glass) LaunchedEffect(Unit) { GlassStage.open() }
    LaunchedEffect(store.status.here, store.status.reading) { if (store.status.here) Deck.remember() }
    val keyboard = LocalSoftwareKeyboardController.current
    // not every keyboard takes Back for itself: it goes first, and the words stay
    BackHandler(store.canBack || typing) { if (typing) { keyboard?.hide(); nowhere.requestFocus() } else store.back() }
    CompositionLocalProvider(LocalMenus provides menus, LocalLayers provides layers, LocalKitchen provides KITCHEN) { Box(Modifier.fillMaxSize()) {
        // clearing the focus would only give it to the first field on the screen: it goes here instead
        Box(Modifier.size(0.dp).focusRequester(nowhere).focusable())
        // what lies under a sheet, a question or the full-screen player cannot be reached, by a screen reader either
        val under = if (store.full || layers.all.any { !it.leaving }) Modifier.clearAndSetSemantics { } else Modifier
        Box(Modifier.fillMaxSize().then(under).layerBackdrop(behind).wash()) {
            val room = with(density) { PaddingValues(start = 14.dp, end = 14.dp, top = top.toDp() + 6.dp, bottom = bottom.toDp() + 12.dp) }
            val kept = rememberSaveableStateHolder()
            val e = store.here
            // a place slides in from the side it has in the dock, a page from the right; going back runs the other way
            AnimatedContent(e to e.results, Modifier.underClock(), label = "page", transitionSpec = {
                val (a, b) = initialState.first to targetState.first
                val right = if (a.tab != b.tab) dock().let { it.indexOf(b.tab) > it.indexOf(a.tab) } else b.depth > a.depth
                if (a === b) fadeIn(spring(stiffness = 1500f)) togetherWith fadeOut(spring(stiffness = 1500f))
                else (slideInHorizontally(spring(dampingRatio = 0.9f, stiffness = 500f)) { if (right) it / 5 else -it / 5 } + fadeIn()) togetherWith fadeOut(spring(stiffness = 1500f))
            }) { (entry, results) ->
                kept.SaveableStateProvider("${entry.tab} ${entry.depth} ${entry.place.key} $results") {
                    if (results) Results(store, entry, room) else when (entry.place.kind) {
                        "home" -> Home(store, room)
                        "rank" -> Rank(store, room)
                        "library" -> Library(store, entry, room)
                        "queue" -> QueuePage(store, room)
                        "settings" -> Settings(store, entry, palettes, room)
                        "album" -> AlbumPage(store, entry.place.id, room)
                        "artist" -> ArtistPage(store, entry.place.id, room)
                        "era" -> EraPage(store, entry.place.id, room)
                        "playlist" -> PlaylistPage(store, entry.place.id, room)
                        else -> SongsPage(store, entry.place, room)
                    }
                }
            }
        }
        // the page's ground runs on behind the clock; what scrolls fades out before it gets there
        val bg = LocalPalette.current.bg
        if (look.grouped) Box(Modifier.align(Alignment.BottomCenter).fillMaxWidth().height(with(density) { bottom.toDp() } + 18.dp).background(Brush.verticalGradient(0f to bg.copy(alpha = 0f), 0.22f to bg, 1f to bg)))
        Search(store, behind, nowhere, Modifier.align(Alignment.TopCenter).then(under).onSizeChanged { top = it.height })
        Column(Modifier.align(Alignment.BottomCenter).then(under).onSizeChanged { bottom = it.height }.imePadding().then(if (typing || attached) Modifier else Modifier.navigationBarsPadding()).then(if (attached) Modifier else Modifier.padding(start = if (look.grouped) 8.dp else 12.dp, end = if (look.grouped) 8.dp else 12.dp, bottom = 8.dp)), verticalArrangement = Arrangement.spacedBy(if (look.grouped) 2.dp else 8.dp)) {
            val message = store.notice ?: Deck.trouble
            LaunchedEffect(store.said, message) { if (message != null) { delay(4000); store.notice = null; Deck.trouble = null } }
            Box(Modifier.padding(horizontal = if (attached) 8.dp else 0.dp).padding(bottom = if (look.grouped) 6.dp else 0.dp)) { Notice(message, behind, "Undo", store.said?.undo) { store.notice = null; Deck.trouble = null } }
            // with the keyboard up, what you are looking for gets the room
            if (!typing) {
                Deck.now?.let { PlayerBar(store, it, behind) }
                // with no song there is no bar to hold the way in, and another device may have something to take over
                if (Deck.now == null && (Deck.devices?.optJSONArray("rows")?.length() ?: 0) > 0) WornKey(R.drawable.ic_cast, "Play on a device", Modifier.align(Alignment.End)) { store.casting = true }
                val places = dock()
                val feel = LocalHapticFeedback.current
                // a finger that rests on the dock chooses its pages. The glass had begun to follow it: the bar starts afresh, on the page that is open.
                var held by remember { mutableIntStateOf(0) }
                Box(Modifier.rested { feel.performHapticFeedback(HapticFeedbackType.LongPress); store.docking = true; held++ }) {
                    key(held) { Dock(places.map { p -> PAGES.first { it.id == p }.let { DockItem(it.icon.drawable, it.label) } }, places.indexOf(store.tab), behind) { n -> if (!store.docking) places.getOrNull(n)?.let(store::visit) } }
                }
            }
        }
        FullPlayer(store)
        store.info?.let { InfoSheet(store, it) }
        if (store.queue && !store.full) QueueSheet(store)
        if (store.timing) TimingSheet(store)
        if (store.casting) DevicesSheet(store)
        if (store.docking) DockSheet(store)
        LayerHost(layers, behind)
        MenuHost(menus, behind)
    } }
}

private class Offer(val label: String, val text: String, val chip: JSONObject?)

/** The search field, the filters in it as chips, and while somebody types what could come next. */
@Composable
private fun Search(store: Store, behind: LayerBackdrop, nowhere: FocusRequester, modifier: Modifier) {
    val e = store.here
    val keyboard = LocalSoftwareKeyboardController.current
    var focused by remember { mutableStateOf(false) }
    var offers by remember { mutableStateOf(emptyList<Offer>()) }
    LaunchedEffect(e) { if (focused) nowhere.requestFocus() }
    val list = if (e.place.kind == "library") e.place.id.ifEmpty { Prefs.libraryList } else null
    LaunchedEffect(e, e.words.text, focused, list) {
        offers = if (!focused || e.place.kind == "settings" || e.words.text.isBlank()) emptyList()
            else withContext(Dispatchers.IO) { Core.list("suggest", json("words" to e.words.text, "list" to list)) }?.each { Offer(it.optString("label"), it.optString("text"), it.optJSONObject("chip")) }.orEmpty()
    }
    fun take(o: Offer) { if (o.chip != null) e.chips.add(o.chip.optString("key") + ": " + o.label to o.chip); e.words = TextFieldValue(o.text, TextRange(o.text.length)) }
    Column(modifier.statusBarsPadding().padding(horizontal = 10.dp, vertical = 6.dp), verticalArrangement = Arrangement.spacedBy(6.dp)) {
        val hint = when (e.place.kind) { "settings" -> "Search the settings"; "library" -> "Search " + listName(list!!).lowercase(); else -> "Search your music" }
        SearchBar(e.words, { e.words = it; if (it.text.isBlank()) e.whole = null }, hint, "Clear the search", behind, onFocus = { focused = it }, onSearch = {
            // a filter that was typed out counts as picked
            offers.firstOrNull()?.takeIf { it.chip != null }?.let(::take)
            keyboard?.hide(); nowhere.requestFocus()
        }, onClear = { }, emblem = { Image(painterResource(R.drawable.ic_launcher_foreground), null, Modifier.requiredSize(52.dp)) }) { }
        if (e.chips.isNotEmpty() || offers.isNotEmpty()) Row(Modifier.horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            val l = LocalLook.current
            val shape = RoundedCornerShape(minOf(l.control, 18.dp))
            for (c in e.chips.toList()) Row(Modifier.bar(behind, shape).clickable(onClickLabel = "Remove this filter") { e.chips.remove(c) }.padding(start = 12.dp, end = 8.dp, top = 8.dp, bottom = 8.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                Text(c.first, style = MaterialTheme.typography.labelLarge, color = LocalPalette.current.accent)
                Glyph(R.drawable.ic_x, null, Modifier.size(14.dp), LocalPalette.current.muted)
            }
            for (o in offers) Box(Modifier.bar(behind, shape).clickable { take(o) }.padding(horizontal = 12.dp, vertical = 8.dp)) { Text(o.label, style = MaterialTheme.typography.labelLarge) }
        }
    }
}

/** Before there is a home: a code from the other app, or its address and token. */
@Composable
private fun Pairing(store: Store) {
    val p = LocalPalette.current
    var code by remember { mutableStateOf("") }
    var url by remember { mutableStateOf("") }
    var token by remember { mutableStateOf("") }
    var access by remember { mutableStateOf(false) }
    var id by remember { mutableStateOf("") }
    var secret by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize().wash().safeDrawingPadding().verticalScroll(rememberScrollState()).padding(20.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
        Text("TurboMusic", style = MaterialTheme.typography.headlineMedium)
        if (store.offered == null) store.pairError?.let { Text(it, color = p.bad) }
        if (store.pairing) Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { Loading(Modifier.size(32.dp)); Text("Connecting…") }
        val plain = KeyboardOptions(autoCorrectEnabled = false)
        Section("Pair with a code") {
            Small("In TurboMusic on your computer, open the settings and choose Pair a device. Paste the code here, or share it to this app.")
            KField(code, { code = it }, "Pairing code", single = false, keys = plain)
            KButton("Pair", Modifier.fillMaxWidth(), strong = true, enabled = code.isNotBlank() && !store.pairing) { store.pair(json("code" to code.trim())) }
        }
        Section("Or by address") {
            KField(url, { url = it }, "Address, such as http://192.168.1.10:47813", keys = KeyboardOptions(keyboardType = KeyboardType.Uri, autoCorrectEnabled = false))
            KField(token, { token = it }, "Access token", hide = PasswordVisualTransformation(), keys = KeyboardOptions(keyboardType = KeyboardType.Password))
            Toggle("Behind Cloudflare Access", access) { access = it }
            if (access) {
                KField(id, { id = it }, "Service token: Client ID", keys = plain)
                KField(secret, { secret = it }, "Service token: Client secret", hide = PasswordVisualTransformation(), keys = KeyboardOptions(keyboardType = KeyboardType.Password))
            }
            KButton("Connect", Modifier.fillMaxWidth(), strong = true, enabled = url.isNotBlank() && token.isNotBlank() && !store.pairing) {
                val at = url.trim().let { if ("://" in it) it else "http://$it" }
                store.pair(json("url" to at, "token" to token.trim(), "access" to if (access) listOf(id.trim(), secret.trim()) else null))
            }
        }
    }
}
