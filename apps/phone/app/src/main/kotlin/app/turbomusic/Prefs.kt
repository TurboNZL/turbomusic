package app.turbomusic

import android.content.Context
import android.content.SharedPreferences
import androidx.compose.runtime.mutableStateOf
import app.turbomusic.core.Core
import app.turbomusic.core.json
import kotlin.properties.ReadWriteProperty
import kotlin.reflect.KProperty

/** What is chosen on this phone. A screen that reads one of these draws itself again when it changes. */
object Prefs {
    private lateinit var p: SharedPreferences
    fun open(context: Context) { p = context.getSharedPreferences("settings", Context.MODE_PRIVATE) }

    private class Kept<T>(private val read: (String) -> T, private val write: SharedPreferences.Editor.(String, T) -> Unit) : ReadWriteProperty<Any?, T> {
        private val now by lazy { mutableStateOf<T?>(null) }
        override fun getValue(thisRef: Any?, property: KProperty<*>): T = now.value ?: read(property.name)
        override fun setValue(thisRef: Any?, property: KProperty<*>, value: T) { now.value = value; p.edit().apply { write(property.name, value) }.apply() }
    }
    private fun on(other: Boolean) = Kept({ p.getBoolean(it, other) }, { k, v -> putBoolean(k, v) })
    private fun text(other: String) = Kept({ p.getString(it, other) ?: other }, { k, v -> putString(k, v) })
    private fun number(other: Int) = Kept({ p.getInt(it, other) }, { k, v -> putInt(k, v) })
    private fun part(other: Float) = Kept({ p.getFloat(it, other) }, { k, v -> putFloat(k, v) })

    var style by text("liquid")
    var palette by text("purple")
    var follow by on(true)
    /** how large everything is drawn */
    var size by part(1f)
    var haptics by on(true)

    /** a new list takes the place of the waiting one, instead of setting it aside */
    var replaces by on(false)
    /** a song picked in a search brings the other results with it */
    var searchAll by on(false)
    var bitrates by on(true)
    /** seconds the lyrics come earlier than the server says */
    var lyricsEarly by part(0f)
    /** Off unless asked for: a refused browse root left an empty player in the car. */
    var hideFromCar by on(false)

    var kbps by number(0)
    /** play the copy on this phone, not the server's, when there is one */
    var localFirst by on(true)
    var limitOn by on(false)
    var limitMb by number(2048)
    var makeRoom by on(false)
    var hideVault by on(true)

    /** the pages in the dock, in order (see `DockPages.kt`) */
    var dock by text("home library rank settings")
    /** which thumb the Rank page is laid out for: "right", "left" or "none" */
    var thumb by text("right")
    /** The feedback toolbar: its switch, where it sends, and the key to there. The app's own storage, which no backup copies. */
    var feedback by on(false)
    var feedbackRepo by text("TurboNZL/turbofeedback")
    var feedbackToken by text("")
    var libraryList by text("albums")
    /** how a list of the library is shown: `sort`, `desc`, `covers`, `hidden` */
    fun shown(list: String, key: String, other: String): String = p.getString("list.$list.$key", other) ?: other
    fun show(list: String, key: String, value: String) = p.edit().putString("list.$list.$key", value).apply()

    /** The core has to know some of these. */
    fun tell() { Core.get("settings", json("kbps" to kbps, "limitMb" to if (limitOn) limitMb else 0, "makeRoom" to makeRoom, "hideVault" to hideVault)) }
}
