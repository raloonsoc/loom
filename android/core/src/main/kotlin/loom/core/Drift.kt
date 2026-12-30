package loom.core

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.sin

/** Where the colours of a cover are behind Now Playing, in parts of the screen, as they drift like on the desktop. */
object Drift {
    const val PERIOD_MS = 30_000L
    private const val REACH = 0.24
    private val anchors = listOf(0.15 to 0.1, 0.85 to 0.25, 0.5 to 0.85)
    private val laps = listOf(1 to 2, 2 to 1, 1 to 1)
    val colors = anchors.indices

    /** The middle of a colour when [turn], from 0 to 1, of the period has passed. */
    fun center(color: Int, turn: Double): Pair<Double, Double> {
        val (x, y) = anchors[color]
        val (across, down) = laps[color]
        val phase = color / 3.0
        return x + REACH * sin((turn * across + phase) * 2 * PI) to y + REACH * cos((turn * down + phase) * 2 * PI)
    }
}
