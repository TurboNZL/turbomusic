package app.turbomusic.play

import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.annotation.OptIn
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import app.turbomusic.core.Core
import app.turbomusic.core.json
import app.turbomusic.core.text
import java.util.concurrent.Executors

/**
 * A few seconds from the middle of a song, to compare it with another. It has a player of its own, so the queue and the history know nothing of it; the music
 * is paused for it and stays so, and when that goes on this stops. All of it is for the main thread.
 */
@OptIn(UnstableApi::class)
object Taste {
    const val LONG = 15_000L
    private val main = Handler(Looper.getMainLooper())
    private val work = Executors.newSingleThreadExecutor()
    private var player: ExoPlayer? = null
    private var from = 0L

    /** the song that is heard, or about to be */
    var on by mutableStateOf<String?>(null); private set
    var loading by mutableStateOf(false); private set
    /** how much of it has been heard, 0 to 1 */
    val share: Float get() = player?.takeIf { !loading }?.let { ((it.currentPosition - from) / LONG.toFloat()).coerceIn(0f, 1f) } ?: 0f

    /** the songs on the screen, each with a player that already holds the seconds it would play */
    private var wanted = emptyList<String>()
    private val held = HashMap<String, Held>()
    private class Held(val player: ExoPlayer, val from: Long)

    /** These can be pressed: their seconds are fetched now, and those of any other song are let go. An empty list lets all go, and stops. */
    fun ready(context: Context, ids: List<String>) {
        wanted = ids
        if (on !in ids) stop()
        held.keys.filter { it !in ids }.forEach { held.remove(it)?.player?.release() }
        val app = context.applicationContext
        for (id in ids) if (id != on && id !in held) work.execute {
            val o = Core.get("sound", json("id" to id))
            main.post { val file = o?.text("file"); if (file != null && id in wanted && id != on && id !in held) held[id] = make(app, id, file, o?.optDouble("seconds", 0.0) ?: 0.0) }
        }
    }

    /** Once to hear it, once more to stop. */
    fun press(context: Context, id: String) {
        if (on == id) return stop()
        stop()
        Deck.player?.pause()
        on = id; loading = true
        held.remove(id)?.let { return play(it) }
        val app = context.applicationContext
        work.execute {
            val o = Core.get("sound", json("id" to id))
            main.post { if (on == id && player == null) { val file = o?.text("file"); if (file == null) fail() else play(make(app, id, file, o?.optDouble("seconds", 0.0) ?: 0.0)) } }
        }
    }
    private fun play(h: Held) {
        player = h.player; from = h.from
        h.player.play()
        if (h.player.isPlaying) heard()
    }
    private fun heard() { loading = false; main.removeCallbacks(tick); main.post(tick) }
    private fun middle(length: Long) = maxOf(0L, minOf(length / 2 - LONG / 2, length - LONG))

    /** A player that waits at the middle of the song, with no more of it fetched than is heard. */
    private fun make(context: Context, id: String, file: String, seconds: Double): Held {
        val little = DefaultLoadControl.Builder().setBufferDurationsMs(LONG.toInt(), LONG.toInt(), 500, 1000).build()
        val p = ExoPlayer.Builder(context).setMediaSourceFactory(DefaultMediaSourceFactory(SoundSource.Factory(context, null))).setLoadControl(little)
            .setAudioAttributes(AudioAttributes.Builder().setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).setUsage(C.USAGE_MEDIA).build(), true).setHandleAudioBecomingNoisy(true).build()
        // the library knows how long the song is, so nothing before the middle is asked for
        var placed = seconds > 0
        val at = if (placed) middle((seconds * 1000).toLong()) else 0L
        val h = Held(p, at)
        p.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(state: Int) {
                if (state == Player.STATE_READY && !placed) { placed = true; val m = p.duration.takeIf { it != C.TIME_UNSET }?.let(::middle) ?: 0L; if (player === p) from = m; if (m > 0) p.seekTo(m) }
                if (player === p && state == Player.STATE_ENDED) stop()
            }
            override fun onIsPlayingChanged(isPlaying: Boolean) { if (player === p && isPlaying) heard() }
            // a call, or another app that plays now
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) { if (player === p && !playWhenReady) stop() }
            override fun onPlayerError(error: PlaybackException) { if (player === p) fail() else if (held[id]?.player === p) { held.remove(id); p.release() } }
        })
        p.setMediaItem(MediaItem.fromUri(SoundSource.uri(file)), at)
        p.prepare()
        return h
    }
    private val tick: Runnable = object : Runnable { override fun run() { val p = player ?: return; if (p.currentPosition - from >= LONG) stop() else main.postDelayed(this, 100) } }
    private fun fail() { player?.release(); player = null; stop(); Deck.trouble = "This song cannot be heard right now" }
    /** What was heard goes back to the middle and waits, while its song is still on the screen. */
    fun stop() {
        main.removeCallbacks(tick)
        val p = player; val id = on; val at = from
        player = null; on = null; loading = false
        if (p == null) return
        if (id != null && id in wanted && p.playerError == null) { p.pause(); p.seekTo(at); held.put(id, Held(p, at))?.player?.release() } else p.release()
    }
}
