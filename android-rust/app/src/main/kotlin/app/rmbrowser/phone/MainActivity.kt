package app.rmbrowser.phone

import android.os.Bundle
import android.system.Os

/**
 * The only Kotlin file of this app that is written by hand. WryActivity (and the files next to it in
 * src/main/kotlin/generated) is made by wry when the Rust library is built; it starts the library.
 */
class MainActivity : WryActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        // The Rust program saves bookmarks, history and settings in the folder XDG_DATA_HOME names (like the
        // desktop version does). The app's own folder is the place on a phone; it must be set before Rust looks.
        try {
            val home = filesDir.absolutePath
            Os.setenv("XDG_DATA_HOME", home, true)
            Os.setenv("HOME", home, true)
        } catch (e: Exception) {
            // Rust then uses the current folder, which is not saved across runs
        }
        super.onCreate(savedInstanceState)
    }
}
