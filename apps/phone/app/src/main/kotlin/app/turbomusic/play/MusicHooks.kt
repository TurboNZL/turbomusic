package app.turbomusic.play

import android.os.Handler
import android.os.Looper
import app.turbomusic.core.Core
import app.turbomusic.core.json
import app.turbomusic.core.text
import java.util.concurrent.CountDownLatch
import java.util.concurrent.FutureTask
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException
import org.json.JSONArray
import org.json.JSONObject

/** What TurboDroid Auto can ask by voice. The commands are the ones of today's app; what a name means is decided in the core (`library::voice`). */
class MusicHooks : DroidAutoHookService() {
    private val main = Handler(Looper.getMainLooper())

    override fun describe(): JSONObject = JSONObject().put("v", 1).put("app", "turbomusic").put("name", "TurboMusic").put("commands", JSONArray()
        .put(cmd("play", "play (the)? music", "resume (the)? music", "resume playback", "unpause", "resume", "play", "play music"))
        .put(cmd("pause", "pause (the)? music", "pause playback", "stop (the)? music", "pause", "stop"))
        .put(cmd("next", "(play)? next (song|track)", "skip (this)? (song|track)?", "skip", "next"))
        .put(cmd("previous", "previous", "go back", "previous (song|track)", "(play)? last (song|track)", "go back (a)? (song|track)?"))
        .put(cmd("play_query", "play .query.", "play the song .query.", "play the track .query.", "play the album .query.", "play the playlist .query.", "play the artist .query."))
        .put(cmd("now_playing", "what is playing", "what's playing", "what song is this", "what's this song")))
    private fun cmd(id: String, vararg sentences: String) = JSONObject().put("id", id).put("sentences", JSONArray(sentences.toList()))

    /** Playlists, artists and songs as text: what "recommend something and play it" can choose from. */
    override fun shareContext(): String? = Core.get("car.summary", json("limit" to 20_000))?.text("text")

    override fun invoke(command: String, captures: Map<String, String>, lang: String): Pair<Boolean, String> {
        val app = applicationContext
        return when (command) {
            "play" -> { onMain { Deck.open(app); Deck.resume() }; true to "Playing" }
            "pause" -> { onMain { Deck.player?.pause() }; true to "Paused" }
            "next" -> { onMain { Deck.open(app); Deck.next() }; true to "Next song" }
            "previous" -> { onMain { Deck.open(app); Deck.previous() }; true to "Previous song" }
            "play_query" -> inTime(captures["query"].orEmpty())
            "now_playing" -> {
                var said = "Nothing is playing"
                onMain { Deck.now?.takeIf { Deck.player?.currentMediaItem != null }?.let { said = (if (Deck.playing) "" else "Paused: ") + it.title + if (it.artist.isNotBlank()) " by ${it.artist}" else "" } }
                true to said
            }
            else -> false to "TurboMusic does not know that command"
        }
    }

    /** The caller waits five seconds. A library that is still being opened may need longer: then the search carries on, and the music starts when it is found. */
    private fun inTime(said: String): Pair<Boolean, String> {
        val task = FutureTask { find(said) }
        Thread(task).start()
        return try { task.get(3500, TimeUnit.MILLISECONDS) } catch (_: TimeoutException) { true to "Looking for $said" }
    }
    private fun find(said: String): Pair<Boolean, String> {
        if (said.isBlank()) return false to "What should I play?"
        for (i in 0 until 60) { if (Core.get("status")?.optBoolean("here") == true) break; if (Core.get("status")?.optBoolean("paired") != true) return false to "TurboMusic is not connected to your music yet"; Thread.sleep(250) }
        val hit = Core.get("car.find", json("said" to said)) ?: return false to "I could not find $said in your music"
        val app = applicationContext
        onMain { Deck.open(app); Deck.run("car.play", json("id" to hit.optString("id"))) }
        return true to "Playing ${hit.optString("say")}"
    }

    private fun onMain(f: () -> Unit) { val done = CountDownLatch(1); main.post { try { f() } finally { done.countDown() } }; done.await(2, TimeUnit.SECONDS) }
}
