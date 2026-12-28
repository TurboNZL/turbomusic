package app.turbomusic.play

import android.content.ComponentName
import android.content.Context
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.core.content.ContextCompat
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.session.MediaController
import androidx.media3.session.SessionToken
import app.turbomusic.BuildConfig
import app.turbomusic.Prefs
import app.turbomusic.core.Core
import app.turbomusic.core.each
import app.turbomusic.core.json
import app.turbomusic.core.list
import app.turbomusic.core.text
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.SettableFuture
import java.util.concurrent.Executors
import org.json.JSONObject

/** The song that is on, as the player bar and the notification show it. */
data class Song(val id: String, val title: String, val artist: String, val album: String?, val cover: String?, val file: String)

/**
 * Where the queue (the core's) and the player (the service's) meet. The queue is changed in here one thing after another, and the player is stocked with what
 * comes next. The player moves on by itself, with the screen off and nobody looking, and only reports it. All of this is for the main thread.
 */
object Deck {
    private val main = Handler(Looper.getMainLooper())
    private val work = Executors.newSingleThreadExecutor()
    private lateinit var context: Context
    private var controller: ListenableFuture<MediaController>? = null

    var now by mutableStateOf<Song?>(null); private set
    var playing by mutableStateOf(false); private set
    /** it should play, and no sound has come yet */
    var loading by mutableStateOf(false); private set
    /** why nothing plays, once giving up */
    var trouble by mutableStateOf<String?>(null)
    /** set by the service while it lives */
    var player: Player? = null
        set(value) { field = value; look() }
    private var counted: String? = null
    private var lastLength = 0L

    val position: Long get() = player?.currentPosition ?: 0L
    val length: Long get() = player?.duration?.takeIf { it != C.TIME_UNSET } ?: 0L

    /** Connects to the service, which starts it, and shows the song that was on last. */
    fun open(context: Context) {
        this.context = context.applicationContext
        if (controller == null) connect { }
        remember()
    }
    /** The song that was on last, in the player bar. Before the library is here the core knows no song, so it is asked again then. */
    fun remember() { if (now == null) work.execute { val w = Core.get("window"); main.post { if (now == null) w?.let(::first) } } }
    private fun first(w: JSONObject) { now = w.list("items").optJSONObject(w.optInt("at"))?.let(::song) }

    private fun connect(then: () -> Unit) {
        if (player != null) { then(); return }
        val c = controller ?: MediaController.Builder(context, SessionToken(context, ComponentName(context, PlaybackService::class.java)))
            .setListener(object : MediaController.Listener { override fun onDisconnected(controller: MediaController) { this@Deck.controller = null } }).buildAsync().also { controller = it }
        c.addListener({ if (runCatching { c.get() }.isSuccess) then() else { controller = null; trouble = "The player could not be started" } }, ContextCompat.getMainExecutor(context))
    }

    // ---- what a person does

    /** Changes the queue. When another song is on after it, that one plays. */
    fun run(op: String, q: JSONObject = JSONObject(), then: (JSONObject) -> Unit = {}) = connect {
        val with = leaving(q)
        work.execute { val a = Core.get(op, with); main.post { if (a != null) { take(a); then(a) } } }
    }
    fun play(q: JSONObject) = run("play", q.apply { if (Prefs.replaces) put("replace", true) })
    fun toggle() { if (player?.playWhenReady == true && player?.playbackState != Player.STATE_ENDED) player?.pause() else resume() }
    fun resume() = connect {
        val p = player ?: return@connect
        when {
            p.mediaItemCount == 0 -> work.execute { val w = Core.get("window"); main.post { if (w != null && p.mediaItemCount == 0) load(w) } }
            else -> { if (p.playbackState == Player.STATE_ENDED) p.seekTo(0) else if (p.playbackState == Player.STATE_IDLE) p.prepare(); p.play() }
        }
    }
    fun next() = connect { if (player?.mediaItemCount == 0) stocked { it.seekToNext() } else player?.let { it.seekToNext(); it.play() } }
    fun previous() = connect { if (player?.mediaItemCount == 0) stocked { it.seekToPrevious() } else player?.let { it.seekToPrevious(); it.play() } }
    private fun stocked(then: (Player) -> Unit) = work.execute { val w = Core.get("window"); main.post { if (w != null) { load(w); player?.let(then) } } }
    fun seek(ms: Long) { player?.seekTo(ms) }

    // ---- between the two

    private fun leaving(q: JSONObject): JSONObject {
        val p = player ?: return q
        val id = p.currentMediaItem?.mediaId ?: return q
        return if (id == counted) q else q.put("left", id).put("heard", p.currentPosition / 1000.0).put("length", length / 1000.0)
    }
    /** For the car: what it asked for becomes the queue, and the songs to play come back. */
    fun ask(op: String, q: JSONObject): ListenableFuture<JSONObject> {
        val f = SettableFuture.create<JSONObject>()
        val with = leaving(q)
        work.execute { try { val a = Core.get(op, with); if (a != null) f.set(a) else f.setException(NoSuchElementException(op)) } catch (e: Throwable) { f.setException(e) } }
        return f
    }
    fun items(w: JSONObject): List<MediaItem> = w.list("items").each { item(song(it)) }

