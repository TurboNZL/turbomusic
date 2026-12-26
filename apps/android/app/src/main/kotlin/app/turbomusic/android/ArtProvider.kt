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

/** Decisions of [ArtProvider] that need no Android classes (JVM-testable). */
object ArtPath {
    private val HASH = Regex("[0-9a-f]{64}")
    private val FILE = Regex("/api/files/([0-9a-f]{64})(?:[?#].*)?$")
    fun isHash(s: String) = HASH.matches(s)
    /** the hash in a link to a file on the library server, or null for any other link */
    fun fileHash(link: String): String? = FILE.find(link)?.groupValues?.get(1)
}

/**
 * Android Auto only accepts artwork as a local `content://` (or android.resource) URI, never an http link (developer.android.com/training/cars/media/
 * create-media-browser/media-artwork). A cover on the library server is `content://<authority>/art/<file hash>`; when Auto opens it, this provider downloads
 * the picture once, keeps it in the cache folder and hands the file over.
 *
 * Any app on the phone can open this provider and read the URIs in the player's session. So a URI never holds the link itself (it carries the library
 * token), and the caller never chooses the address (the Cloudflare Access headers would go to it): the address is built here from the hash. A cover from
 * elsewhere is `link/<id>`, and only links this app handed out itself are known by an id.
 */
class ArtProvider : ContentProvider() {
    override fun onCreate() = true

    override fun openFile(uri: Uri, mode: String): ParcelFileDescriptor {
        val ctx = context ?: throw FileNotFoundException("no context")
        val prefs = ServerPrefs(ctx)
        val (kind, key) = uri.pathSegments.takeIf { it.size == 2 } ?: throw FileNotFoundException("no picture")
        val url = when {
            kind == "art" && ArtPath.isHash(key) -> "${prefs.serverUrl}/api/files/$key?token=${prefs.token}"
            kind == "link" -> links[key]
            else -> null
        } ?: throw FileNotFoundException("no picture")
        val dir = File(ctx.cacheDir, "art").apply { mkdirs() }
        val file = File(dir, key)
        if (!file.exists() || file.length() == 0L) {
            val tmp = File(dir, file.name + ".part")
            try {
                val c = URL(url).openConnection() as HttpURLConnection
                c.connectTimeout = 8000; c.readTimeout = 15000
                if (AccessRoute.isServerRequest(prefs.serverUrl, url)) prefs.accessHeaders().forEach { (k, v) -> c.setRequestProperty(k, v) }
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

        /** covers that are not on the library server, by the id in their URI (the newest 200) */
        private val links: MutableMap<String, String> = java.util.Collections.synchronizedMap(object : LinkedHashMap<String, String>() {
            override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, String>?) = size > 200
        })

        /** The URI to hand Android Auto for a cover link; a link that already is a content URI is kept. */
        fun uri(link: String?): Uri? {
            if (link.isNullOrEmpty()) return null
            if (link.startsWith("content://")) {
                val u = Uri.parse(link)
                // saved by an older version, with the whole link inside
                return if (u.authority == AUTHORITY && u.getQueryParameter("u") != null) uri(u.getQueryParameter("u")) else u
            }
            val hash = ArtPath.fileHash(link)
            val base = Uri.Builder().scheme("content").authority(AUTHORITY)
            if (hash != null) return base.appendPath("art").appendPath(hash).build()
            val id = sha1(link)
            links[id] = link
            return base.appendPath("link").appendPath(id).build()
        }
    }
}
