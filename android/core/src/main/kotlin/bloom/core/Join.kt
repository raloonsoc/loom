package bloom.core

import kotlin.math.exp
import kotlin.math.ln
import kotlinx.serialization.Serializable

/** Seconds a song takes to change its volume without anyone noticing. */
private const val EASE = 10.0

/**
 * A piece of music that goes from one song into the next. It replaces the first song from [leave] on and the
 * second one until [enter]; the second song takes over [drop] seconds into it. All times are in seconds.
 *
 * The piece starts exactly as loud as the first song and ends as loud as the second. In between, after [glide]
 * seconds, both play at one same loudness, [gainA] and [gainB] times their own.
 *
 * Compressed audio needs what came just before to sound right: [lead] is how much of it the second song needs.
 */
@Serializable
data class Join(
    val leave: Double,
    val enter: Double,
    val drop: Double,
    val length: Double,
    val glide: Double,
    val lead: Double,
    val gainA: Double,
    val gainB: Double,
) {
    /** Which volumes to play everything at so that no step is heard, when the songs alone play at [a] and [b]. */
    fun levels(a: Float, b: Float): Levels {
        // The player cannot go above 1. A song that would need it gets quieter little by little instead.
        val from = minOf(1.0, a / gainA)
        val to = minOf(1.0, b / gainB)
        return Levels(a.toDouble(), from * gainA, from, to, to * gainB, b.toDouble())
    }

    inner class Levels(private val a: Double, private val aEnd: Double, private val from: Double, private val to: Double, private val bStart: Double, private val b: Double) {
        /** When the first song starts to change, in seconds before [leave]. */
        val ahead = if (a - aEnd > 0.001) EASE else 0.0
        val after = if (b - bStart > 0.001) EASE else 0.0

        fun first(at: Double) = between(a, aEnd, 1 - (leave - at) / EASE)
        fun second(at: Double) = between(bStart, b, (at - enter) / EASE)
        fun inside(at: Double) = when {
            at < glide -> between(aEnd, from, at / glide)
            at > length - glide -> between(bStart, to, (length - at) / glide)
            else -> between(from, to, (at - glide) / (length - 2 * glide))
        }

        private fun between(x: Double, y: Double, part: Double) = exp(ln(x) + (ln(y) - ln(x)) * part.coerceIn(0.0, 1.0)).toFloat()
    }
}
