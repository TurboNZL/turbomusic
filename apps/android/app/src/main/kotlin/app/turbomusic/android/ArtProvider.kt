package app.turbomusic.android

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.net.Uri
import android.os.ParcelFileDescriptor
import java.io.File
import java.io.FileNotFoundException
import java.net.HttpURLConnection
import java.net.URL
import java.security.MessageDigest

/**
 * Android Auto only accepts artwork as a local `content://` (or android.resource) URI, never an http link (developer.android.com/training/cars/media/
 * create-media-browser/media-artwork). Every cover link is wrapped as `content://<authority>/art?u=<link>`; when Auto opens it, this provider downloads the
 * picture once (with the server's access headers), keeps it in the cache folder and hands the file over.
 */
class ArtProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val url = uri.getQueryParameter("u") ?: throw FileNotFoundException("no link")
        val ctx = context ?: throw FileNotFoundException("no context")
        val dir = File(ctx.cacheDir, "art").apply { mkdirs() }
        val file = File(dir, sha1(url))
        if (!file.exists() || file.length() == 0L) {
            val tmp = File(dir, file.name + ".part")
            try {
                val c = URL(url).openConnection() as HttpURLConnection
                c.connectTimeout = 8000; c.readTimeout = 15000
                ServerPrefs(ctx).accessHeaders().forEach { (k, v) -> c.setRequestProperty(k, v) }
                if (c.responseCode !in 200..299) throw FileNotFoundException("HTTP ${c.responseCode}")
                c.inputStream.use { input -> tmp.outputStream().use { input.copyTo(it) } }
                c.disconnect()
                if (!tmp.renameTo(file)) throw FileNotFoundException("could not store")
            } catch (e: FileNotFoundException) { tmp.delete(); throw e } catch (e: Exception) { tmp.delete(); throw FileNotFoundException(e.message) }
        }
        return ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY)
    }

    override fun getType(uri: Uri): String = "image/jpeg"
    override fun query(uri: Uri, projection: Array<String>?, selection: String?, selectionArgs: Array<String>?, sortOrder: String?): Cursor? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<String>?) = 0

    companion object {
        private const val AUTHORITY = "app.turbomusic.android.art"
        private fun sha1(s: String) = MessageDigest.getInstance("SHA-1").digest(s.toByteArray()).joinToString("") { "%02x".format(it) }

        /** The URI to hand Android Auto for a cover link; a link that already is a content URI is kept. */
        fun uri(link: String?): Uri? {
            if (link.isNullOrEmpty()) return null
            if (link.startsWith("content://")) return Uri.parse(link)
            return Uri.Builder().scheme("content").authority(AUTHORITY).path("art").appendQueryParameter("u", link).build()
        }
    }
}
