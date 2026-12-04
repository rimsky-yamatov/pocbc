package dev.pocbc.runtime

import android.app.Activity
import android.app.AlertDialog
import android.os.Build
import android.os.Bundle
import android.view.View
import java.io.File
import java.nio.ByteBuffer

/** Hosts one PocketBasic program: loads assets/app.pbc, runs it on the core's worker thread. */
class MainActivity : Activity() {
    private var handle = 0L
    private var view: PocketBasicView? = null
    private var sound: Sound? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        hideSystemBars()

        val pbc = assets.open("app.pbc").use { it.readBytes() }
        val pbcBuf = ByteBuffer.allocateDirect(pbc.size).also { it.put(pbc); it.rewind() }
        val dir = File(filesDir, "pocbc").also { it.mkdirs() }.absolutePath.toByteArray(Charsets.UTF_8)
        val dirBuf = ByteBuffer.allocateDirect(dir.size).also { it.put(dir); it.rewind() }

        handle = NativeBridge.start(
            pbcBuf, pbc.size, dirBuf, dir.size,
            resources.getInteger(R.integer.pocbc_screen_w),
            resources.getInteger(R.integer.pocbc_screen_h)
        )
        if (handle == 0L) {
            showErrorAndFinish("failed to start the PocketBasic runtime")
            return
        }
        val snd = Sound(this)
        sound = snd
        val v = PocketBasicView(this, handle, snd)
        v.onFinished = { status, message ->
            when (status) {
                NativeBridge.STATUS_ERROR -> showErrorAndFinish(message)
                else -> finish()
            }
        }
        view = v
        setContentView(v)
    }

    override fun onResume() {
        super.onResume()
        if (handle != 0L) {
            NativeBridge.event(handle, NativeBridge.EVENT_RESUME)
            sound?.resume()
            view?.startLoop()
        }
    }

    override fun onPause() {
        if (handle != 0L) {
            // ON PAUSE runs before the display ticks stop, so the program can save its state
            NativeBridge.event(handle, NativeBridge.EVENT_PAUSE)
            view?.let { v -> repeat(3) { NativeBridge.tick(handle) } ; v.stopLoop() }
            sound?.pause()
        }
        super.onPause()
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (handle != 0L) {
            // the program's ON BACK handler decides; if it does not consume the press the app finishes
            NativeBridge.event(handle, NativeBridge.EVENT_BACK)
        } else {
            @Suppress("DEPRECATION")
            super.onBackPressed()
        }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemBars()
    }

    override fun onDestroy() {
        view?.stopLoop()
        if (handle != 0L) {
            NativeBridge.free(handle)
            handle = 0L
        }
        sound?.release()
        super.onDestroy()
    }

    private fun hideSystemBars() {
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = (View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                or View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                or View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                or View.SYSTEM_UI_FLAG_HIDE_NAVIGATION
                or View.SYSTEM_UI_FLAG_FULLSCREEN
                or View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY)
        if (Build.VERSION.SDK_INT >= 28) {
            window.attributes.layoutInDisplayCutoutMode =
                android.view.WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
        }
    }

    private fun showErrorAndFinish(message: String) {
        AlertDialog.Builder(this)
            .setTitle(getString(R.string.app_name))
            .setMessage(message)
            .setCancelable(false)
            .setPositiveButton(android.R.string.ok) { _, _ -> finish() }
            .show()
    }
}
