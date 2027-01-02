package app.turbomusic.play

import android.content.ComponentName
import android.content.Context
import android.media.AudioManager
import android.os.Build
import android.os.SystemClock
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

/** The device this one controls: what it plays, and where it was `at` a moment of this phone's clock. */
private data class Remote(val line: String, val song: Song?, val playing: Boolean, val position: Long, val duration: Long, val volume: Float, val at: Long)

/**
 * Where the queue (the core's) and the player (the service's) meet. The queue is changed in here one thing after another, and the player is stocked with what
 * comes next. The player moves on by itself, with the screen off and nobody looking, and only reports it. All of this is for the main thread.
 */
object Deck {
    private val main = Handler(Looper.getMainLooper())
    private val work = Executors.newSingleThreadExecutor()
    private lateinit var context: Context
    private var controller: ListenableFuture<MediaController>? = null

    /** while another device is controlled, everything shown and pressed is about it */
    private var there by mutableStateOf<Remote?>(null)
    private var here by mutableStateOf<Song?>(null)
    private var hereOn by mutableStateOf(false)
    private var hereLoading by mutableStateOf(false)
    val now: Song? get() = there.let { if (it != null) it.song else here }
    val playing: Boolean get() = there?.playing ?: hereOn
    /** it should play, and no sound has come yet */
    val loading: Boolean get() = there == null && hereLoading
    /** "Playing on X" */
    val elsewhere: String? get() = there?.line
    val thereVolume: Float? get() = there?.volume
    /** "Play on a device", as the core has it */
    var devices by mutableStateOf<JSONObject?>(null); private set
    /** why nothing plays, once giving up */
    var trouble by mutableStateOf<String?>(null)
    /** set by the service while it lives */
    var player: Player? = null
        set(value) { field = value; look() }
    private var counted: String? = null
    private var lastLength = 0L

    val position: Long get() = there?.let { if (it.playing) (it.position + SystemClock.elapsedRealtime() - it.at).coerceAtMost(it.duration) else it.position } ?: herePosition
    val length: Long get() = there?.duration ?: hereLength
    private val herePosition: Long get() = player?.currentPosition ?: 0L
    private val hereLength: Long get() = player?.duration?.takeIf { it != C.TIME_UNSET } ?: 0L

    /** The service starts without the app, for a car. */
    fun hold(context: Context) { this.context = context.applicationContext }
    /** Connects to the service, which starts it, and shows the song that was on last. */
    fun open(context: Context) {
        this.context = context.applicationContext
        if (controller == null) connect { }
        remember()
    }
    /** The song that was on last, in the player bar. Before the library is here the core knows no song, so it is asked again then. */
    fun remember() { if (here == null) work.execute { val w = Core.get("window"); main.post { if (here == null) w?.let(::first) } } }
    private fun first(w: JSONObject) { here = w.list("items").optJSONObject(w.optInt("at"))?.let(::song) }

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
    fun toggle() { if (there != null) tell("toggle") else toggleHere() }
    private fun toggleHere() { if (player?.playWhenReady == true && player?.playbackState != Player.STATE_ENDED) player?.pause() else resumeHere() }
    fun resume() { if (there == null) resumeHere() else if (there?.playing == false) tell("toggle") }
    private fun resumeHere() = connect {
        val p = player ?: return@connect
        when {
            p.mediaItemCount == 0 -> work.execute { val w = Core.get("window"); main.post { if (w != null && p.mediaItemCount == 0) load(w) } }
            else -> { if (p.playbackState == Player.STATE_ENDED) p.seekTo(0) else if (p.playbackState == Player.STATE_IDLE) p.prepare(); p.play() }
        }
    }
    fun next() { if (there != null) tell("next") else nextHere() }
    fun previous() { if (there != null) tell("prev") else previousHere() }
    private fun nextHere() = connect { if (player?.mediaItemCount == 0) stocked { it.seekToNext() } else player?.let { it.seekToNext(); it.play() } }
    private fun previousHere() = connect { if (player?.mediaItemCount == 0) stocked { it.seekToPrevious() } else player?.let { it.seekToPrevious(); it.play() } }
    private fun stocked(then: (Player) -> Unit) = work.execute { val w = Core.get("window"); main.post { if (w != null) { load(w); player?.let(then) } } }
    fun seek(ms: Long) { if (there != null) tell("seek", ms / 1000.0) else player?.seekTo(ms) }
    fun volumeThere(v: Float) = tell("volume", v.toDouble())

    // ---- play on a device

