package app.turbomusic.android

import android.content.Context
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.Player
import androidx.media3.session.MediaSession
import org.json.JSONArray
import org.json.JSONObject

/**
 * Remembers what the player was playing (the queue, the song and the position) so that Android Auto, a Bluetooth headset or the
 * notification can start it again without the app's page being open: the service answers `onPlaybackResumption` from here.
 * A window of at most 60 songs around the current one is kept; they already carry their stream links.
 */
class ResumeStore(ctx: Context) {
    private val prefs = ctx.getSharedPreferences("resume", Context.MODE_PRIVATE)

    fun save(player: Player) {
        val count = player.mediaItemCount
        if (count == 0) return
        val current = player.currentMediaItemIndex
        val start = maxOf(0, current - 5)
        val end = minOf(count, start + 60)
        val items = JSONArray()
        var index = 0
        for (i in start until end) {
            val item = player.getMediaItemAt(i)
            val uri = item.localConfiguration?.uri?.toString() ?: continue
            if (i == current) index = items.length()
            val md = item.mediaMetadata
            items.put(JSONObject().put("id", item.mediaId).put("uri", uri).put("key", item.localConfiguration?.customCacheKey ?: "")
                .put("title", md.title?.toString() ?: "").put("artist", md.artist?.toString() ?: "").put("album", md.albumTitle?.toString() ?: "")
                .put("art", md.artworkUri?.toString() ?: ""))
        }
        if (items.length() == 0) return
        prefs.edit().putString("items", items.toString()).putInt("index", index).putLong("position", player.currentPosition.coerceAtLeast(0)).apply()
    }

    fun load(): MediaSession.MediaItemsWithStartPosition? {
        val raw = prefs.getString("items", null) ?: return null
        return try {
            val a = JSONArray(raw)
            val items = (0 until a.length()).map { i ->
                val o = a.getJSONObject(i)
                val builder = MediaItem.Builder().setMediaId(o.getString("id")).setUri(o.getString("uri"))
                o.optString("key").takeIf { it.isNotEmpty() }?.let { builder.setCustomCacheKey(it) }
                val md = MediaMetadata.Builder().setTitle(o.optString("title")).setArtist(o.optString("artist")).setAlbumTitle(o.optString("album"))
                    .setIsPlayable(true).setIsBrowsable(false).setMediaType(MediaMetadata.MEDIA_TYPE_MUSIC)
                o.optString("art").takeIf { it.isNotEmpty() }?.let { md.setArtworkUri(android.net.Uri.parse(it)) }
                builder.setMediaMetadata(md.build()).build()
            }
            if (items.isEmpty()) null
            else MediaSession.MediaItemsWithStartPosition(items, prefs.getInt("index", 0).coerceIn(0, items.size - 1), prefs.getLong("position", 0L))
        } catch (e: Exception) { null }
    }
}