    private fun take(a: JSONObject) {
        val w = a.optJSONObject("window") ?: return
        if (a.optBoolean("start")) load(w) else stock(w)
    }
    private fun load(w: JSONObject) {
        val p = player ?: return
        val items = items(w)
        if (items.isEmpty()) return
        trouble = null
        p.setMediaItems(items, w.optInt("at"), (w.optDouble("from", 0.0) * 1000).toLong())
        p.prepare()
        p.play()
    }
    /** Puts what comes next behind the song that is on. What is right already stays, for the player may have begun to load it. */
    private fun stock(w: JSONObject) {
        val p = player ?: return
        val want = items(w)
        val at = w.optInt("at")
        // a later change is on its way when these are not the same song
        if (want.getOrNull(at)?.mediaId != p.currentMediaItem?.mediaId || p.mediaItemCount == 0) return
        val here = p.currentMediaItemIndex
        val after = want.drop(at + 1)
        val have = (here + 1 until p.mediaItemCount).map { p.getMediaItemAt(it).mediaId }
        val same = after.indices.takeWhile { after[it].mediaId == have.getOrNull(it) }.size
        if (have.size > same) p.removeMediaItems(here + 1 + same, p.mediaItemCount)
        if (after.size > same) p.addMediaItems(after.drop(same))
        val before = want.take(at)
        if (before.map { it.mediaId } != (0 until here).map { p.getMediaItemAt(it).mediaId }) {
            if (here > 0) p.removeMediaItems(0, here)
            if (before.isNotEmpty()) p.addMediaItems(0, before)
        }
    }

    private fun song(o: JSONObject) = Song(o.optString("id"), o.optString("title"), o.optString("artist"), o.text("album"), o.text("cover"), o.optString("file"))
    private fun item(s: Song): MediaItem = MediaItem.Builder().setMediaId(s.id).setUri(SoundSource.uri(s.file)).setCustomCacheKey(s.file).setTag(s)
        .setMediaMetadata(MediaMetadata.Builder().setTitle(s.title).setArtist(s.artist).setAlbumTitle(s.album).setIsPlayable(true).setIsBrowsable(false).setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC).setArtworkUri(ArtProvider.uri(s.cover)).build()).build()

    // ---- what the player reports

    val listener = object : Player.Listener {
        private var leftId: String? = null
        private var leftMs = 0L
        override fun onPositionDiscontinuity(old: Player.PositionInfo, new: Player.PositionInfo, reason: Int) { leftId = old.mediaItem?.mediaId; leftMs = old.positionMs }
        override fun onMediaItemTransition(item: MediaItem?, reason: Int) {
            val id = item?.mediaId
            if (id != null && (reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO || reason == Player.MEDIA_ITEM_TRANSITION_REASON_SEEK)) {
                val q = json("id" to id, "byItself" to (reason == Player.MEDIA_ITEM_TRANSITION_REASON_AUTO))
                leftId?.takeIf { it != id && it != counted }?.let { q.put("left", it).put("heard", leftMs / 1000.0).put("length", lastLength / 1000.0) }
                work.execute { val a = Core.get("moved", q); main.post { a?.let(::take) } }
            }
            leftId = null; counted = null; lastLength = length
            look()
        }
        override fun onPlaybackStateChanged(state: Int) {
            if (state == Player.STATE_READY) lastLength = length
            if (state == Player.STATE_ENDED) player?.currentMediaItem?.mediaId?.takeIf { it != counted }?.let {
                val q = leaving(JSONObject()); counted = it
                work.execute { Core.get("ended", q) }
                keep()
            }
            look()
        }
        override fun onIsPlayingChanged(on: Boolean) { if (on) { counted = null; trouble = null; main.removeCallbacks(tick); main.postDelayed(tick, 5000) } else keep(); look() }
        override fun onPlayWhenReadyChanged(on: Boolean, reason: Int) = look()
    }
    private val tick: Runnable = object : Runnable { override fun run() { if (player?.isPlaying == true) { keep(); main.postDelayed(this, 5000) } } }
    /** Writes down how far the song is, for the next start. */
    fun keep() {
        val p = player ?: return
        val q = json("id" to (p.currentMediaItem?.mediaId ?: return), "at" to p.currentPosition / 1000.0, "length" to length / 1000.0)
        work.execute { Core.get("at", q) }
    }
    private fun look() {
        val p = player
        (p?.currentMediaItem?.localConfiguration?.tag as? Song)?.let { now = it }
        playing = p != null && p.playWhenReady && p.playbackState != Player.STATE_ENDED && p.playbackState != Player.STATE_IDLE
        if (playing) Taste.stop()
        loading = playing && p?.playbackState == Player.STATE_BUFFERING
    }
}
