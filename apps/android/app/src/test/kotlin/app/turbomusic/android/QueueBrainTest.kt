package app.turbomusic.android

import app.turbomusic.android.QueueBrain.Parked
import app.turbomusic.android.QueueBrain.Rule
import app.turbomusic.android.QueueBrain.Src
import app.turbomusic.android.QueueBrain.State
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

class QueueBrainTest {
    private val album = Src("album", "x")

    @Test fun yourQueueGoesBeforeTheList() {
        val s = QueueBrain.advance(State(user = listOf("u1"), active = listOf("a2", "a3"), currentId = "a1"), emptyList(), album)
        assertEquals("u1", s.state.currentId); assertEquals(listOf("a2", "a3"), s.state.active)
    }

    @Test fun theListCarriesOnAndEnds() {
        var s = State(active = listOf("b"), currentId = "a")
        s = QueueBrain.advance(s, emptyList(), album).state
        assertEquals("b", s.currentId)
        assertNull(QueueBrain.advance(s, emptyList(), album).state.currentId)
    }

    @Test fun aRuleBringsInTheSecondSong() {
        val rules = listOf(Rule("a", "z", false))
        val s = QueueBrain.advance(State(active = listOf("a", "b"), currentId = "p"), rules, album).state
        assertEquals("a", s.currentId); assertEquals(listOf("z"), s.user)
        // not twice when z already follows
        val t = QueueBrain.advance(State(active = listOf("a", "z"), currentId = "p"), rules, album).state
        assertEquals(emptyList<String>(), t.user)
    }

    @Test fun anAlbumOnlyRuleIgnoresOtherLists() {
        val rules = listOf(Rule("a", "z", true))
        val s = QueueBrain.advance(State(active = listOf("a"), currentId = "p"), rules, Src("playlist", "x")).state
        assertEquals(emptyList<String>(), s.user)
    }

    @Test fun aParkedLineupCarriesOnAndChangesTheSource() {
        val parked = listOf(Parked(Src("playlist", "pl"), listOf("p1", "p2")))
        val st = QueueBrain.advance(State(currentId = "a", parked = parked), emptyList(), album)
        assertEquals("p1", st.state.currentId); assertEquals(listOf("p2"), st.state.active); assertEquals(Src("playlist", "pl"), st.source)
        assertEquals(emptyList<Parked>(), st.state.parked)
    }

    @Test fun previousPutsTheLeftSongBackInFrontOfTheList() {
        val (s, h) = QueueBrain.back(State(active = listOf("c"), currentId = "b"), listOf("a"), emptyList(), album)!!
        assertEquals("a", s.currentId); assertEquals(listOf("b", "c"), s.active); assertEquals(emptyList<String>(), h)
        assertNull(QueueBrain.back(State(currentId = "b"), emptyList(), emptyList(), album))
    }

    @Test fun aheadSkipsSongsWithoutAudioAndStopsAtPageOnlyOnes() {
        val a = QueueBrain.ahead(State(active = listOf("n1", "dead", "n2", "spot", "n3"), currentId = "c"), emptyList(), album, 10, { it != "dead" }, { it == "spot" })
        assertEquals(listOf("n1", "n2"), a.ids); assertEquals("spot", a.stoppedAt)
    }

    @Test fun aheadIsCapped() {
        val a = QueueBrain.ahead(State(active = (1..50).map { "t$it" }, currentId = "c"), emptyList(), album, 5, { true }, { false })
        assertEquals(listOf("t1", "t2", "t3", "t4", "t5"), a.ids)
    }

    @Test fun stateRoundTripsThroughJson() {
        val s = State(listOf("u"), listOf("a", "b"), "c", listOf(Parked(Src("playlist", null), listOf("p"))))
        assertEquals(s, QueueBrain.stateFrom(JSONObject(QueueBrain.stateJson(s).toString())))
    }
}
