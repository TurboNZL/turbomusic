package app.turbomusic.android

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ConnectReportTest {
    private val hash = "a".repeat(64)
    private fun now(id: String = "t2", upcoming: List<String> = listOf("t3", "t4"), window: List<String> = listOf("t1", "t2", "t3", "t4"), playing: Boolean = true) =
        ConnectReport.Now(id, "Song", "Artist", "Album", hash, playing, 61_500, 200_000, 0.5, upcoming, window)

    @Test fun movesThePagesLastSnapshotToWhatThePlayerDoes() {
        val template = """{"trackId":"t1","queue":{"user":["t3","x9"],"active":["t2","t3"],"currentId":"t1"},"source":{"type":"album","id":"al1"},"history":["t0"],"position":3,"duration":10,"playing":true,"volume":0.8,"labels":{"t3":"Album: A"}}"""
        val s = JSONObject(ConnectReport.snapshot(template, now()))
        assertEquals("t2", s.getString("trackId"))
        assertEquals("t2", s.getJSONObject("queue").getString("currentId"))
        assertEquals(listOf("t3", "t4"), (0 until 2).map { s.getJSONObject("queue").getJSONArray("active").getString(it) })
        assertEquals("album", s.getJSONObject("source").getString("type"))
        assertEquals(listOf("t0", "t1"), (0 until 2).map { s.getJSONArray("history").getString(it) })
        assertEquals(61.5, s.getDouble("position"), 1e-9)
        assertEquals(200.0, s.getDouble("duration"), 1e-9)
        assertEquals(0.5, s.getDouble("volume"), 1e-9)
        assertEquals("Song", s.getJSONObject("meta").getString("title"))
        assertEquals(hash, s.getJSONObject("meta").getString("cover"))
        assertEquals("Album: A", s.getJSONObject("labels").getString("t3"))
    }

    @Test fun aSongYouQueuedThatAlreadyPlayedLeavesYourQueue() {
        val template = """{"trackId":"t1","queue":{"user":["t1","t3","far"],"active":[],"currentId":"t1"}}"""
        val user = JSONObject(ConnectReport.snapshot(template, now())).getJSONObject("queue").getJSONArray("user")
        // t1 is in the window but no longer ahead: gone. t3 is still ahead: kept. "far" is beyond the window: kept
        assertEquals(listOf("t3", "far"), (0 until user.length()).map { user.getString(it) })
    }

    @Test fun worksWithoutATemplate() {
        val s = JSONObject(ConnectReport.snapshot(null, now(playing = false)))
        assertFalse(s.getBoolean("playing"))
        assertEquals("track", s.getJSONObject("source").getString("type"))
        assertEquals(0, s.getJSONArray("history").length())
        assertEquals(0, s.getJSONObject("queue").getJSONArray("user").length())
        assertEquals(0.5, s.getDouble("volume"), 1e-9)
        assertEquals("t2", JSONObject(ConnectReport.snapshot("not json", now())).getString("trackId"))
    }

    @Test fun readsTheHashOfAFileLink() {
        assertEquals(hash, ConnectReport.fileHash("http://pi:47813/api/files/$hash?token=abc"))
        assertNull(ConnectReport.fileHash("https://example.com/cover.jpg"))
        assertNull(ConnectReport.fileHash(null))
    }

    @Test fun thePageCountsAsAsleepAfterSevenQuietSeconds() {
        assertTrue(ConnectReport.pageIsAwake(10_000, 15_000))
        assertFalse(ConnectReport.pageIsAwake(10_000, 18_000))
        assertFalse(ConnectReport.pageIsAwake(0, 1_000)) // never published
    }

    @Test fun readsCommandsAndIgnoresTheRest() {
        fun cmd(c: String) = ConnectReport.parseEvent("""{"type":"command","from":"x","command":$c}""")
        assertTrue(cmd("""{"type":"pause"}""") is ConnectReport.Command.Pause)
        assertTrue(cmd("""{"type":"next"}""") is ConnectReport.Command.Next)
        assertEquals(12.5, (cmd("""{"type":"seek","time":12.5}""") as ConnectReport.Command.Seek).seconds, 0.0)
        assertEquals(1.0, (cmd("""{"type":"volume","value":3}""") as ConnectReport.Command.Volume).value, 0.0)
        assertNull(cmd("""{"type":"transfer","snapshot":{}}"""))
        assertNull(ConnectReport.parseEvent("""{"type":"devices","devices":[]}"""))
        assertNull(ConnectReport.parseEvent("garbage"))
    }

    @Test fun readsServerSentEvents() {
        val got = ArrayList<Pair<String, String>>()
        val p = ConnectReport.SseParser { e, d -> got.add(e to d) }
        listOf(": hello", "event: connect", "data: {\"a\":1}", "", "event: ping", "data: 1", "", "data: loose", "").forEach(p::line)
        assertEquals(listOf("connect" to "{\"a\":1}", "ping" to "1", "message" to "loose"), got)
    }
}
