package app.turbomusic.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Slider
import androidx.compose.material3.Text
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import app.turbomusic.R
import app.turbomusic.core.*
import app.turbomusic.play.Deck
import org.json.JSONObject
import turbonzl.kit.*

/** "Play on a device": the other devices and what can be done with each. What is in it, and its words, are the core's (`connect::devices`). */
@Composable
fun DevicesSheet(store: Store) {
    val d = Deck.devices
    LaunchedEffect(Unit) { Deck.hearOthers() }
    val muted = LocalPalette.current.muted
    Sheet({ store.casting = false }, d?.optString("title") ?: "Play on a device") {
        Column(Modifier.fillMaxWidth().weight(1f, fill = false).verticalScroll(rememberScrollState()).padding(bottom = 18.dp), verticalArrangement = Arrangement.spacedBy(14.dp)) {
            if (d == null) Text("Looking for your other devices…", style = MaterialTheme.typography.bodyMedium, color = muted) else {
                d.text("from")?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = muted) }
                d.optJSONObject("pause")?.let { Keys(listOf(it)) }
                Keys(d.list("here").each { it })
                Deck.thereVolume?.let { ThereVolume(it) }
                d.list("rows").each { it }.forEach { row ->
                    Column(Modifier.fillMaxWidth(), verticalArrangement = Arrangement.spacedBy(6.dp)) {
                        Text(row.optString("name"), style = MaterialTheme.typography.bodyLarge, fontWeight = FontWeight.SemiBold)
                        row.text("line")?.let { Text(it, style = MaterialTheme.typography.bodySmall, color = muted) }
                        Keys(row.list("keys").each { it })
                    }
                }
                d.text("empty")?.let { Text(it, style = MaterialTheme.typography.bodyMedium, color = muted) }
            }
        }
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun Keys(keys: List<JSONObject>) {
    if (keys.isEmpty()) return
    FlowRow(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp), verticalArrangement = Arrangement.spacedBy(8.dp)) {
        keys.forEach { key ->
            val act = key.optJSONObject("act") ?: return@forEach
            KButton(key.optString("label"), strong = key.optBoolean("on"), enabled = key.optBoolean("enabled", true), icon = key.text("icon")?.let { Icon.valueOf(it).drawable }) {
                Deck.press(act.optString("act"), act.optJSONObject("of")?.optString("device").orEmpty())
            }
        }
    }
}

/** The controlled device's own loudness. */
@Composable
private fun ThereVolume(volume: Float) {
    var held by remember { mutableStateOf<Float?>(null) }
    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        Glyph(R.drawable.ic_volume_2, "Volume there", Modifier.size(20.dp))
        Slider(held ?: volume, { held = it }, Modifier.weight(1f), onValueChangeFinished = { held?.let(Deck::volumeThere); held = null })
    }
}
