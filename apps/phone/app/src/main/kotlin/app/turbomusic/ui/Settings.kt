// The settings: a few groups to walk into, and a search that finds a setting wherever it is.
package app.turbomusic.ui

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import app.turbomusic.BuildConfig
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.CarHide
import kotlin.math.roundToInt
import org.json.JSONObject
import turbonzl.kit.*

private class Group(val id: String, val title: String, val icon: Int, val about: String)
private val GROUPS = listOf(
    Group("look", "Look", R.drawable.ic_palette, "Style, colours, size"),
    Group("playing", "Playing", R.drawable.ic_play, "The queue, lyrics, the car"),
    Group("sound", "Sound", R.drawable.ic_sliders_horizontal, "Crossfade, equaliser, bass"),
    Group("device", "On this device", R.drawable.ic_smartphone, "Songs kept here, quality, storage"),
    Group("home", "Your music's home", R.drawable.ic_server, "Where your library comes from"),
    Group("library", "Library", R.drawable.ic_library, "What lists show"),
    Group("about", "About", R.drawable.ic_info, "Version, loading times"),
)
/** One subject. `words`: what somebody might look for it by, besides its title. */
private class Topic(val group: String, val title: String, val words: String, val draw: @Composable ColumnScope.() -> Unit)

@Composable
fun Settings(store: Store, e: Entry, palettes: List<Palette>, room: PaddingValues) {
    val context = LocalContext.current
    val topics = remember(store, palettes) { topics(store, palettes, context) }
    val state = rememberScrollState()
    ToTop(store) { state.animateScrollTo(0) }
    val words = e.words.text.lowercase().split(' ').filter { it.isNotBlank() }
    Column(Modifier.fillMaxSize().verticalScroll(state).padding(room), verticalArrangement = Arrangement.spacedBy(12.dp)) {
        val group = GROUPS.firstOrNull { it.id == e.place.id }
        if (words.isNotEmpty()) {
            val found = topics.filter { t -> val all = (t.title + " " + t.words + " " + GROUPS.first { it.id == t.group }.title).lowercase(); words.all { it in all } }
            for (t in found) key(t.title) { Section(t.title) { t.draw(this) } }
            if (found.isEmpty()) Blank(R.drawable.ic_search, "No setting goes by that")
        } else if (group != null) {
            Title(group.title)
            for (t in topics) if (t.group == group.id) key(t.title) { Section(t.title) { t.draw(this) } }
        } else Column(Modifier.padding(top = 4.dp)) {
            for (g in GROUPS) Row(Modifier.fillMaxWidth().clip(RoundedCornerShape(minOf(LocalLook.current.card, 16.dp))).clickable { store.go(Place("settings", g.id)) }.padding(horizontal = 8.dp, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                Glyph(g.icon, null, Modifier.size(23.dp), LocalPalette.current.accent)
                Column(Modifier.weight(1f)) { Text(g.title, style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.Medium); Small(g.about) }
                Glyph(R.drawable.ic_chevron_right, null, Modifier.size(18.dp), LocalPalette.current.muted)
            }
        }
    }
}

/** How long one song blends into the next. A pair of songs with its own setting keeps that. */
@Composable
private fun Crossfade(store: Store) {
    var card by remember { mutableStateOf<JSONObject?>(null) }
    LaunchedEffect(Unit) { store.tell("crossfade", JSONObject()) { card = it } }
    val c = card ?: return
    var at by remember(c) { mutableStateOf(c.optDouble("seconds").toFloat()) }
    val most = c.optDouble("most").toFloat()
    Row {
        Text("Blend the songs", Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        Small(if (at == 0f) "Off" else if (at % 1f == 0f) "${at.toInt()} s" else "%.1f s".format(at))
    }
    fun seconds(v: Float) = (v * most * 2).roundToInt() / 2f
    Level(at / most, { at = seconds(it) }, { at = seconds(it); store.tell("crossfade", json("value" to at.toDouble())) { a -> card = a } }, Modifier.fillMaxWidth(), steps = (most * 2).toInt())
}

/** The card the computer app has: on or off, a preset, three sliders and, for who wants them, the ten bands. The core keeps and works out all of it. */
@Composable
private fun Equaliser(store: Store) {
    var card by remember { mutableStateOf<JSONObject?>(null) }
    var all by remember { mutableStateOf(false) }
    fun ask(vararg q: Pair<String, Any?>) = store.tell("equaliser", json(*q)) { card = it }
    LaunchedEffect(Unit) { ask() }
    val c = card ?: return
    Toggle("Shape the sound on this phone", c.optBoolean("on")) { ask("do" to "on", "value" to it) }
    if (!c.optBoolean("on")) return
    val presets = c.list("presets").each { it.optString("id") to it.optString("label") }
    val now = c.text("preset")
    Pick("Preset", presets, presets.firstOrNull { it.first == now } ?: ("" to "Your own"), { it.second }, { null }) { ask("do" to "preset", "id" to it.first) }
    val range = c.optDouble("range").toFloat()
    Slide("Bass boost", c.optDouble("bass").toFloat(), 0f, c.optDouble("bassMost").toFloat(), 1f) { ask("do" to "bass", "value" to it) }
    Slide("Softer highs", c.optDouble("soft").toFloat(), 0f, c.optDouble("softMost").toFloat(), 1f) { ask("do" to "soft", "value" to it) }
    Slide("Level", c.optDouble("level").toFloat(), -range, range, 1f) { ask("do" to "level", "value" to it) }
    KButton(if (all) "Hide the ten bands" else "All ten bands", Modifier.fillMaxWidth()) { all = !all }
    if (all) c.list("bands").each { it.optString("name") to it.optDouble("db").toFloat() }.forEachIndexed { i, b ->
        Slide(b.first, b.second, -range, range, 0.5f) { ask("do" to "band", "band" to i, "value" to it) }
    }
    if (c.optBoolean("changed")) KButton("Set everything flat", Modifier.fillMaxWidth()) { ask("do" to "flat") }
}

/** A named slider in dB. It takes effect when the finger lets go. */
@Composable
private fun Slide(name: String, value: Float, from: Float, to: Float, step: Float, done: (Float) -> Unit) {
    var v by remember(value) { mutableFloatStateOf((value - from) / (to - from)) }
    fun db(at: Float) = ((from + at * (to - from)) / step).roundToInt() * step
    Column {
        Row { Text(name, Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium); Small(db(v).let { (if (it > 0 && from < 0) "+" else "") + (if (step < 1) "%.1f".format(it) else it.roundToInt().toString()) + " dB" }) }
        Level(v, { v = it }, { v = it; if (db(it) != value) done(db(it)) }, Modifier.fillMaxWidth(), steps = ((to - from) / step).roundToInt())
    }
}

private fun size(bytes: Double) = if (bytes >= 1e9) "%.1f GB".format(bytes / 1e9) else "${(bytes / 1e6).roundToInt()} MB"
private val QUALITIES = listOf(0, 320, 256, 192, 128, 96, 64)
private val LIMITS = listOf(512, 1024, 2048, 4096, 8192, 16384, 32768, 65536)

private fun topics(store: Store, palettes: List<Palette>, context: Context): List<Topic> = listOf(
    Topic("look", "Style and colours", "theme dark light liquid glass expressive appearance palette") {
        AppearancePanel(Prefs.style, Prefs.palette, Prefs.follow, palettes, PreviewWords("Search your music", "Play", "Library", listOf("A song" to "Somebody", "Another song" to "Somebody else"), listOf("Play next", "Play last")), { Prefs.style = it }, { Prefs.palette = it }, { Prefs.follow = it })
    },
    Topic("look", "Size", "interface scale zoom text bigger smaller") {
        // it changes when the finger lets go, or the slider would move away from under it
        var v by remember { mutableFloatStateOf((Prefs.size - 0.75f) / 0.6f) }
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(12.dp)) {
            Level(v, { v = it }, { v = it; Prefs.size = ((0.75f + it * 0.6f) * 20).roundToInt() / 20f }, Modifier.weight(1f), steps = 12)
            Text("${((0.75f + v * 0.6f) * 20).roundToInt() * 5} %", Modifier.width(52.dp), style = MaterialTheme.typography.bodyMedium)
        }
    },
    Topic("look", "Dock", "pages order bottom bar tabs places navigation") { KButton("Choose its pages") { store.docking = true } },
    Topic("look", "Thumb", "rank one hand handed left right") { Choices(listOf("right", "left", "none"), Prefs.thumb, { when (it) { "left" -> "Rank leans to your left thumb"; "right" -> "Rank leans to your right thumb"; else -> "Rank stands in the middle" } }) { Prefs.thumb = it } },
    Topic("look", "Touch", "vibration haptics tick feedback") { Toggle("Vibrate when something is pressed", Prefs.haptics) { Prefs.haptics = it } },

    Topic("playing", "When another list is played", "queue replace set aside new list") { Choices(listOf(false, true), Prefs.replaces, { if (it) "It takes the place of the one before" else "The one before plays after it" }) { Prefs.replaces = it } },
    Topic("playing", "Playing from a search", "results one song all") { Choices(listOf(false, true), Prefs.searchAll, { if (it) "The other songs found follow" else "Only that song plays" }) { Prefs.searchAll = it } },
    Topic("playing", "Lyrics timing", "words early late offset sync correction") { Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { Timing() } },
    Topic("playing", "In the car", "android auto turbodroid hide player") {
        if (CarHide.available(context)) { Toggle("Leave the car's screen to TurboDroid Auto", Prefs.hideFromCar) { Prefs.hideFromCar = it }; Small("Android Auto then does not offer this player a second time. Your phone and Bluetooth are not touched by it.") }
        else Small("Your library shows up in Android Auto by itself. For apps from outside the Play Store, turn on Unknown sources in Android Auto's developer settings.")
    },

    Topic("sound", "Crossfade", "fade blend between songs gapless seconds") { Crossfade(store) },
    Topic("sound", "Equaliser", "sound bass treble highs level volume preset flat bands eq") { Equaliser(store) },

    Topic("device", "Songs on this phone", "offline keep download saved storage remove delete") {
        val o = answer("offline", JSONObject(), store.offlineTurn)?.it
        var sure by remember { mutableStateOf(false) }
        val songs = o?.optInt("songs") ?: 0
        val waiting = o?.optInt("waiting") ?: 0
        Text(if (songs == 0) "None yet. Hold a song, an album or a playlist to keep it here." else "$songs ${if (songs == 1) "song" else "songs"}, ${size(o?.optDouble("bytes") ?: 0.0)}", style = MaterialTheme.typography.bodyMedium)
        if (waiting > 0) Small("$waiting still to come")
        o?.text("trouble")?.let { Small(it, LocalPalette.current.bad) }
        if (songs > 0 || waiting > 0) KButton("Remove all of them", bad = true) { sure = true }
        if (sure) Confirm("Remove every song from this phone? They stay in your library.", "Remove", { sure = false }) { store.tell("drop", json("all" to true)) }
    },
    Topic("device", "Quality of kept songs", "bitrate kbps original smaller offline") {
        Pick("Keep them as", QUALITIES, Prefs.kbps, { if (it == 0) "The original" else "$it kbps" }, { null }) { Prefs.kbps = it; store.prefs() }
        Small("It counts for songs you keep from now on.")
    },
    Topic("device", "Playing kept songs", "local copy stream server") { Choices(listOf(true, false), Prefs.localFirst, { if (it) "Play the copy on this phone" else "Stream from home while there is a connection" }) { Prefs.localFirst = it } },
    Topic("device", "Storage limit", "space full make room") {
        Toggle("Keep below a limit", Prefs.limitOn) { Prefs.limitOn = it; store.prefs() }
        if (Prefs.limitOn) {
            Pick("At most", LIMITS, LIMITS.minBy { kotlin.math.abs(it - Prefs.limitMb) }, { if (it < 1024) "$it MB" else "${it / 1024} GB" }, { null }) { Prefs.limitMb = it; store.prefs() }
            Toggle("Make room by removing what was not played for longest", Prefs.makeRoom) { Prefs.makeRoom = it; store.prefs() }
        }
    },

    Topic("home", "Connection", "server sync address pair disconnect offline changes waiting") {
        val s = store.status
        val at = answer("server", JSONObject(), s.paired)?.it
        var sure by remember { mutableStateOf(false) }
        Text(at?.text("url").orEmpty(), style = MaterialTheme.typography.bodyMedium)
        if (at?.optJSONArray("access") != null) Small("With a Cloudflare Access service token")
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) { if (s.reading) Loading(Modifier.size(22.dp)); Small(s.text.ifEmpty { "Everything is here" }) }
        if (s.waiting > 0) Small(if (s.waiting == 1) "1 change waits to be sent" else "${s.waiting} changes wait to be sent")
        KButton("Sync now", Modifier.fillMaxWidth(), strong = true) { store.sync() }
        KButton("Read the whole library again", Modifier.fillMaxWidth()) { store.tell("sync", json("again" to true)) }
        KButton("Disconnect", Modifier.fillMaxWidth(), bad = true) { sure = true }
        if (sure) Confirm("Disconnect this phone? The songs kept on it are removed. Your library stays where it is.", "Disconnect", { sure = false }) { store.leave() }
    },

    Topic("library", "Answers given in this app", "rank votes take back undo reset which is better rollback") {
        var turn by remember { mutableIntStateOf(0) }
        val n = answer("answers", JSONObject(), turn)?.it?.optInt("count") ?: 0
        var sure by remember { mutableStateOf(false) }
        Text(when (n) { 0 -> "None. Ratings stand as if this app had never asked."; 1 -> "1 answer to \"Which one is better?\""; else -> "$n answers to \"Which one is better?\"" }, style = MaterialTheme.typography.bodyMedium)
        Small("Only what was answered in this installation. Thumbs, memories and what other devices or apps answered stay.")
        if (n > 0) KButton("Take all of them back", bad = true) { sure = true }
        if (sure) Confirm("Take back ${if (n == 1) "the 1 answer" else "all $n answers"} given in this app? The ratings are worked out again without them.", "Take back", { sure = false }) { store.takeBackAll { turn++ } }
    },
    Topic("library", "Lists", "bitrate kbps vault unreleased hidden") {
        Toggle("Show the bitrate of songs", Prefs.bitrates) { Prefs.bitrates = it }
        Toggle("Leave songs from the vault out of lists", Prefs.hideVault) { Prefs.hideVault = it; store.prefs() }
        Small("Songs and albums you hid yourself come back with Show what is hidden, in the order menu of each list.")
    },

    Topic("about", "TurboMusic", "version licence source code") {
        Text("Version ${BuildConfig.VERSION_NAME}, a test beside the app you have", style = MaterialTheme.typography.bodyMedium)
        Small("Free for anything that is not commercial (PolyForm Noncommercial). Icons by Lucide (ISC), glass by Kyant (Apache 2.0), typefaces Geist and Albert Sans (OFL).")
        KButton("Source code") { runCatching { context.startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://github.com/TurboNZL/turbomusic"))) } }
    },
    Topic("about", "Feedback toolbar", "draw pin note report bug send github repository token") {
        Toggle("Feedback toolbar", Prefs.feedback) { Prefs.feedback = it }
        Small("Draw on the app and send it to a private repository of yours")
        if (Prefs.feedback) {
            var repo by remember { mutableStateOf(Prefs.feedbackRepo) }
            var token by remember { mutableStateOf("") }
            KField(repo, { repo = it }, "Repository")
            KButton("Save the repository", enabled = repo.isNotBlank() && repo.trim() != Prefs.feedbackRepo) { Prefs.feedbackRepo = repo.trim(); store.notice = "Saved" }
            KField(token, { token = it }, if (Prefs.feedbackToken.isEmpty()) "GitHub token" else "A token is kept", hide = PasswordVisualTransformation(), keys = KeyboardOptions(keyboardType = KeyboardType.Password))
            KButton("Save the token", enabled = token.isNotBlank()) { Prefs.feedbackToken = token.trim(); token = ""; store.notice = "Saved" }
            if (Prefs.feedbackToken.isNotEmpty()) KButton("Forget the token") { Prefs.feedbackToken = "" }
        }
    },
    Topic("about", "Loading times", "slow speed diagnosis report") {
        val lines = answer("times", JSONObject(), store.status)?.it?.list("lines")?.texts().orEmpty()
        for (l in lines) Small(l)
        KButton("Copy") { context.getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Loading times", lines.joinToString("\n"))); store.notice = "Copied" }
    },
)
