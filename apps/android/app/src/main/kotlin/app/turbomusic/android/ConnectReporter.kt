package app.turbomusic.android

import android.content.Context
import android.os.Handler
import android.os.Looper
import androidx.media3.common.C
import androidx.media3.common.MediaItem
import androidx.media3.common.Player
import java.io.BufferedReader
import java.io.InputStreamReader
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.util.concurrent.Executors

/**
 * The service is the one that tells the server what the phone is playing, always (not only when the page sleeps). Inside the app the
 * sound is native, and a web page cannot be relied on in a pocket or a car: Android throttles it with the screen off, and keeping it
 * rendered is what heated the phone. So this object:
 *  - keeps its own Connect stream open, so the phone stays in the device list,
 *  - posts a snapshot when the track changes, playback starts or stops, after a seek, whenever the page hands over a new queue, and every
 *    few seconds while playing,
 *  - carries out play, pause, seek, volume, next and previous sent to this phone.
 * The page only hands over its queue as a template ([NativeAudio.pageSpoke]: what comes next, where it was queued from, the labels), which
 * the real player state is laid over ([ConnectReport.snapshot]). When the page plays something on its own audio (an offline copy, Spotify) the
 * app's player is empty and the page reports itself. Transfers and queueing from another device need the page's
 * queue and are still handled there.
 */
class ConnectReporter(context: Context, private val player: Player) {
    private val prefs = ServerPrefs(context)
    private val main = Handler(Looper.getMainLooper())
    private val net = Executors.newSingleThreadExecutor()
    @Volatile private var released = false
    @Volatile private var conn: HttpURLConnection? = null
    private var streamThread: Thread? = null
    @Volatile private var streamKey = ""
    private var lastActiveAt = System.currentTimeMillis()

    private val soon = Runnable { report() }
    private val beat = object : Runnable {
        override fun run() {
            if (released) return
            if (player.isPlaying) lastActiveAt = System.currentTimeMillis()
            refreshLeads()
            if (idle()) { stopStream(); return } // paused for a long time: let the connection go (the next play opens it again)
            ensureStream()
            if (player.isPlaying) report()
            main.postDelayed(this, 4_000)
        }
    }

    private val listener = object : Player.Listener {
        override fun onMediaItemTransition(mediaItem: MediaItem?, reason: Int) = changed()
        override fun onIsPlayingChanged(isPlaying: Boolean) { if (isPlaying) { lastActiveAt = System.currentTimeMillis(); main.removeCallbacks(beat); main.post(beat) }; changed() }
        override fun onPlaybackStateChanged(playbackState: Int) = changed()
        override fun onTimelineChanged(timeline: androidx.media3.common.Timeline, reason: Int) = refreshLeads()
        override fun onPositionDiscontinuity(oldPosition: Player.PositionInfo, newPosition: Player.PositionInfo, reason: Int) { if (reason == Player.DISCONTINUITY_REASON_SEEK) changed() }
    }

    fun start() {
        player.addListener(listener)
        // a new queue from the page is news too: the player's own state is the same, but what comes next may have changed
        NativeAudio.onTemplate = { main.post { refreshLeads(); changed(0) } }
        main.post(beat)
    }

    fun release() {
        released = true
        NativeAudio.onTemplate = null; NativeAudio.hasItem = false
        player.removeListener(listener)
        main.removeCallbacksAndMessages(null)
        stopStream()
        net.shutdown()
    }

    private fun idle() = !player.isPlaying && System.currentTimeMillis() - lastActiveAt > 10 * 60_000L
    /**
     * Is the app's player the one playing for this phone? It is whenever it holds a song: when the page plays on its own audio (an offline
     * copy, Spotify) it first stops the app's player and empties it (player.ts), and then the page posts its own snapshot.
     */
    private fun leads(): Boolean = player.currentMediaItem != null

    private fun refreshLeads() { NativeAudio.hasItem = leads() }

    /** Several changes at once (a track change also pauses and resumes) become one post. */
    private fun changed(wait: Long = 250) {
        refreshLeads()
        lastActiveAt = System.currentTimeMillis()
        ensureStream()
        main.removeCallbacks(soon)
        main.postDelayed(soon, wait)
    }

    private fun trackId(mediaId: String) = if (mediaId.startsWith("t/")) mediaId.split('/').getOrElse(1) { mediaId } else mediaId

