package app.turbomusic.play

import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.ServiceConnection
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import androidx.media3.session.CommandButton
import androidx.media3.session.SessionCommand
import com.google.common.collect.ImmutableList
import java.security.MessageDigest
import app.turbomusic.R

/**
 * Sharing the car with TurboSuite: the user picks a mode there and this app follows it (TurboSuite's docs/PAIRING.md).
 * "inside": the car screen gets a Talk button. "instead": this app offers the car nothing, TurboSuite's screen plays its session.
 */
object Pairing {
    const val OFF = "off"
    const val INSIDE = "inside"
    const val INSTEAD = "instead"
    private const val SUITE = "turbonzl.turbodroidauto.android"
    private const val SUITE_KEY = "5039379be5058a5ed1c1299b79ecf2304efda0e1fe75e8e62d91d656f5a11364"
    private const val CHANGED = "turbonzl.suite.PAIRING_CHANGED"
    val TALK = SessionCommand("turbonzl.pairing.TALK", Bundle.EMPTY)

    /** What TurboSuite says. No answer, or an answer from anything but the real TurboSuite, is "off". */
    fun mode(context: Context): String = runCatching {
        val pm = context.packageManager
        val authority = "$SUITE.pairing"
        if (pm.resolveContentProvider(authority, 0)?.packageName != SUITE || !signed(pm)) return OFF
        context.contentResolver.query(Uri.parse("content://$authority"), null, null, null, null)?.use { c ->
            val at = c.getColumnIndex("mode")
            if (at >= 0 && c.moveToFirst()) c.getString(at) else null
        }?.takeIf { it == INSIDE || it == INSTEAD } ?: OFF
    }.getOrDefault(OFF)

    private val PRESSERS = setOf("com.google.android.projection.gearhead", "com.google.android.gms", "com.google.android.apps.automotive.templates.host", "com.android.systemui")
    fun mayTalk(context: Context, caller: String) = (caller == context.packageName || caller in PRESSERS) && mode(context) == INSIDE

    private fun signed(pm: PackageManager) = pm.getPackageInfo(SUITE, PackageManager.GET_SIGNING_CERTIFICATES).signingInfo?.apkContentsSigners.orEmpty()
        .any { s -> MessageDigest.getInstance("SHA-256").digest(s.toByteArray()).joinToString("") { "%02x".format(it) } == SUITE_KEY }

    /** The session's extra buttons: Talk, when paired "inside". */
    fun buttons(mode: String): ImmutableList<CommandButton> = if (mode != INSIDE) ImmutableList.of() else ImmutableList.of(
        CommandButton.Builder(CommandButton.ICON_UNDEFINED).setDisplayName("Talk").setIconResId(R.drawable.ic_talk).setSessionCommand(TALK).build())

    /** Calls [changed] when TurboSuite says the choice has changed (the message carries nothing: the mode is read again). */
    fun watch(context: Context, changed: () -> Unit): BroadcastReceiver {
        val receiver = object : BroadcastReceiver() { override fun onReceive(c: Context, intent: Intent) = changed() }
        val filter = IntentFilter(CHANGED)
        if (Build.VERSION.SDK_INT >= 33) context.registerReceiver(receiver, filter, Context.RECEIVER_EXPORTED) else context.registerReceiver(receiver, filter)
        return receiver
    }

    /** Asks TurboSuite to listen. The binding lends it the microphone Android Auto allows this app, so it is held while it listens. */
    fun talk(context: Context) {
        val app = context.applicationContext
        val main = Handler(Looper.getMainLooper())
        val link = object : ServiceConnection {
            override fun onServiceConnected(name: ComponentName, service: IBinder) {
                runCatching { Messenger(service).send(Message.obtain(null, 1).apply { replyTo = Messenger(Handler(Looper.getMainLooper())) }) }
            }
            override fun onServiceDisconnected(name: ComponentName) {}
        }
        runCatching { app.bindService(Intent("turbonzl.suite.PAIRING").setPackage(SUITE), link, Context.BIND_AUTO_CREATE or Context.BIND_INCLUDE_CAPABILITIES) }
        main.postDelayed({ runCatching { app.unbindService(link) } }, 10_000)
    }
}
