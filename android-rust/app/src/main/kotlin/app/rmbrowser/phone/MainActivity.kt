package app.rmbrowser.phone

import android.app.Activity
import android.content.Intent
import android.os.Bundle
import android.system.Os
import android.view.ActionMode
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import java.util.function.Consumer

/**
 * WryActivity (and the files next to it in src/main/kotlin/generated) is made by wry when the Rust library is built; it
 * starts the library. This class prepares the folders, and hands what only Java can do to [Bridge].
 */
class MainActivity : WryActivity() {
    private var bridge: Bridge? = null
    private var panelBack: OnBackPressedCallback? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        // The Rust program saves bookmarks, history and settings in the folder XDG_DATA_HOME names (like the
        // desktop version does). The app's own folder is the place on a phone; it must be set before Rust looks.
        try {
            val home = filesDir.absolutePath
            Os.setenv("XDG_DATA_HOME", home, true)
            Os.setenv("HOME", home, true)
            Os.setenv("TMPDIR", cacheDir.absolutePath, true)
        } catch (e: Exception) {
            // Rust then uses the current folder, which is not saved across runs
        }
        bridge = Bridge(this, object : Bridge.Host {
            override fun ask(permissions: Array<String>, done: Consumer<Boolean>) {
                requestPermissions(permissions) { granted -> done.accept(granted == true) }
            }

            override fun forResult(ask: Intent, done: Consumer<Intent?>) {
                launchActivityForResult(ask) { r ->
                    done.accept(r?.takeIf { it.resultCode == Activity.RESULT_OK }?.data)
                }
            }

            override fun panelShown(on: Boolean) {
                panelBack?.isEnabled = on
            }
        })
        super.onCreate(savedInstanceState)
        if (savedInstanceState == null) bridge?.intent(intent)
    }

    override fun onWebViewCreate(webView: WebView) {
        bridge?.attach(webView)
        // Back closes the panel first. Added after wry's own callback, so this one is asked before it.
        val back = object : OnBackPressedCallback(false) {
            override fun handleOnBackPressed() {
                bridge?.panelBack()
            }
        }
        onBackPressedDispatcher.addCallback(this, back)
        panelBack = back
    }

    /** Text was selected: the bar with Copy and Share gets the browser's actions too. */
    override fun onActionModeStarted(mode: ActionMode?) {
        super.onActionModeStarted(mode)
        mode?.let { bridge?.selectionMenu(it) }
    }

    /** Called by the Rust program (app.rs) through JNI. */
    fun rmRun(json: String) {
        bridge?.run(json)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        bridge?.intent(intent)
    }

    override fun onResume() {
        super.onResume()
        bridge?.resume()
    }

    override fun onPause() {
        bridge?.pause()
        super.onPause()
    }

    override fun onStop() {
        bridge?.hidden()
        super.onStop()
    }

    override fun onDestroy() {
        bridge?.close()
        super.onDestroy()
    }
}