    private var visible = false
    private var lastPlayed = 0L
    private var asking = false
    /** The app is in sight or it is not. The other devices are listened to while it is, while something plays, and for ten minutes after. */
    fun seen(on: Boolean) { visible = on; if (on) listen() }
    private fun listen() { main.removeCallbacks(beat); main.post(beat) }
    private val beat: Runnable = object : Runnable {
        override fun run() {
            if (player?.isPlaying == true) lastPlayed = SystemClock.elapsedRealtime()
            if (!visible && SystemClock.elapsedRealtime() - lastPlayed > 600_000) { work.execute { Core.get("devices.off") }; there = null; devices = null; return }
            hearOthers()
            main.postDelayed(this, 1000)
        }
    }
    /** What this device plays, as the others are told. */
    private fun mine(q: JSONObject = JSONObject()): JSONObject {
        val p = player
        return q.put("name", Build.MODEL).put("playing", p != null && p.playWhenReady && p.playbackState != Player.STATE_ENDED && p.playbackState != Player.STATE_IDLE)
            .put("loaded", (p?.mediaItemCount ?: 0) > 0).put("at", herePosition / 1000.0).put("length", hereLength / 1000.0).put("volume", volume().toDouble())
    }
    fun hearOthers() {
        if (asking) return
        asking = true
        val q = mine()
        work.execute { val a = Core.get("devices", q); main.post { asking = false; if (a != null) heard(a) } }
    }
    private fun heard(a: JSONObject) {
        val sheet = a.optJSONObject("sheet")
        if (sheet?.toString() != devices?.toString()) devices = sheet
        val r = a.optJSONObject("remote")
        there = r?.let { Remote(it.optString("line"), it.optJSONObject("song")?.let(::song), it.optBoolean("playing"), (it.optDouble("position", 0.0) * 1000).toLong(), (it.optDouble("duration", 0.0) * 1000).toLong(), it.optDouble("volume", 1.0).toFloat(), SystemClock.elapsedRealtime()) }
        obey(a)
    }
    private fun obey(a: JSONObject) {
        a.list("do").each { it }.forEach { o ->
            when (o.optString("do")) {
                "play" -> resumeHere()
                "pause" -> player?.pause()
                "toggle" -> toggleHere()
                "next" -> nextHere()
                "prev" -> previousHere()
                "seek" -> player?.seekTo((o.optDouble("value") * 1000).toLong())
                "volume" -> setVolume(o.optDouble("value").toFloat())
                "stock" -> o.optJSONObject("window")?.let(::stock)
            }
        }
        a.optJSONObject("restore")?.let { r ->
            there = null
            val w = r.optJSONObject("window") ?: return@let
            connect { load(w, r.optBoolean("playing")) }
        }
    }
    /** A key of "Play on a device". */
    fun press(deed: String, device: String) = connect {
        val q = mine(json("deed" to deed, "device" to device))
        work.execute { val a = Core.get("devices.press", q); main.post { if (a != null) { if (deed == "Disconnect") there = null; obey(a); hearOthers() } } }
    }
    private fun tell(what: String, value: Double = 0.0) {
        val q = json("do" to what, "value" to value)
        work.execute { Core.get("devices.tell", q); main.post { hearOthers() } }
    }
    private val audio get() = context.getSystemService(Context.AUDIO_SERVICE) as AudioManager
    private fun volume(): Float = audio.getStreamVolume(AudioManager.STREAM_MUSIC).toFloat() / audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC).coerceAtLeast(1)
    private fun setVolume(v: Float) { runCatching { audio.setStreamVolume(AudioManager.STREAM_MUSIC, Math.round(v * audio.getStreamMaxVolume(AudioManager.STREAM_MUSIC)), 0) } }

    // ---- between the two

    private fun leaving(q: JSONObject): JSONObject {
        val p = player ?: return q
        val id = p.currentMediaItem?.mediaId ?: return q
        return if (id == counted) q else q.put("left", id).put("heard", p.currentPosition / 1000.0).put("length", hereLength / 1000.0)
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
    private fun load(w: JSONObject, go: Boolean = true) {
        val p = player ?: return
        val items = items(w)
        if (items.isEmpty()) return
        trouble = null
        p.setMediaItems(items, w.optInt("at"), (w.optDouble("from", 0.0) * 1000).toLong())
        p.prepare()
        p.playWhenReady = go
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

    /** The crossfade has started the next song on another player. It moved on by itself, as at the end of a song. */
    fun blended(old: Player, front: Player, heard: Long) {
        val left = old.currentMediaItem?.mediaId
        val length = old.duration.takeIf { it != C.TIME_UNSET } ?: 0L
        player = front
        counted = null
        lastLength = hereLength
        // it started before anything listened to it
        listen()
        main.removeCallbacks(tick)
        main.postDelayed(tick, 5000)
        look()
        val id = front.currentMediaItem?.mediaId ?: return
        val q = json("id" to id, "byItself" to true)
        left?.takeIf { it != id }?.let { q.put("left", it).put("heard", heard / 1000.0).put("length", length / 1000.0) }
        work.execute { val a = Core.get("moved", q); main.post { a?.let(::take) } }
    }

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
            leftId = null; counted = null; lastLength = hereLength
            look()
        }
        override fun onPlaybackStateChanged(state: Int) {
            if (state == Player.STATE_READY) lastLength = hereLength
            if (state == Player.STATE_ENDED) player?.currentMediaItem?.mediaId?.takeIf { it != counted }?.let {
                val q = leaving(JSONObject()); counted = it
                work.execute { Core.get("ended", q) }
                keep()
            }
            look()
        }
        override fun onIsPlayingChanged(on: Boolean) { if (on) { counted = null; trouble = null; listen(); main.removeCallbacks(tick); main.postDelayed(tick, 5000) } else keep(); look() }
        override fun onPlayWhenReadyChanged(on: Boolean, reason: Int) {
            // started from the notification or a headset while another device was controlled: this one it is
            if (on && there != null) { there = null; press("Disconnect", "") }
            look()
        }
    }
    private val tick: Runnable = object : Runnable { override fun run() { if (player?.isPlaying == true) { keep(); main.postDelayed(this, 5000) } } }
    /** Writes down how far the song is, for the next start. */
    fun keep() {
        val p = player ?: return
        val q = json("id" to (p.currentMediaItem?.mediaId ?: return), "at" to p.currentPosition / 1000.0, "length" to hereLength / 1000.0)
        work.execute { Core.get("at", q) }
    }
    private fun look() {
        val p = player
        (p?.currentMediaItem?.localConfiguration?.tag as? Song)?.let { here = it }
        hereOn = p != null && p.playWhenReady && p.playbackState != Player.STATE_ENDED && p.playbackState != Player.STATE_IDLE
        if (hereOn) Taste.stop()
        hereLoading = hereOn && p?.playbackState == Player.STATE_BUFFERING
    }
}
