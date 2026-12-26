package app.turbomusic

import android.app.Application
import app.turbomusic.core.Core

/** One process: the screens, the player and what the car talks to all share the core opened here. */
class TurboMusic : Application() {
    override fun onCreate() {
        super.onCreate()
        Prefs.open(this)
        Core.start(this)
        Thread { Prefs.tell() }.start()
    }
}
