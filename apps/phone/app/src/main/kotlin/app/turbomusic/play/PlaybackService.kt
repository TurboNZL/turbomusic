package app.turbomusic.play

import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.net.Uri
import android.os.Bundle
import android.util.LruCache
import androidx.annotation.OptIn
import androidx.media3.common.AudioAttributes
import androidx.media3.common.C
import androidx.media3.common.ForwardingPlayer
import androidx.media3.common.MediaItem
import androidx.media3.common.MediaMetadata
import androidx.media3.common.PlaybackException
import androidx.media3.common.Player
import androidx.media3.common.util.BitmapLoader
import androidx.media3.common.util.UnstableApi
import androidx.media3.database.StandaloneDatabaseProvider
import androidx.media3.datasource.DataSourceBitmapLoader
import androidx.media3.datasource.cache.LeastRecentlyUsedCacheEvictor
import androidx.media3.datasource.cache.SimpleCache
import androidx.media3.exoplayer.DefaultLoadControl
import androidx.media3.exoplayer.ExoPlayer
import androidx.media3.exoplayer.source.DefaultMediaSourceFactory
import androidx.media3.session.DefaultMediaNotificationProvider
import androidx.media3.session.LibraryResult
import androidx.media3.session.MediaConstants
import androidx.media3.session.MediaLibraryService
import androidx.media3.session.MediaSession
import androidx.media3.session.SessionCommand
import androidx.media3.session.SessionResult
import app.turbomusic.MainActivity
import app.turbomusic.Prefs
import app.turbomusic.R
import app.turbomusic.core.Core
import app.turbomusic.core.each
import app.turbomusic.core.json
import app.turbomusic.core.text
import com.google.common.collect.ImmutableList
import com.google.common.util.concurrent.FutureCallback
import com.google.common.util.concurrent.Futures
import com.google.common.util.concurrent.ListenableFuture
import com.google.common.util.concurrent.MoreExecutors
import com.google.common.util.concurrent.SettableFuture
import java.io.File
import java.util.concurrent.Executors
import org.json.JSONObject

/**
 * The player. It lives without a screen: the notification, the lock screen, headsets, Bluetooth and the car talk to it through Media3. How it behaves is taken
 * over from today's app (apps/android), where each of these choices came from something that went wrong on the owner's phone or in the car.
 */
@OptIn(UnstableApi::class)
class PlaybackService : MediaLibraryService() {
    private var session: MediaLibrarySession? = null
    private var pairingWatch: android.content.BroadcastReceiver? = null
    private var cache: SimpleCache? = null
    private var focus: FocusKeeper? = null
    private var blend: Blend? = null
    private val io = Executors.newSingleThreadExecutor()

