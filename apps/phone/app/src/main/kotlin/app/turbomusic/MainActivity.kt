package app.turbomusic

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.viewModels
import app.turbomusic.play.Deck
import app.turbomusic.play.Taste
import app.turbomusic.ui.App
import app.turbomusic.ui.Store

class MainActivity : ComponentActivity() {
    private val store: Store by viewModels()
    private val ask = registerForActivityResult(ActivityResultContracts.RequestPermission()) { }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        if (savedInstanceState == null) follow(intent)
        setContent { App(store) }
        // the player's notification, once there is something to play
        if (savedInstanceState == null && Build.VERSION.SDK_INT >= 33 && store.status.paired) ask.launch(Manifest.permission.POST_NOTIFICATIONS)
    }
    override fun onNewIntent(intent: Intent) { super.onNewIntent(intent); follow(intent) }
    private fun follow(intent: Intent) { if (intent.action == Intent.ACTION_SEND) intent.getStringExtra(Intent.EXTRA_TEXT)?.takeIf { "CUR1-" in it }?.let { store.offered = it } }

    override fun onStart() { super.onStart(); Deck.open(this); Deck.seen(true); store.sync() }
    override fun onStop() { super.onStop(); if (!isChangingConfigurations) { Taste.stop(); Deck.seen(false) } }
}
