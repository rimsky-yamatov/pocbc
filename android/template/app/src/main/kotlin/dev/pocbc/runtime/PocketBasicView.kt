package dev.pocbc.runtime

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Rect
import android.text.InputType
import android.util.Log
import android.view.Choreographer
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceHolder
import android.view.SurfaceView
import android.view.WindowInsets
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import java.nio.ByteBuffer
import java.nio.ByteOrder

/**
 * Presents the program's framebuffer, forwards touch input and paces the interpreter:
 * the core's VSYNC waits for one [NativeBridge.tick] per screen refresh (Choreographer).
 */
class PocketBasicView(context: Context, private val handle: Long, private val sound: Sound) :
    SurfaceView(context), SurfaceHolder.Callback, Choreographer.FrameCallback {

    /** Called on the UI thread when the program ended (status != RUNNING). */
    var onFinished: ((status: Int, message: String) -> Unit)? = null

    private var bitmap: Bitmap? = null
    private var pixels: ByteBuffer? = null
    private var bw = 0
    private var bh = 0
    private var lastGen = 0L
    private val dst = Rect()
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG).apply { isFilterBitmap = false }
    private val textBuf: ByteBuffer = ByteBuffer.allocateDirect(8192).order(ByteOrder.nativeOrder())
    private var running = false
    private var finished = false
    private val slots = IntArray(10) { -1 } // slot -> Android pointer id

    init {
        holder.addCallback(this)
        isFocusable = true
        isFocusableInTouchMode = true
    }

    fun startLoop() {
        if (running || finished) return
        running = true
        Choreographer.getInstance().postFrameCallback(this)
    }

    fun stopLoop() {
        running = false
        Choreographer.getInstance().removeFrameCallback(this)
    }

    override fun doFrame(frameTimeNanos: Long) {
        if (!running) return
        NativeBridge.tick(handle)
        pullFrame()
        drainLog()
        drainCommands()
        val st = NativeBridge.status(handle)
        if (st != NativeBridge.STATUS_RUNNING && !finished) {
            finished = true
            running = false
            drainLog()
            pullFrame()
            val msg = if (st == NativeBridge.STATUS_ERROR) readText { NativeBridge.readError(handle, it) } else ""
            onFinished?.invoke(st, msg)
            return
        }
        Choreographer.getInstance().postFrameCallback(this)
    }

    private fun pullFrame() {
        val gen = NativeBridge.frameGen(handle)
        if (gen == lastGen && bitmap != null) return
        val size = NativeBridge.frameSize(handle)
        val w = (size ushr 32).toInt()
        val h = (size and 0xFFFFFFFFL).toInt()
        if (w <= 0 || h <= 0) return
        if (w != bw || h != bh || bitmap == null) {
            bw = w
            bh = h
            bitmap = Bitmap.createBitmap(w, h, Bitmap.Config.ARGB_8888)
            pixels = ByteBuffer.allocateDirect(w * h * 4)
            updateDst()
            pushSafeArea()
        }
        val buf = pixels ?: return
        buf.clear()
        val g = NativeBridge.copyFrame(handle, buf)
        if (g == 0L) return
        lastGen = g
        buf.rewind()
        bitmap?.copyPixelsFromBuffer(buf)
        draw()
    }

    private fun draw() {
        val bmp = bitmap ?: return
        val canvas: Canvas = holder.lockCanvas() ?: return
        try {
            canvas.drawColor(Color.BLACK)
            canvas.drawBitmap(bmp, null, dst, paint)
        } finally {
            holder.unlockCanvasAndPost(canvas)
        }
    }

    /** Letterbox the logical screen into the view, keeping its aspect ratio. */
    private fun updateDst() {
        if (bw == 0 || bh == 0 || width == 0 || height == 0) return
        val scale = minOf(width.toFloat() / bw, height.toFloat() / bh)
        val dw = (bw * scale).toInt()
        val dh = (bh * scale).toInt()
        val l = (width - dw) / 2
        val t = (height - dh) / 2
        dst.set(l, t, l + dw, t + dh)
    }

    private fun readText(fill: (ByteBuffer) -> Int): String {
        textBuf.clear()
        val n = fill(textBuf)
        if (n <= 0) return ""
        val bytes = ByteArray(n)
        textBuf.rewind()
        textBuf.get(bytes, 0, n)
        return String(bytes, Charsets.UTF_8)
    }

    private fun drainLog() {
        while (true) {
            val s = readText { NativeBridge.readLog(handle, it) }
            if (s.isEmpty()) break
            s.trimEnd('\n').split('\n').forEach { Log.i("PocketBasic", it) }
        }
    }

    private fun drainCommands() {
        while (true) {
            val s = readText { NativeBridge.pollCommand(handle, it) }
            if (s.isEmpty()) break
            if (s.startsWith("UIFOCUS\t")) {
                setKeyboard(s.endsWith("\t1")) // an input box gained / lost focus
            } else {
                sound.handle(s)
            }
        }
    }

    // ---- keyboard (UIINPUT boxes, KEYBOARD()) ----
    private fun setKeyboard(show: Boolean) {
        val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
        if (show) {
            requestFocus()
            imm.showSoftInput(this, 0)
        } else {
            imm.hideSoftInputFromWindow(windowToken, 0)
        }
    }

    /** Sends text (or a key name such as BACKSPACE / ENTER) to the program. */
    private fun sendKey(text: String) {
        if (text.isEmpty()) return
        val bytes = text.toByteArray(Charsets.UTF_8)
        val buf = ByteBuffer.allocateDirect(bytes.size)
        buf.put(bytes)
        buf.rewind()
        NativeBridge.key(handle, buf, bytes.size)
    }

    override fun onCheckIsTextEditor(): Boolean = true

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection {
        // visible-password variation = no composition / suggestions, so every character arrives as it is typed
        outAttrs.inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        outAttrs.imeOptions = EditorInfo.IME_ACTION_DONE or EditorInfo.IME_FLAG_NO_EXTRACT_UI or EditorInfo.IME_FLAG_NO_FULLSCREEN
        return object : BaseInputConnection(this, false) {
            override fun commitText(text: CharSequence, newCursorPosition: Int): Boolean {
                sendKey(text.toString())
                return true
            }

            override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
                repeat(maxOf(1, beforeLength)) { sendKey("BACKSPACE") }
                return true
            }

            override fun performEditorAction(actionCode: Int): Boolean {
                sendKey("ENTER")
                return true
            }

            override fun sendKeyEvent(event: KeyEvent): Boolean {
                if (event.action == KeyEvent.ACTION_DOWN) onKeyDown(event.keyCode, event)
                return true
            }
        }
    }

    // hardware keyboards (and the IME's special keys)
    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        val name = when (keyCode) {
            KeyEvent.KEYCODE_DEL -> "BACKSPACE"
            KeyEvent.KEYCODE_FORWARD_DEL -> "DELETE"
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> "ENTER"
            KeyEvent.KEYCODE_SPACE -> "SPACE"
            KeyEvent.KEYCODE_DPAD_LEFT -> "LEFT"
            KeyEvent.KEYCODE_DPAD_RIGHT -> "RIGHT"
            KeyEvent.KEYCODE_DPAD_UP -> "UP"
            KeyEvent.KEYCODE_DPAD_DOWN -> "DOWN"
            KeyEvent.KEYCODE_TAB -> "TAB"
            else -> null
        }
        if (name != null) {
            sendKey(name)
            return true
        }
        if (keyCode == KeyEvent.KEYCODE_BACK) return super.onKeyDown(keyCode, event) // handled by the Activity
        val ch = event.unicodeChar
        if (ch > 0x1F) {
            sendKey(String(Character.toChars(ch)))
            return true
        }
        return super.onKeyDown(keyCode, event)
    }

    // ---- input ----
    private fun slotFor(pointerId: Int, create: Boolean): Int {
        val existing = slots.indexOf(pointerId)
        if (existing >= 0) return existing
        if (!create) return -1
        val free = slots.indexOf(-1)
        if (free >= 0) slots[free] = pointerId
        return free
    }

    private fun lx(x: Float) = (x - dst.left) * bw / maxOf(1, dst.width())
    private fun ly(y: Float) = (y - dst.top) * bh / maxOf(1, dst.height())

    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (bw == 0) return true
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN, MotionEvent.ACTION_POINTER_DOWN -> {
                val i = e.actionIndex
                val s = slotFor(e.getPointerId(i), true)
                if (s >= 0) NativeBridge.touch(handle, NativeBridge.TOUCH_DOWN, s, lx(e.getX(i)), ly(e.getY(i)))
            }
            MotionEvent.ACTION_MOVE -> {
                for (i in 0 until e.pointerCount) {
                    val s = slotFor(e.getPointerId(i), false)
                    if (s >= 0) NativeBridge.touch(handle, NativeBridge.TOUCH_MOVE, s, lx(e.getX(i)), ly(e.getY(i)))
                }
            }
            MotionEvent.ACTION_UP, MotionEvent.ACTION_POINTER_UP -> {
                val i = e.actionIndex
                val s = slotFor(e.getPointerId(i), false)
                if (s >= 0) {
                    NativeBridge.touch(handle, NativeBridge.TOUCH_UP, s, lx(e.getX(i)), ly(e.getY(i)))
                    slots[s] = -1
                }
            }
            MotionEvent.ACTION_CANCEL -> {
                for (s in slots.indices) {
                    if (slots[s] >= 0) {
                        NativeBridge.touch(handle, NativeBridge.TOUCH_UP, s, 0f, 0f)
                        slots[s] = -1
                    }
                }
            }
        }
        return true
    }

    // ---- insets (SAFEAREA) ----
    override fun onApplyWindowInsets(insets: WindowInsets): WindowInsets {
        pushSafeArea(insets)
        return super.onApplyWindowInsets(insets)
    }

    private fun pushSafeArea(insets: WindowInsets? = rootWindowInsets) {
        if (insets == null || bw == 0 || dst.width() == 0) return
        @Suppress("DEPRECATION")
        val l = insets.systemWindowInsetLeft
        @Suppress("DEPRECATION")
        val t = insets.systemWindowInsetTop
        @Suppress("DEPRECATION")
        val r = insets.systemWindowInsetRight
        @Suppress("DEPRECATION")
        val b = insets.systemWindowInsetBottom
        val sx = bw.toFloat() / dst.width()
        val sy = bh.toFloat() / dst.height()
        NativeBridge.safeArea(handle, (l * sx).toInt(), (t * sy).toInt(), (r * sx).toInt(), (b * sy).toInt())
    }

    // ---- surface ----
    override fun surfaceCreated(h: SurfaceHolder) {
        updateDst()
        lastGen = 0L // force a redraw
    }

    override fun surfaceChanged(h: SurfaceHolder, format: Int, w: Int, hh: Int) {
        updateDst()
        pushSafeArea()
        lastGen = 0L
    }

    override fun surfaceDestroyed(h: SurfaceHolder) {}
}
