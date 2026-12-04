package dev.pocbc.runtime

import android.content.Context
import android.media.AudioManager
import android.media.MediaPlayer
import android.media.ToneGenerator
import android.util.Log
import android.widget.Toast

/**
 * Sound and simple UI commands raised by the program (BEEP / SEPLAY / BGMPLAY / BGMSTOP / VOLUME / DIALOG).
 * File names passed to SEPLAY / BGMPLAY are looked up in the app's assets.
 */
class Sound(private val context: Context) {
    private var tone: ToneGenerator? = null
    private var bgm: MediaPlayer? = null
    private val effects = ArrayList<MediaPlayer>()
    private var volume = 1.0f

    fun handle(line: String) {
        val parts = line.split('\t')
        val name = parts[0]
        val args = parts.drop(1)
        try {
            when (name) {
                "BEEP" -> beep()
                "SEPLAY" -> args.firstOrNull()?.let { play(it, false) }
                "BGMPLAY" -> args.firstOrNull()?.let { play(it, true) }
                "BGMSTOP" -> stopBgm()
                "VOLUME" -> {
                    val v = args.firstOrNull()?.toFloatOrNull() ?: 100f
                    volume = (v / 100f).coerceIn(0f, 1f)
                    bgm?.setVolume(volume, volume)
                }
                "DIALOG" -> Toast.makeText(context, args.joinToString(" "), Toast.LENGTH_LONG).show()
                else -> Log.i(TAG, "unsupported host command: $line")
            }
        } catch (e: Exception) {
            Log.w(TAG, "command failed: $line", e)
        }
    }

    private fun beep() {
        val t = tone ?: ToneGenerator(AudioManager.STREAM_MUSIC, (volume * 100).toInt()).also { tone = it }
        t.startTone(ToneGenerator.TONE_PROP_BEEP, 120)
    }

    private fun play(file: String, loop: Boolean) {
        val fd = context.assets.openFd(file)
        val mp = MediaPlayer()
        mp.setDataSource(fd.fileDescriptor, fd.startOffset, fd.length)
        fd.close()
        mp.isLooping = loop
        mp.setVolume(volume, volume)
        mp.setOnPreparedListener { it.start() }
        if (loop) {
            stopBgm()
            bgm = mp
        } else {
            effects.add(mp)
            mp.setOnCompletionListener {
                effects.remove(it)
                it.release()
            }
        }
        mp.prepareAsync()
    }

    private fun stopBgm() {
        bgm?.let {
            it.stop()
            it.release()
        }
        bgm = null
    }

    fun pause() {
        bgm?.takeIf { it.isPlaying }?.pause()
    }

    fun resume() {
        bgm?.takeIf { !it.isPlaying }?.start()
    }

    fun release() {
        stopBgm()
        effects.forEach { it.release() }
        effects.clear()
        tone?.release()
        tone = null
    }

    companion object {
        private const val TAG = "PocketBasic"
    }
}
