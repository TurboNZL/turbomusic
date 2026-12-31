package app.turbomusic.android

import android.content.Context

/**
 * TurboDroid Auto (the voice assistant, a TurboSuite app) can be the car's player: it mirrors this app's session (title, cover,
 * buttons) and adds a talk button. While it is installed, and the setting is on, this app's browse tree is refused to Android Auto so the
 * car does not list two players. The phone notification, lock screen, Bluetooth and the voice hooks keep using the same session.
 * Only the package name is checked (it is unique on a device, nothing else can claim it). Contract: TurboDroid Auto's docs/turbosuite-hooks.md.
 */
object CarHide {
    const val DROID_AUTO = "turbonzl.turbodroidauto.android"
    private val CAR_PACKAGES = setOf("com.google.android.projection.gearhead", "com.google.android.gms", "com.google.android.apps.automotive.templates.host")

    fun available(context: Context): Boolean = try {
        context.packageManager.getPackageInfo(DROID_AUTO, 0); true
    } catch (_: Exception) { false }

    fun hides(context: Context, callerPackage: String): Boolean =
        callerPackage in CAR_PACKAGES && when (Pairing.mode(context)) {
            Pairing.INSTEAD -> true
            Pairing.INSIDE -> false
            else -> ServerPrefs(context).hideFromCar && available(context)
        }
}
