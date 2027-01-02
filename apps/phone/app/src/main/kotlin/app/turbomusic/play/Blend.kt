// The crossfade. A player plays one song at a time, so there are two: shortly before a song ends, the other one gets the same queue at the next song, starts
// it, and from that moment is "the player" for the app and the notification, while the first one fades the old song out. No sound is handed from one to the other.
package app.turbomusic.play

import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import androidx.media3.common.C
import androidx.media3.common.Player
import androidx.media3.common.util.UnstableApi
import androidx.media3.exoplayer.ExoPlayer
import app.turbomusic.core.Core
import app.turbomusic.core.json
import java.util.concurrent.Executors
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** [taken]: `front` has just taken over from `old`, which is heard for a little longer. For the main thread. */
@androidx.annotation.OptIn(UnstableApi::class)
class Blend(first: ExoPlayer, private val make: () -> ExoPlayer, private val level: () -> Float, private val taken: (old: ExoPlayer, front: ExoPlayer, heard: Long) -> Unit) {
    var front = first; private set
    private var back: ExoPlayer? = null
    /** how the change from `from` to `to` sounds; the core says */
    private data class Fade(val from: String, val to: String, val seconds: Double, val shift: Double, val out: Boolean, val into: Boolean)
    private var fade: Fade? = null
    private var asked = 0L
    /** the old song is still heard */
    private var old: ExoPlayer? = null
    private var since = 0L
    private var length = 1L
    private val main = Handler(Looper.getMainLooper())
    private val work = Executors.newSingleThreadExecutor()

    private val tick = object : Runnable {
        override fun run() {
            val wait = if (old != null) ramp() else look()
            main.postDelayed(this, wait)
        }
    }
    /** Anything that moves the music by hand ends a fade at once: the old song must not go on under it. */
    private val hand = object : Player.Listener {
        override fun onPlayWhenReadyChanged(playWhenReady: Boolean, reason: Int) { if (!playWhenReady) settle() }
        override fun onPositionDiscontinuity(oldPosition: Player.PositionInfo, newPosition: Player.PositionInfo, reason: Int) {
            if (reason == Player.DISCONTINUITY_REASON_SEEK || reason == Player.DISCONTINUITY_REASON_REMOVE && oldPosition.mediaItem?.mediaId != newPosition.mediaItem?.mediaId) settle()
        }
    }

    init { first.addListener(hand); main.post(tick) }

    /** The old song stops where it is, the new one is as loud as it should be. */
    private fun settle() {
        val o = old ?: return
        old = null
        o.stop(); o.clearMediaItems(); o.pauseAtEndOfMediaItems = false
        front.volume = level()
    }

    private fun ramp(): Long {
        val o = old ?: return 100
        val f = fade ?: return 100.also { settle() }.toLong()
        val p = ((SystemClock.elapsedRealtime() - since).toDouble() / length).coerceIn(0.0, 1.0)
        // equal power: the loudness stays even through the middle
        front.volume = level() * if (f.into) sin(p * PI / 2).toFloat() else 1f
        o.volume = level() * if (f.out) cos(p * PI / 2).toFloat() else 1f
        // without a fade out the old song plays to its end
        if (o.playbackState == Player.STATE_ENDED || o.playbackState == Player.STATE_IDLE || !o.playWhenReady || p >= 1.0 && f.out) settle()
        return 40
    }

    /** Is it time to get the next song ready, or to start it? Answers with when to look again. */
    private fun look(): Long {
        val p = front
        if (!p.isPlaying) return 500
        val next = p.nextMediaItemIndex
        val from = p.currentMediaItem?.mediaId
        val end = p.duration
        if (next == C.INDEX_UNSET || from == null || end == C.TIME_UNSET) return 500
        val to = p.getMediaItemAt(next).mediaId
        val rest = end - p.currentPosition
        val f = fade?.takeIf { it.from == from && it.to == to }
        // asked for well ahead, and again now and then: the setting may have been changed
        if (SystemClock.elapsedRealtime() - asked > if (f == null) 1000 else 3000) {
            asked = SystemClock.elapsedRealtime()
            work.execute { val a = Core.get("fade", json("from" to from, "to" to to)); if (a != null) main.post { fade = Fade(from, to, a.optDouble("seconds"), a.optDouble("shift"), a.optBoolean("fadeOut"), a.optBoolean("fadeIn")) } }
        }
        if (f == null || f.seconds <= 0.0 && f.shift <= 0.0) return 500
        val starts = rest - ((f.seconds + f.shift) * 1000).toLong()
        if (starts > 8000) return 500
        val b = back ?: make().also { back = it }
        val ids = (0 until p.mediaItemCount).map { p.getMediaItemAt(it).mediaId }
        if (b.mediaItemCount != ids.size || b.currentMediaItemIndex != next || ids.indices.any { b.getMediaItemAt(it).mediaId != ids[it] }) {
            b.playWhenReady = false
            b.setMediaItems((0 until p.mediaItemCount).map(p::getMediaItemAt), next, 0)
            b.prepare()
        }
        if (starts > 0) return starts.coerceIn(10, 500)
        // the next song has not come in time: the player goes on to it by itself, without a fade
        if (b.playbackState != Player.STATE_READY) return 100
        start(b, f, rest)
        return 40
    }

    private fun start(b: ExoPlayer, f: Fade, rest: Long) {
        val o = front
        length = (rest - (f.shift * 1000).toLong()).coerceAtMost((f.seconds * 1000).toLong()).coerceAtLeast(20)
        since = SystemClock.elapsedRealtime()
        val heard = (o.currentPosition + length).coerceAtMost(o.duration)
        o.removeListener(hand)
        o.pauseAtEndOfMediaItems = true
        b.volume = if (f.into) 0f else level()
        b.play()
        front = b
        back = o
        old = o
        taken(o, b, heard)
        b.addListener(hand)
    }

    /** Both players, for the end of the service. */
    fun release() {
        main.removeCallbacks(tick)
        work.shutdown()
        front.removeListener(hand)
        front.release()
        back?.release()
        old = null
    }
}
