package app.turbomusic.android

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class ArtPathTest {
    private val hash = "0123456789abcdef".repeat(4)

    @Test fun onlyTheHashLeavesTheApp() {
        assertEquals(hash, ArtPath.fileHash("https://m.example.com/api/files/$hash?token=secret"))
        assertEquals(hash, ArtPath.fileHash("http://127.0.0.1:47813/api/files/$hash"))
        assertNull(ArtPath.fileHash("https://i.example.com/cover.jpg"))
        assertNull(ArtPath.fileHash("https://m.example.com/api/files/${hash}0?token=secret"))
    }

    @Test fun nothingButAHashIsAnAddress() {
        assertTrue(ArtPath.isHash(hash))
        for (bad in listOf("", "../$hash", "$hash?x=1", "https://evil.example", hash.uppercase(), hash.drop(1))) assertFalse(bad, ArtPath.isHash(bad))
    }
}
