package app.turbomusic.ui

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.util.LruCache
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.FilterQuality
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.painter.BitmapPainter
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import app.turbomusic.R
import app.turbomusic.core.Core
import app.turbomusic.core.json
import app.turbomusic.core.text
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import turbonzl.kit.Glyph
import turbonzl.kit.LocalPalette

/** Pictures by their hash. The core fetches and keeps the files; here they are made as small as they are shown. */
object Covers {
    private val kept = object : LruCache<String, Bitmap>((Runtime.getRuntime().maxMemory() / 6).toInt()) { override fun sizeOf(key: String, value: Bitmap) = value.byteCount }
    private val few = Dispatchers.IO.limitedParallelism(6)
    /** three sizes, so that a row and a tile share theirs */
    private fun step(px: Int) = if (px <= 170) 170 else if (px <= 420) 420 else 1200
    fun ready(hash: String, px: Int): Bitmap? = kept.get("$hash ${step(px)}")
    suspend fun load(hash: String, px: Int): Bitmap? = ready(hash, px) ?: withContext(few) {
        val most = step(px)
        val path = Core.get("cover", json("id" to hash))?.text("path") ?: return@withContext null
        val size = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeFile(path, size)
        var by = 1
        while (minOf(size.outWidth, size.outHeight) / (by * 2) >= most) by *= 2
        val b = BitmapFactory.decodeFile(path, BitmapFactory.Options().apply { inSampleSize = by }) ?: return@withContext null
        val share = most / minOf(b.width, b.height).toFloat()
        (if (share < 0.8f) Bitmap.createScaledBitmap(b, (b.width * share).toInt().coerceAtLeast(1), (b.height * share).toInt().coerceAtLeast(1), true) else b).also { kept.put("$hash $most", it) }
    }
}

@Composable
fun cover(hash: String?, size: Dp): Bitmap? {
    val px = with(LocalDensity.current) { size.roundToPx() }
    return if (hash == null) null else key(hash) { produceState(Covers.ready(hash, px), hash, px) { if (value == null) value = Covers.load(hash, px) }.value }
}

/** The picture of a thing. An artist's is round, a playlist without its own shows four of its covers. `round`: the corners of the rest. */
@Composable
fun Cover(i: Item, size: Dp, modifier: Modifier = Modifier, round: Dp = minOf(10.dp, size * 0.14f)) {
    val shape = if (i.round) CircleShape else RoundedCornerShape(round)
    Box(modifier.size(size).clip(shape).background(LocalPalette.current.raised.copy(alpha = 0.6f)), contentAlignment = Alignment.Center) {
        if (i.covers.size >= 4) Column { for (two in i.covers.take(4).chunked(2)) Row { for (c in two) Picture(c, size / 2, i) } }
        else Picture(i.cover ?: i.covers.firstOrNull(), size, i)
    }
}
@Composable
private fun Picture(hash: String?, size: Dp, i: Item) = Box(Modifier.size(size), contentAlignment = Alignment.Center) {
    val b = cover(hash, size)
    if (b != null) Image(remember(b) { BitmapPainter(b.asImageBitmap(), filterQuality = FilterQuality.Medium) }, null, Modifier.fillMaxSize(), contentScale = ContentScale.Crop)
    else if (hash == null) Glyph(when (i.kind) { "artist" -> R.drawable.ic_user; "playlist" -> R.drawable.ic_list_music; "era" -> R.drawable.ic_clock; "song" -> R.drawable.ic_music; else -> R.drawable.ic_disc_3 }, null, Modifier.size(size * 0.42f), LocalPalette.current.muted)
}
