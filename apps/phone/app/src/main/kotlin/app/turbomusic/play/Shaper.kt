// The equaliser in the player's own chain. The sound itself is shaped by the core, with the filters the computer app runs.
package app.turbomusic.play

import android.content.Context
import androidx.media3.common.C
import androidx.media3.common.audio.AudioProcessor
import androidx.media3.common.audio.BaseAudioProcessor
import androidx.media3.exoplayer.DefaultRenderersFactory
import androidx.media3.exoplayer.audio.AudioSink
import androidx.media3.exoplayer.audio.DefaultAudioSink
import app.turbomusic.core.Core
import java.nio.ByteBuffer

/** `stream`: which player this is; the filters remember what went through them, so each has its own. */
private class Shaper(private val stream: Int) : BaseAudioProcessor() {
    // always in the chain, flat or not, so that switching it on needs no new player
    override fun onConfigure(inputAudioFormat: AudioProcessor.AudioFormat): AudioProcessor.AudioFormat =
        if (inputAudioFormat.encoding == C.ENCODING_PCM_16BIT && inputAudioFormat.channelCount <= 2) inputAudioFormat else AudioProcessor.AudioFormat.NOT_SET

    override fun queueInput(inputBuffer: ByteBuffer) {
        val size = inputBuffer.remaining()
        if (size == 0) return
        val out = replaceOutputBuffer(size)
        out.put(inputBuffer)
        out.flip()
        Core.shape(out, size, inputAudioFormat.channelCount, inputAudioFormat.sampleRate, stream)
    }
}

class ShapedRenderers(context: Context, private val stream: Int) : DefaultRenderersFactory(context) {
    override fun buildAudioSink(context: Context, enableFloatOutput: Boolean, enableAudioTrackPlaybackParams: Boolean): AudioSink =
        DefaultAudioSink.Builder(context).setAudioProcessors(arrayOf<AudioProcessor>(Shaper(stream))).build()
}
