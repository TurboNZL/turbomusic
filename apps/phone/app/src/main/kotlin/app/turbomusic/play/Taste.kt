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

    /** Once to hear it, once more to stop. */
    fun press(context: Context, id: String) {
        if (on == id) return stop()
        stop()
        Deck.player?.pause()
        on = id; loading = true
        val app = context.applicationContext
        work.execute { val file = Core.get("sound", json("id" to id))?.text("file"); main.post { if (on == id) { if (file == null) fail() else start(app, file) } } }
    }
    private fun start(context: Context, file: String) {
        val p = ExoPlayer.Builder(context).setMediaSourceFactory(DefaultMediaSourceFactory(SoundSource.Factory(context, null)))
            .setAudioAttributes(AudioAttributes.Builder().setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).setUsage(C.USAGE_MEDIA).build(), true).setHandleAudioBecomingNoisy(true).build()
        player = p
        var placed = false
        p.addListener(object : Player.Listener {
            override fun onPlaybackStateChanged(state: Int) {
                if (player !== p) return
                if (state == Player.STATE_READY && !placed) { placed = true; from = p.duration.takeIf { it != C.TIME_UNSET }?.let { maxOf(0L, minOf(it / 2 - LONG / 2, it - LONG)) } ?: 0L; if (from > 0) p.seekTo(from); p.play() }
                if (state == Player.STATE_ENDED) stop()
            }
            override fun onIsPlayingChanged(isPlaying: Boolean) { if (player === p && isPlaying) { loading = false; main.removeCallbacks(tick); main.post(tick) } }
            // a call, or another app that plays now
            override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) { if (player === p && !playWhenReady) stop() }
            override fun onPlayerError(error: PlaybackException) { if (player === p) fail() }
        })
        p.setMediaItem(MediaItem.fromUri(SoundSource.uri(file)))
        p.prepare()
    }
    private val tick: Runnable = object : Runnable { override fun run() { val p = player ?: return; if (p.currentPosition - from >= LONG) stop() else main.postDelayed(this, 100) } }
    private fun fail() { stop(); Deck.trouble = "This song cannot be heard right now" }
    fun stop() { main.removeCallbacks(tick); val p = player; player = null; on = null; loading = false; p?.release() }
}