    override fun onCreate() {
        super.onCreate()
        // what was played lately stays for a while: playing it again, or jumping back in it, downloads nothing
        val kept = SimpleCache(File(cacheDir, "audio"), LeastRecentlyUsedCacheEvictor(512L * 1024 * 1024), StandaloneDatabaseProvider(this)).also { cache = it }
        val keeper = FocusKeeper(this).also { focus = it }
        val made = { n: Int -> build(kept, n) }
        val player = made(0)
        var others = 0
        val errors = object : Player.Listener {
            private var failures = 0
            override fun onIsPlayingChanged(isPlaying: Boolean) { if (isPlaying) failures = 0 }
            // A song that cannot be loaded must not end the music: once more, then on to the next one, and only after three it says so.
            override fun onPlayerError(error: PlaybackException) {
                val p = blend?.front ?: return
                failures++
                if (failures > 3) { Deck.trouble = "This song cannot be played: ${error.cause?.message ?: error.errorCodeName}"; return }
                if (failures > 1 && p.hasNextMediaItem()) p.seekToNextMediaItem()
                p.prepare(); p.play()
            }
        }
        keeper.watch(player)
        player.addListener(Deck.listener)
        player.addListener(errors)
        // the other player takes over: everything that listened to the first one now listens to it
        blend = Blend(player, { made(++others) }, { keeper.level }) { old, front, heard ->
            old.removeListener(Deck.listener); old.removeListener(errors)
            keeper.watch(front)
            front.addListener(errors)
            session?.player = Offered(front)
            Deck.blended(old, front, heard)
            front.addListener(Deck.listener)
        }
        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP), PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
        setMediaNotificationProvider(DefaultMediaNotificationProvider.Builder(this).build().also { it.setSmallIcon(R.drawable.ic_stat_turbomusic) })
        // the car keeps the places of Previous and Next free instead of filling them with other buttons
        val reserved = Bundle().apply { putBoolean(MediaConstants.EXTRAS_KEY_SLOT_RESERVATION_SEEK_TO_PREV, true); putBoolean(MediaConstants.EXTRAS_KEY_SLOT_RESERVATION_SEEK_TO_NEXT, true) }
        session = MediaLibrarySession.Builder(this, Offered(player), Callback()).setSessionExtras(reserved).setSessionActivity(open).setBitmapLoader(Pictures(this)).build()
        Deck.hold(this)
        Deck.player = player
        pairingWatch = Pairing.watch(this) { paired() }
        session?.setCustomLayout(Pairing.buttons(Pairing.mode(this)))
    }

    private fun build(kept: SimpleCache, stream: Int): ExoPlayer = ExoPlayer.Builder(this, ShapedRenderers(this, stream))
        // Sound after 0.7 s of music instead of ExoPlayer's 2.5 s, which over a tunnel was the wait after a tap. The long buffers have the next song ready.
        .setLoadControl(DefaultLoadControl.Builder().setBufferDurationsMs(20_000, 60_000, 700, 2_000).setPrioritizeTimeOverSizeThresholds(true).build())
        .setMediaSourceFactory(DefaultMediaSourceFactory(SoundSource.Factory(this, kept)))
        // the audio focus is FocusKeeper's: Play has to work during a call too
        .setAudioAttributes(AudioAttributes.Builder().setContentType(C.AUDIO_CONTENT_TYPE_MUSIC).setUsage(C.USAGE_MEDIA).build(), false)
        .setHandleAudioBecomingNoisy(true)
        // without this the music stopped now and then in a pocket or in the car
        .setWakeMode(C.WAKE_MODE_NETWORK)
        .build()

    /** Next and Previous are always offered, and steps of ten seconds never: the car would draw those instead. Play works with nothing loaded yet. */
    private class Offered(player: Player) : ForwardingPlayer(player) {
        private val always = intArrayOf(COMMAND_SEEK_TO_NEXT, COMMAND_SEEK_TO_NEXT_MEDIA_ITEM, COMMAND_SEEK_TO_PREVIOUS, COMMAND_SEEK_TO_PREVIOUS_MEDIA_ITEM)
        private val never = intArrayOf(COMMAND_SEEK_BACK, COMMAND_SEEK_FORWARD)
        override fun getAvailableCommands(): Player.Commands = super.getAvailableCommands().buildUpon().addAll(*always).removeAll(*never).build()
        override fun isCommandAvailable(command: Int) = if (command in never) false else command in always || super.isCommandAvailable(command)
        override fun play() = if (mediaItemCount == 0) Deck.resume() else super.play()
    }

    /** TurboSuite's choice changed: the Talk button comes or goes, and the car asks for the library again. */
    private fun paired() {
        val s = session ?: return
        s.setCustomLayout(Pairing.buttons(Pairing.mode(this)))
        s.notifyChildrenChanged("root", Int.MAX_VALUE, null)
    }

    override fun onGetSession(controllerInfo: MediaSession.ControllerInfo): MediaLibrarySession? = session

    override fun onDestroy() {
        Deck.keep()
        Deck.player = null
        pairingWatch?.let { unregisterReceiver(it) }
        session?.release()
        session = null
        blend?.release()
        blend = null
        focus?.release()
        cache?.release()
        io.shutdown()
        super.onDestroy()
    }

    // ids are the core's (`library::voice`): "root", "albums", "album/<id>" …, and for a song "t/<song>/<where from>"
    private fun item(o: JSONObject): MediaItem {
        val song = o.optBoolean("play")
        val type = if (song) MediaMetadata.MEDIA_TYPE_MUSIC else when (o.optString("kind")) { "album" -> MediaMetadata.MEDIA_TYPE_ALBUM; "playlist" -> MediaMetadata.MEDIA_TYPE_PLAYLIST; else -> MediaMetadata.MEDIA_TYPE_FOLDER_MIXED }
        return MediaItem.Builder().setMediaId(o.optString("id")).setMediaMetadata(MediaMetadata.Builder().setTitle(o.optString("title")).setArtist(o.text("sub")).setAlbumTitle(o.text("album"))
            .setIsBrowsable(!song).setIsPlayable(song).setMediaType(type).setArtworkUri(ArtProvider.uri(o.text("cover"))).build()).build()
    }
    private fun <T> later(work: () -> T): ListenableFuture<T> { val f = SettableFuture.create<T>(); io.execute { try { f.set(work()) } catch (e: Throwable) { f.setException(e) } }; return f }
    /** The car may ask in the first second after a start: the saved library is on its way then. */
    private fun ready() { for (i in 0 until 80) { val s = Core.get("status"); if (s == null || s.optBoolean("here") || !s.optBoolean("paired")) return; Thread.sleep(100) } }

    private inner class Callback : MediaLibrarySession.Callback {
        override fun onConnect(session: MediaSession, controller: MediaSession.ControllerInfo): MediaSession.ConnectionResult =
            MediaSession.ConnectionResult.AcceptedResultBuilder(session)
                .setAvailableSessionCommands(MediaSession.ConnectionResult.DEFAULT_SESSION_AND_LIBRARY_COMMANDS.buildUpon().add(Pairing.TALK).build())
                .build()

        override fun onCustomCommand(session: MediaSession, controller: MediaSession.ControllerInfo, customCommand: SessionCommand, args: Bundle): ListenableFuture<SessionResult> {
            if (customCommand.customAction != Pairing.TALK.customAction) return Futures.immediateFuture(SessionResult(SessionResult.RESULT_ERROR_NOT_SUPPORTED))
            // only the car's screen and the phone's own media controls press it, and only while TurboSuite has it switched on
            if (!Pairing.mayTalk(this@PlaybackService, controller.packageName)) return Futures.immediateFuture(SessionResult(SessionResult.RESULT_ERROR_PERMISSION_DENIED))
            Pairing.talk(this@PlaybackService)
            return Futures.immediateFuture(SessionResult(SessionResult.RESULT_SUCCESS))
        }

        override fun onGetLibraryRoot(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, params: LibraryParams?): ListenableFuture<LibraryResult<MediaItem>> =
            if (CarHide.hides(this@PlaybackService, browser.packageName)) Futures.immediateFuture(LibraryResult.ofError(LibraryResult.RESULT_ERROR_NOT_SUPPORTED))
            else Futures.immediateFuture(LibraryResult.ofItem(item(json("id" to "root", "title" to "TurboMusic")), params))

        override fun onGetChildren(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, parentId: String, page: Int, pageSize: Int, params: LibraryParams?): ListenableFuture<LibraryResult<ImmutableList<MediaItem>>> = later {
            ready()
            val all = Core.list("car.children", json("id" to parentId))
            if (all == null) LibraryResult.ofError(LibraryResult.RESULT_ERROR_BAD_VALUE)
            else LibraryResult.ofItemList(ImmutableList.copyOf(all.each(::item).drop((page.toLong() * pageSize).coerceAtMost(Int.MAX_VALUE.toLong()).toInt()).take(pageSize)), params)
        }

        override fun onGetItem(session: MediaLibrarySession, browser: MediaSession.ControllerInfo, mediaId: String): ListenableFuture<LibraryResult<MediaItem>> = later {
            ready()
            val one = if (mediaId.startsWith("t/")) Core.get("car.children", json("id" to mediaId)) else json("id" to mediaId, "title" to mediaId)
            if (one == null) LibraryResult.ofError(LibraryResult.RESULT_ERROR_BAD_VALUE) else LibraryResult.ofItem(item(one), null)
        }

        /** The car or a headset pressed Play with nothing loaded: go on with what was on last. */
        override fun onPlaybackResumption(mediaSession: MediaSession, controller: MediaSession.ControllerInfo): ListenableFuture<MediaSession.MediaItemsWithStartPosition> =
            Futures.transform(later { ready() }.let { Futures.transformAsync(it, { Deck.ask("window", JSONObject()) }, mainExecutor) }, { w -> if (w.optJSONArray("items")?.length() == 0) throw UnsupportedOperationException("nothing played yet") else placed(w) }, mainExecutor)

        /** Another app (the car, TurboDroid Auto) starts a song: the rest of the album or playlist it was found in comes after it. */
        override fun onSetMediaItems(mediaSession: MediaSession, controller: MediaSession.ControllerInfo, mediaItems: MutableList<MediaItem>, startIndex: Int, startPositionMs: Long): ListenableFuture<MediaSession.MediaItemsWithStartPosition> {
            val asked = mediaItems.getOrNull(startIndex.coerceAtLeast(0)) ?: mediaItems.firstOrNull() ?: return Futures.immediateFailedFuture(UnsupportedOperationException("nothing to play"))
            val said = asked.requestMetadata.searchQuery
            val id = later { ready(); if (said.isNullOrBlank()) asked.mediaId else Core.get("car.find", json("said" to said))?.optString("id") ?: throw NoSuchElementException(said) }
            return Futures.transform(Futures.transformAsync(id, { Deck.ask("car.play", json("id" to it)) }, mainExecutor), { placed(it.getJSONObject("window")) }, mainExecutor)
        }
        private fun placed(w: JSONObject) = MediaSession.MediaItemsWithStartPosition(Deck.items(w), w.optInt("at"), (w.optDouble("from", 0.0) * 1000).toLong())
    }

    /** Covers for the notification and the lock screen, remembering the last few: the same song is announced several times. One that failed is tried again. */
    private class Pictures(context: Context) : BitmapLoader {
        private val inner = DataSourceBitmapLoader(context)
        private val kept = LruCache<Uri, ListenableFuture<Bitmap>>(12)
        override fun supportsMimeType(mimeType: String) = inner.supportsMimeType(mimeType)
        override fun decodeBitmap(data: ByteArray) = inner.decodeBitmap(data)
        override fun loadBitmap(uri: Uri): ListenableFuture<Bitmap> = synchronized(kept) {
            kept.get(uri)?.takeIf { !it.isCancelled } ?: inner.loadBitmap(uri).also { f ->
                kept.put(uri, f)
                Futures.addCallback(f, object : FutureCallback<Bitmap> { override fun onSuccess(result: Bitmap?) {}; override fun onFailure(t: Throwable) { synchronized(kept) { if (kept.get(uri) === f) kept.remove(uri) } } }, MoreExecutors.directExecutor())
            }
        }
    }
}

/**
 * TurboDroid Auto can be the player in the car: it shows this app's session with a button to talk. While it is installed and the setting is on, the car is not
 * offered this player as well. The phone, Bluetooth and the voice commands are not touched by it. Contract: TurboDroid Auto's docs/turbosuite-hooks.md.
 */
object CarHide {
    private const val DROID_AUTO = "turbonzl.turbodroidauto.android"
    private val CAR = setOf("com.google.android.projection.gearhead", "com.google.android.gms", "com.google.android.apps.automotive.templates.host")
    fun available(context: Context) = runCatching { context.packageManager.getPackageInfo(DROID_AUTO, 0) }.isSuccess
    fun hides(context: Context, caller: String) = caller in CAR && when (Pairing.mode(context)) {
        Pairing.INSTEAD -> true
        Pairing.INSIDE -> false
        else -> Prefs.hideFromCar && available(context)
    }
}
