package app.turbomusic.core

import android.content.Context
import android.util.Log
import app.turbomusic.BuildConfig
import kotlinx.coroutines.channels.BufferOverflow
import kotlinx.coroutines.flow.MutableSharedFlow
import org.json.JSONArray
import org.json.JSONObject

/**
 * The app's memory and its rules, written in Rust (native/phone): the library, the queue, what each page shows, lyrics, songs kept here and the history.
 * One question in, one answer out. Every question may touch the disk, and a few the network, so none belongs on the main thread.
 */
object Core {
    /** what is new: "library", "status", "offline", "lyrics" or "queue" */
    val news = MutableSharedFlow<String>(extraBufferCapacity = 64, onBufferOverflow = BufferOverflow.DROP_OLDEST)

    fun start(context: Context) {
        System.loadLibrary("turbomusic_phone")
        if (!open(context.filesDir.path, context.cacheDir.path, BuildConfig.VERSION_NAME)) Log.e("TurboMusic", "The core did not open")
    }

    @JvmStatic private external fun open(dir: String, cache: String, version: String): Boolean
    @JvmStatic private external fun ask(op: String, q: String): String
    /** the equaliser over a piece of 16-bit sound, in place: [len] bytes of a direct [buffer] */
    @JvmStatic external fun shape(buffer: java.nio.ByteBuffer, len: Int, channels: Int, rate: Int, stream: Int)
    /** the core calls this, from any thread */
    @JvmStatic fun news(text: String) { news.tryEmit(JSONObject(text).optString("t")) }

    private fun raw(op: String, q: JSONObject): String = ask(op, q.toString()).also { if (it.startsWith("{\"error\"") && op != "pair") Log.w("TurboMusic", "$op: $it") }
    /** null: there is no such thing */
    fun get(op: String, q: JSONObject = JSONObject()): JSONObject? = raw(op, q).let { if (it.startsWith("{") && !it.startsWith("{\"error\":\"$op broke")) JSONObject(it) else null }
    fun list(op: String, q: JSONObject = JSONObject()): JSONArray? = raw(op, q).let { if (it.startsWith("[")) JSONArray(it) else null }
}

fun json(vararg all: Pair<String, Any?>) = JSONObject().apply { for ((k, v) in all) if (v != null) put(k, if (v is Collection<*>) JSONArray(v) else v) }
fun JSONObject.text(k: String): String? = if (isNull(k)) null else optString(k).ifEmpty { null }
fun JSONObject.list(k: String): JSONArray = optJSONArray(k) ?: JSONArray()
fun <T> JSONArray.each(f: (JSONObject) -> T): List<T> = List(length()) { f(optJSONObject(it) ?: JSONObject()) }
fun JSONArray.texts(): List<String> = List(length()) { optString(it) }
