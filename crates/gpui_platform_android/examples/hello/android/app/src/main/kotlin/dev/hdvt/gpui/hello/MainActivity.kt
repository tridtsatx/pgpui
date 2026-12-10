package dev.hdvt.gpui.hello

import android.content.Intent
import android.content.pm.ActivityInfo
import android.os.Bundle
import dev.hdvt.gpui.GpuiActivity

/**
 * The whole Kotlin side of the hello app. GameActivity loads the library named by the
 * `android.app.lib_name` meta-data and runs the Rust `android_main` on its own thread; the
 * clipboard, insets and text input are reached from Rust (see `gpui_android`).
 *
 * The intent extras below are test hooks, so the app can be driven with `adb shell am start`
 * without touching any device setting.
 */
class MainActivity : GpuiActivity() {
    companion object {
        init {
            System.loadLibrary("gpui_android_hello")
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        applyTestExtras(intent)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        applyTestExtras(intent)
    }

    // `--es orientation landscape|portrait` rotates this app only.
    // `--es ime_commit TEXT` / `--es ime_compose TEXT` / `--ez ime_finish true` act as the soft
    // keyboard would (commitText, setComposingText, finishComposingText) on the IME connection of
    // the focused field, which is how Cyrillic and composition are exercised without typing on
    // the real keyboard.
    private fun applyTestExtras(intent: Intent?) {
        requestedOrientation = when (intent?.getStringExtra("orientation")) {
            "landscape" -> ActivityInfo.SCREEN_ORIENTATION_LANDSCAPE
            "portrait" -> ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            else -> requestedOrientation
        }
        val connection = mSurfaceView.onCreateInputConnection(null) ?: return
        intent?.getStringExtra("ime_compose")?.let { connection.setComposingText(it, 1) }
        intent?.getStringExtra("ime_commit")?.let { connection.commitText(it, 1) }
        if (intent?.getBooleanExtra("ime_finish", false) == true) connection.finishComposingText()
    }
}
