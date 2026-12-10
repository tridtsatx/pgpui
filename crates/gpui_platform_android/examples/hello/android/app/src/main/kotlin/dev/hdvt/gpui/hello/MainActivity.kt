package dev.hdvt.gpui.hello

import android.content.Intent
import android.content.pm.ActivityInfo
import android.os.Bundle
import com.google.androidgamesdk.GameActivity

/**
 * The whole Kotlin side of the spike. GameActivity loads the library named by the
 * `android.app.lib_name` meta-data and runs the Rust `android_main` on its own thread; platform
 * connectors (clipboard, IME bridge, pickers, notifications, keystore) will live next to this class.
 */
class MainActivity : GameActivity() {
    companion object {
        init {
            System.loadLibrary("gpui_android_hello")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        applyOrientationExtra(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        applyOrientationExtra(intent)
    }

    // Test hook: `adb shell am start -n dev.hdvt.gpui.hello/.MainActivity --es orientation landscape`
    // rotates this app without touching the device's rotation settings.
    private fun applyOrientationExtra(intent: Intent?) {
        requestedOrientation = when (intent?.getStringExtra("orientation")) {
            "landscape" -> ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
            "portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            else -> return
        }
    }
}
