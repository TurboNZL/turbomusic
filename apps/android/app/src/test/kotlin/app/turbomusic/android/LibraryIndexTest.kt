package app.turbomusic.android

import app.turbomusic.android.library.LibraryIndex
import app.turbomusic.android.library.Rec
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LibraryIndexTest {
    private fun rec(table: String, id: String, json: String) = Rec(table, id, JSONObject(json))

    private val small = LibraryIndex(listOf(
        rec("artists", "a1", """{"name":"Isaiah Rashad"}"""),
        rec("artists", "a2", """{"name":"Nobody"}"""),
        rec("albums", "al1", """{"title":"Sun","artistId":"a1"}"""),
        rec("albums", "al2", """{"title":"Empty","artistId":"a2"}"""),
        rec("albums", "al3", """{"title":"Ordered","artistId":"a1"}"""),
        rec("releases", "r1", """{"albumId":"al1","trackIds":["t2","t1"]}"""),
        rec("tracks", "t1", """{"title":"One","artistId":"a1","file":"f1","albums":[{"albumId":"al1"}]}"""),
        rec("tracks", "t2", """{"title":"Two","artistId":"a1","file":"f2","albums":[{"albumId":"al1"}]}"""),
        rec("tracks", "t3", """{"title":"Alone","artistId":"a1","file":"f3"}"""),
        rec("tracks", "t4", """{"title":"No file","artistId":"a2","albums":[{"albumId":"al2"}]}"""),
        rec("tracks", "t5", """{"title":"Later","artistId":"a1","file":"f5","albums":[{"albumId":"al3","order":2}]}"""),
        rec("tracks", "t6", """{"title":"First","artistId":"a1","file":"f6","albums":[{"albumId":"al3","order":1}]}"""),
        rec("playlists", "p1", """{"name":"Drive","trackIds":["t3"]}"""),
    ))

    @Test fun listsWhatCanBePlayed() {
        assertEquals(listOf("Ordered", "Sun"), small.albums().map { it.title })
        assertEquals(listOf("Two", "One"), small.albumTracks("al1").map { it.title }) // the release's order
        assertEquals(listOf("First", "Later"), small.albumTracks("al3").map { it.title }) // each track's own order
        assertEquals(listOf("Isaiah Rashad"), small.artists().map { it.name })
        assertEquals(2, small.artistAlbums("a1").size)
        assertEquals(listOf("Alone"), small.singles().map { it.title })
    }

    @Test fun summaryNamesEverythingAndKeepsToItsLimit() {
        val text = small.summary(2000)
        assertTrue(text, text.contains("Playlists: Drive"))
        assertTrue(text, text.contains("Alone by Isaiah Rashad"))
        assertFalse(text, text.contains("No file"))
        assertTrue(small.summary(120).length <= 120)
    }

    /** Asking for these lists in a loop took longer than TurboDroid Auto waits (5 s), so Gemini never got the library. */
    @Test(timeout = 5000) fun aBigLibraryIsQuick() {
        val records = ArrayList<Rec>()
        for (a in 0 until 400) records.add(rec("artists", "a$a", """{"name":"Artist $a"}"""))
        for (al in 0 until 1500) {
            records.add(rec("albums", "al$al", """{"title":"Album $al","artistId":"a${al % 400}"}"""))
            records.add(rec("releases", "r$al", """{"albumId":"al$al","trackIds":[${(0 until 10).joinToString { "\"t${al * 10 + it}\"" }}]}"""))
        }
        for (t in 0 until 15000) records.add(rec("tracks", "t$t", """{"title":"Song $t","artistId":"a${t / 10 % 400}","file":"f$t","albums":[{"albumId":"al${t / 10}"}]}"""))
        val lib = LibraryIndex(records)
        assertTrue(lib.summary(20_000).length in 15_000..20_000)
        for (artist in lib.artists()) assertTrue(lib.artistAlbums(artist.id).isNotEmpty())
    }
}