    private fun report() {
        if (released || !prefs.configured || prefs.deviceId.isEmpty()) return
        if (!leads()) return // the page plays on its own audio and reports itself
        val current = player.currentMediaItem ?: return
        if (current.mediaId == "spotify-beam") return // the page owns what Spotify plays
        val index = player.currentMediaItemIndex
        val ids = (0 until player.mediaItemCount).map { trackId(player.getMediaItemAt(it).mediaId) }
        val known = NativeQueue.item(trackId(current.mediaId)) ?: NativeAudio.known(current.mediaId)
        val md = current.mediaMetadata
        val duration = player.duration.let { if (it == C.TIME_UNSET) 0L else it }
        // the service's own queue is the truth when it holds this song (the page's last snapshot only carries the labels)
        val own = NativeQueue.state.takeIf { it.currentId == trackId(current.mediaId) }
        val template = if (own == null) NativeAudio.pageSnapshot else try {
            org.json.JSONObject(NativeAudio.pageSnapshot ?: "{}").put("queue", QueueBrain.stateJson(own)).put("history", org.json.JSONArray(NativeQueue.history)).put("source", QueueBrain.srcJson(NativeQueue.source)).toString()
        } catch (e: Exception) { NativeAudio.pageSnapshot }
        val body = ConnectReport.snapshot(template, ConnectReport.Now(
            id = trackId(current.mediaId),
            title = known?.title ?: md.title?.toString() ?: "", artist = known?.artist ?: md.artist?.toString() ?: "", album = known?.album ?: md.albumTitle?.toString() ?: "",
            cover = ConnectReport.fileHash(known?.art),
            playing = player.isPlaying || (player.playWhenReady && player.playbackState == Player.STATE_BUFFERING),
            positionMs = player.currentPosition, durationMs = duration, volume = player.volume.toDouble(),
            upcoming = own?.active ?: ids.drop(index + 1), window = if (own != null) emptyList() else ids,
        ))
        val state = org.json.JSONObject(body)
        val post = org.json.JSONObject().put("device", prefs.deviceId).put("name", prefs.deviceName.ifEmpty { "Android" }).put("state", state).toString()
        net.execute {
            try { send("/api/connect/state", post) } catch (e: Exception) { /* offline: the next report tries again */ }
        }
    }

    // ---- the Connect stream: stay in the device list and hear commands while the page sleeps

    private fun ensureStream() {
        if (released || !prefs.configured || prefs.deviceId.isEmpty() || prefs.token.isEmpty()) return
        val key = prefs.serverUrl + "|" + prefs.token + "|" + prefs.deviceId + "|" + prefs.deviceName
        if (streamThread?.isAlive == true && key == streamKey) return
        stopStream()
        streamKey = key
        val url = prefs.serverUrl + "/api/connect/stream?device=" + enc(prefs.deviceId) + "&name=" + enc(prefs.deviceName.ifEmpty { "Android" }) + "&kind=web&token=" + enc(prefs.token)
        streamThread = Thread({ readStream(url, key) }, "turbomusic-connect").also { it.isDaemon = true; it.start() }
    }

    private fun stopStream() {
        streamKey = ""
        conn?.disconnect(); conn = null
        streamThread?.interrupt(); streamThread = null
    }

    private fun readStream(url: String, key: String) {
        var wait = 2_000L
        while (!released && key == streamKey) {
            try {
                val c = URL(url).openConnection() as HttpURLConnection
                conn = c
                c.connectTimeout = 15_000; c.readTimeout = 70_000 // the server pings every 20 s
                prefs.accessHeaders().forEach { (k, v) -> c.setRequestProperty(k, v) }
                c.setRequestProperty("Accept", "text/event-stream")
                if (c.responseCode != 200) throw IllegalStateException("Server answered ${c.responseCode}")
                wait = 2_000L
                main.post { report() } // the phone is in the list again: say what it is doing
                val parser = ConnectReport.SseParser { event, data -> if (event == "connect") ConnectReport.parseEvent(data)?.let { cmd -> main.post { handle(cmd) } } }
                BufferedReader(InputStreamReader(c.inputStream, Charsets.UTF_8)).use { r -> while (true) { parser.line(r.readLine() ?: break) } }
            } catch (e: Exception) { /* dropped or refused: try again */ }
            if (released || key != streamKey) return
            try { Thread.sleep(wait) } catch (e: InterruptedException) { return }
            wait = (wait * 2).coerceAtMost(30_000L)
        }
    }

    /** A command from another device. The page does the same when the app's player is not the one playing (it got the command on its own stream too). */
    private fun handle(cmd: ConnectReport.Command) {
        if (released || !leads()) return
        when (cmd) {
            is ConnectReport.Command.Play -> player.play()
            is ConnectReport.Command.Pause -> player.pause()
            is ConnectReport.Command.Toggle -> if (player.isPlaying) player.pause() else player.play()
            is ConnectReport.Command.Next -> player.seekToNext()
            is ConnectReport.Command.Prev -> player.seekToPrevious()
            is ConnectReport.Command.Seek -> player.seekTo((cmd.seconds * 1000).toLong())
            is ConnectReport.Command.Volume -> player.volume = cmd.value.toFloat()
            is ConnectReport.Command.Report -> {}
        }
        main.removeCallbacks(soon)
        main.postDelayed(soon, 400)
    }

    private fun send(path: String, body: String) {
        val c = URL(prefs.serverUrl + path).openConnection() as HttpURLConnection
        try {
            c.requestMethod = "POST"; c.doOutput = true; c.connectTimeout = 10_000; c.readTimeout = 15_000
            c.setRequestProperty("Content-Type", "application/json")
            c.setRequestProperty("Authorization", "Bearer ${prefs.token}")
            prefs.accessHeaders().forEach { (k, v) -> c.setRequestProperty(k, v) }
            c.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) }
            c.responseCode // 404 = the stream is not up yet; it reports as soon as it is
        } finally { c.disconnect() }
    }

    private fun enc(s: String) = URLEncoder.encode(s, "UTF-8")
}
