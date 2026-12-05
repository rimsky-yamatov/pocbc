package dev.pocbc.runtime

import java.nio.ByteBuffer

/**
 * JNI bridge to the PocketBasic core (libpocbc_core.so). All buffers are direct ByteBuffers.
 * Function names/signatures must match src/ffi.rs (Java_dev_pocbc_runtime_NativeBridge_*).
 */
object NativeBridge {
    const val STATUS_RUNNING = 0
    const val STATUS_FINISHED = 1
    const val STATUS_ERROR = 2
    const val STATUS_BACK_EXIT = 3
    const val STATUS_STOPPED = 4

    const val TOUCH_DOWN = 0
    const val TOUCH_MOVE = 1
    const val TOUCH_UP = 2

    const val EVENT_PAUSE = 0
    const val EVENT_RESUME = 1
    const val EVENT_BACK = 2

    init {
        System.loadLibrary("pocbc_core")
    }

    @JvmStatic external fun start(pbc: ByteBuffer, pbcLen: Int, dir: ByteBuffer, dirLen: Int, w: Int, h: Int): Long
    @JvmStatic external fun tick(handle: Long)
    @JvmStatic external fun status(handle: Long): Int
    @JvmStatic external fun frameGen(handle: Long): Long
    @JvmStatic external fun frameSize(handle: Long): Long
    @JvmStatic external fun copyFrame(handle: Long, dst: ByteBuffer): Long
    @JvmStatic external fun touch(handle: Long, kind: Int, id: Int, x: Float, y: Float)
    @JvmStatic external fun event(handle: Long, code: Int)
    @JvmStatic external fun key(handle: Long, buf: ByteBuffer, len: Int)
    @JvmStatic external fun accel(handle: Long, x: Float, y: Float, z: Float)
    @JvmStatic external fun safeArea(handle: Long, l: Int, t: Int, r: Int, b: Int)
    @JvmStatic external fun readLog(handle: Long, buf: ByteBuffer): Int
    @JvmStatic external fun readError(handle: Long, buf: ByteBuffer): Int
    @JvmStatic external fun pollCommand(handle: Long, buf: ByteBuffer): Int
    @JvmStatic external fun stop(handle: Long)
    @JvmStatic external fun free(handle: Long)
}
