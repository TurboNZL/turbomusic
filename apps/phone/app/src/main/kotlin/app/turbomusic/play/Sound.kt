package app.turbomusic.play

import android.content.ContentProvider
import android.content.ContentValues
import android.content.Context
import android.net.ConnectivityManager
import android.net.Uri
import android.os.ParcelFileDescriptor
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.datasource.DefaultHttpDataSource
import androidx.media3.datasource.FileDataSource
import androidx.media3.datasource.ResolvingDataSource
import androidx.media3.datasource.TransferListener
import androidx.media3.datasource.cache.CacheDataSource
import androidx.media3.datasource.cache.SimpleCache
import app.turbomusic.BuildConfig
import app.turbomusic.Prefs
import app.turbomusic.core.Core
import app.turbomusic.core.json
import app.turbomusic.core.text
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException

/**
 * Where the sound of a song comes from: the copy on this phone, else what was played lately, else the server. It is asked when the song is opened, not when it
 * is put in the queue, so a copy made meanwhile, another server or a new key count at once.
 */
@UnstableApi
class SoundSource(private val context: Context, private val stream: DataSource, private val here: DataSource) : DataSource {
    private var on = here

    override fun open(spec: DataSpec): Long {
        val hash = spec.uri.lastPathSegment ?: throw IOException("no file")
        val path = Core.get("file", json("id" to hash, "stream" to (!Prefs.localFirst && online())))?.text("path")
        on = if (path != null) here else stream
        return on.open(if (path != null) spec.withUri(Uri.fromFile(File(path))) else spec)
    }
    private fun online() = context.getSystemService(ConnectivityManager::class.java)?.activeNetwork != null
    override fun read(buffer: ByteArray, offset: Int, length: Int) = on.read(buffer, offset, length)
    override fun addTransferListener(listener: TransferListener) { stream.addTransferListener(listener); here.addTransferListener(listener) }
    override fun getUri(): Uri? = on.uri
    override fun getResponseHeaders(): Map<String, List<String>> = on.responseHeaders
    override fun close() = on.close()

    class Factory(private val context: Context, cache: SimpleCache?) : DataSource.Factory {
        private val http = DefaultHttpDataSource.Factory().setAllowCrossProtocolRedirects(true).setConnectTimeoutMs(10_000).setReadTimeoutMs(20_000)
        private val server = ResolvingDataSource.Factory(http) { spec ->
            val at = Core.get("file", json("id" to spec.uri.lastPathSegment, "stream" to true)) ?: throw IOException("not connected to a server")
            val headers = at.optJSONObject("headers")
            spec.buildUpon().setUri(at.optString("url")).setHttpRequestHeaders(headers?.keys()?.asSequence()?.associateWith { headers.getString(it) }.orEmpty()).build()
        }
        private val cached = if (cache == null) server else CacheDataSource.Factory().setCache(cache).setUpstreamDataSourceFactory(server).setFlags(CacheDataSource.FLAG_IGNORE_CACHE_ON_ERROR)
        override fun createDataSource(): DataSource = SoundSource(context, cached.createDataSource(), FileDataSource())
    }
    companion object { fun uri(file: String): Uri = Uri.Builder().scheme("turbomusic").authority("sound").appendPath(file).build() }
}

/**
 * Covers for whoever may only read `content://` addresses: Android Auto, and the notification. An address names a picture of the library and nothing else, so
 * another app cannot make this one fetch something for it.
 */
class ArtProvider : ContentProvider() {
    override fun onCreate() = true
    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val hash = uri.lastPathSegment?.takeIf { HASH.matches(it) } ?: throw FileNotFoundException()
        val path = Core.get("cover", json("id" to hash))?.text("path") ?: throw FileNotFoundException()
        return ParcelFileDescriptor.open(File(path), ParcelFileDescriptor.MODE_READ_ONLY)
    }
    override fun getType(uri: Uri) = "image/jpeg"
    override fun query(uri: Uri, projection: Array<String>?, selection: String?, selectionArgs: Array<String>?, sortOrder: String?) = null
    override fun insert(uri: Uri, values: ContentValues?) = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<String>?) = 0
    companion object {
        private val HASH = Regex("[0-9a-f]{64}")
        fun uri(hash: String?): Uri? = hash?.let { Uri.Builder().scheme("content").authority(BuildConfig.APPLICATION_ID + ".art").appendPath(it).build() }
    }
}
