package app.turbomusic.android

import org.json.JSONArray
import org.json.JSONObject

/** TurboMusic's voice commands for TurboDroid Auto: resume, pause, skip, go back, and say what is playing. */
class MusicHooks : DroidAutoHookService() {
    override fun describe(): JSONObject = JSONObject()
        .put("v", 1).put("app", "turbomusic").put("name", "TurboMusic")
        .put("commands", JSONArray()
            .put(cmd("play", "play (the)? music", "resume (the)? music", "resume playback", "unpause", "resume", "play", "play music"))
            .put(cmd("pause", "pause (the)? music", "pause playback", "stop (the)? music", "pause", "stop"))
            .put(cmd("next", "(play)? next (song|track)", "skip (this)? (song|track)?", "skip", "next"))
            .put(cmd("previous", "previous", "go back", "previous (song|track)", "(play)? last (song|track)", "go back (a)? (song|track)?"))
            .put(cmd("now_playing", "what is playing", "what's playing", "what song is this", "what's this song")))

    private fun cmd(id: String, vararg sentences: String) =
        JSONObject().put("id", id).put("sentences", JSONArray(sentences.toList()))

    override fun invoke(command: String, captures: Map<String, String>, lang: String): Pair<Boolean, String> {
        NativeAudio.init(applicationContext)
        return when (command) {
            "play" -> { NativeAudio.play(); Pair(true, "Playing") }
            "pause" -> { NativeAudio.pause(); Pair(true, "Paused") }
            "next" -> { NativeAudio.next(); Pair(true, "Next song") }
            "previous" -> { NativeAudio.previous(); Pair(true, "Previous song") }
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
}
