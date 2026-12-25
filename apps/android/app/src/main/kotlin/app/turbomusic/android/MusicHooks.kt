package app.turbomusic.android

import org.json.JSONArray
import org.json.JSONObject

/** TurboMusic's voice commands for TurboDroid Auto: resume, pause, skip, go back, and say what is playing. */
class MusicHooks : DroidAutoHookService() {
    override fun describe(): JSONObject = JSONObject().also { app.turbomusic.android.library.ServerLibrary.of(applicationContext).refreshAsync() }
        .put("v", 1).put("app", "turbomusic").put("name", "TurboMusic")
        .put("commands", JSONArray()
            .put(cmd("play", "play (the)? music", "resume (the)? music", "resume playback", "unpause", "resume", "play", "play music"))
            .put(cmd("pause", "pause (the)? music", "pause playback", "stop (the)? music", "pause", "stop"))
            .put(cmd("next", "(play)? next (song|track)", "skip (this)? (song|track)?", "skip", "next"))
            .put(cmd("previous", "previous", "go back", "previous (song|track)", "(play)? last (song|track)", "go back (a)? (song|track)?"))
            .put(cmd("play_query", "play .query.", "play the song .query.", "play the track .query.", "play the album .query.", "play the playlist .query.", "play the artist .query."))
            .put(cmd("now_playing", "what is playing", "what's playing", "what song is this", "what's this song")))

    /** Playlists, albums, artists, then songs, cut at 6000 characters: what "play something I like" can choose from. */
    override fun shareContext(): String? {
        val lib = runCatching { app.turbomusic.android.library.ServerLibrary.of(applicationContext).get() }.getOrNull() ?: return null
        val artists = lib.artists().map { it.name }
        val albums = lib.albums().map { a -> a.title + (lib.artists().firstOrNull { it.id == a.artistId }?.name?.let { " ($it)" } ?: "") }
        val parts = listOf(
            "Playlists" to lib.playlists().map { it.name },
            "Albums" to albums,
            "Artists" to artists,
            "Songs" to lib.singles().map { it.title + if (it.artistName.isNotBlank()) " (${it.artistName})" else "" } +
                lib.albums().flatMap { a -> lib.albumTracks(a.id).map { it.title + if (it.artistName.isNotBlank()) " (${it.artistName})" else "" } },
        )
        val out = StringBuilder()
        for ((label, items) in parts) {
            if (items.isEmpty()) continue
            val line = StringBuilder("$label: ")
            for (i in items) { if (out.length + line.length + i.length + 2 > 6000) break; line.append(i).append("; ") }
            out.append(line).append('\n')
        }
        return out.toString().trim().ifEmpty { null }
    }

    private fun cmd(id: String, vararg sentences: String) =
        JSONObject().put("id", id).put("sentences", JSONArray(sentences.toList()))

    override fun invoke(command: String, captures: Map<String, String>, lang: String): Pair<Boolean, String> {
        NativeAudio.init(applicationContext)
        return when (command) {
            "play" -> { NativeAudio.play(); Pair(true, "Playing") }
            "pause" -> { NativeAudio.pause(); Pair(true, "Paused") }
            "next" -> { NativeAudio.next(); Pair(true, "Next song") }
            "previous" -> { NativeAudio.previous(); Pair(true, "Previous song") }
            "play_query" -> playQueryInTime(captures["query"].orEmpty())
            "now_playing" -> nowPlaying()
            else -> Pair(false, "TurboMusic does not know that command")
        }
    }

    private fun nowPlaying(): Pair<Boolean, String> {
        val state = runCatching { JSONObject(NativeAudio.lastState) }.getOrNull()
        val item = state?.optString("id")?.takeIf { it.isNotEmpty() }?.let { NativeAudio.known(it) }
            ?: return Pair(true, "Nothing is playing")
        val by = if (item.artist.isNotBlank()) " by ${item.artist}" else ""
        return Pair(true, (if (state.optBoolean("playing")) "" else "Paused: ") + item.title + by)
    }

