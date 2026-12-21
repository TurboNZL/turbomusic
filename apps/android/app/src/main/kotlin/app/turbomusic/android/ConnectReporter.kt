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
 * The service tells the server what is playing, by itself, when the web page cannot. Inside the app the sound is native (this service) but
 * the page reports "now playing" to the server's Connect hub; with the screen off Android throttles or freezes the page, so other
 * devices kept showing the song from before. While the page is quiet this reporter:
 *  - keeps its own Connect stream open, so the phone stays in the device list,
 *  - posts a snapshot when the track changes, playback starts or stops, after a seek, and every few seconds while playing,
 *  - carries out play, pause, seek, volume, next and previous sent to this phone from another device.
 * While the page is awake it does nothing (the page does all of this, with the queue and playback rules only it knows); the page tells
 * this object about every snapshot it publishes ([NativeAudio.pageSpoke]), which is how the quiet is noticed.
 * Transfers and queueing from another device need the page's queue, so they wait until the page wakes.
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
        override fun onPositionDiscontinuity(oldPosition: Player.PositionInfo, newPosition: Player.PositionInfo, reason: Int) { if (reason == Player.DISCONTINUITY_REASON_SEEK) changed() }
    }

    fun start() { player.addListener(listener); main.post(beat) }

    fun release() {
        released = true
        player.removeListener(listener)
        main.removeCallbacksAndMessages(null)
        stopStream()
        net.shutdown()
    }

    private fun idle() = !player.isPlaying && System.currentTimeMillis() - lastActiveAt > 10 * 60_000L
    private fun pageAwake() = ConnectReport.pageIsAwake(NativeAudio.pageAt, System.currentTimeMillis())

    /** A short wait first, so a page that is awake gets to publish its own (better) snapshot, which silences this one. */
    private fun changed() {
        if (player.currentMediaItem == null) return
        lastActiveAt = System.currentTimeMillis()
        ensureStream()
        main.removeCallbacks(soon)
        main.postDelayed(soon, 1_200)
    }

    private fun trackId(mediaId: String) = if (mediaId.startsWith("t/")) mediaId.split('/').getOrElse(1) { mediaId } else mediaId

    private fun report() {
        if (released || pageAwake() || !prefs.configured || prefs.deviceId.isEmpty()) return
        val current = player.currentMediaItem ?: return
        if (current.mediaId == "spotify-beam") return // the page owns what Spotify plays
        val index = player.currentMediaItemIndex
        val ids = (0 until player.mediaItemCount).map { trackId(player.getMediaItemAt(it).mediaId) }
        val known = NativeAudio.known(current.mediaId)
        val md = current.mediaMetadata
        val duration = player.duration.let { if (it == C.TIME_UNSET) 0L else it }
        val body = ConnectReport.snapshot(NativeAudio.pageSnapshot, ConnectReport.Now(
            id = trackId(current.mediaId),
            title = known?.title ?: md.title?.toString() ?: "", artist = known?.artist ?: md.artist?.toString() ?: "", album = known?.album ?: md.albumTitle?.toString() ?: "",
            cover = ConnectReport.fileHash(known?.art),
            playing = player.isPlaying || (player.playWhenReady && player.playbackState == Player.STATE_BUFFERING),
            positionMs = player.currentPosition, durationMs = duration, volume = player.volume.toDouble(),
            upcoming = ids.drop(index + 1), window = ids,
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
                main.post { if (!pageAwake()) report() } // the phone is in the list again: say what it is doing
                val parser = ConnectReport.SseParser { event, data -> if (event == "connect") ConnectReport.parseEvent(data)?.let { cmd -> main.post { handle(cmd) } } }
                BufferedReader(InputStreamReader(c.inputStream, Charsets.UTF_8)).use { r -> while (true) { parser.line(r.readLine() ?: break) } }
            } catch (e: Exception) { /* dropped or refused: try again */ }
            if (released || key != streamKey) return
            try { Thread.sleep(wait) } catch (e: InterruptedException) { return }
            wait = (wait * 2).coerceAtMost(30_000L)
        }
    }

    /** A command from another device. The page does it when it is awake (it got the same command on its own stream). */
    private fun handle(cmd: ConnectReport.Command) {
        if (released || pageAwake()) return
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