    /**
     * The first search can need the whole library downloaded (later ones use the saved copy), and the caller only waits a few seconds:
     * past 3.5 s answer "Looking for ..." and let the search carry on, it starts the music when it finds it.
     */
    private fun playQueryInTime(raw: String): Pair<Boolean, String> {
        val task = java.util.concurrent.FutureTask { playQuery(raw) }
        Thread(task).start()
        return try { task.get(3500, java.util.concurrent.TimeUnit.MILLISECONDS) } catch (_: java.util.concurrent.TimeoutException) { Pair(true, "Looking for $raw") }
    }

    private fun norm(s: String) = s.lowercase().replace(Regex("[^a-z0-9 ]"), " ").replace(Regex("\\s+"), " ").trim()

    /** 0..100: how well [name] matches the spoken [q] (both normalised) */
    private fun score(name: String, q: String): Int {
        val n = norm(name)
        if (n.isEmpty() || q.isEmpty()) return 0
        if (n == q) return 100
        if (n.startsWith(q) || (n.length >= 3 && q.startsWith(n))) return 80
        if (n.contains(q)) return 70
        val words = n.split(' ').toSet()
        val qs = q.split(' ')
        val hits = qs.count { it in words }
        return if (hits == qs.size) 60 else hits * 50 / qs.size
    }

    /** "play <song>", "play <song> by <artist>", "play <album>", "play <playlist>", "play <artist>": searches the library and plays the best match. */
    private fun playQuery(raw: String): Pair<Boolean, String> {
        var query = norm(raw.replace(Regex("^(the )?(song|track|album|playlist|artist) ", RegexOption.IGNORE_CASE), ""))
        if (query.isEmpty()) return Pair(false, "What should I play?")
        var artist = ""
        Regex("^(.+) by (.+)$").find(query)?.let { query = it.groupValues[1]; artist = it.groupValues[2] }
        val lib = runCatching { app.turbomusic.android.library.ServerLibrary.of(applicationContext).get() }.getOrNull()
            ?: return Pair(false, "I could not reach your TurboMusic server")
        class Hit(val score: Int, val id: String, val say: String)
        val hits = ArrayList<Hit>()
        fun add(s: Int, id: String, say: String) { if (s >= 50) hits.add(Hit(s, id, say)) }
        val tracks = lib.albums().flatMap { a -> lib.albumTracks(a.id).map { it to "album/${a.id}" } } + lib.singles().map { it to "singles" }
        for ((t, ctx) in tracks) {
            val by = if (artist.isEmpty()) 0 else score(t.artistName, artist)
            if (artist.isNotEmpty() && by < 50) continue
            add(score(t.title, query) + 1, "t/${t.id}/$ctx", t.title + if (t.artistName.isNotBlank()) " by ${t.artistName}" else "")
        }
        if (artist.isEmpty()) {
            for (a in lib.albums()) lib.albumTracks(a.id).firstOrNull()?.let { add(score(a.title, query), "t/${it.id}/album/${a.id}", "the album ${a.title}") }
            for (p in lib.playlists()) lib.playlistTracks(p.id).firstOrNull()?.let { add(score(p.name, query), "t/${it.id}/playlist/${p.id}", "the playlist ${p.name}") }
            for (ar in lib.artists()) {
                val album = lib.artistAlbums(ar.id).firstOrNull() ?: continue
                lib.albumTracks(album.id).firstOrNull()?.let { add(score(ar.name, query) - 1, "t/${it.id}/album/${album.id}", "music by ${ar.name}") }
            }
        }
        val best = hits.maxByOrNull { it.score } ?: return Pair(false, "I could not find $raw in your library")
        NativeAudio.playMediaId(best.id)
        return Pair(true, "Playing ${best.say}")
    }
}
