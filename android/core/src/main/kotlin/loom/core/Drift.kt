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

    /** How far a colour reaches, in parts of the longest side of the screen. */
    const val RADIUS = 0.52

    /** What is left of a colour at each part of the way from its middle to its end. */
    val fade = listOf(0.0 to 1.0, 0.35 to 0.62, 0.7 to 0.17, 1.0 to 0.0)

    /** How much of the first colour is over the whole screen. */
    fun wash(ground: Ground) = if (ground == Ground.Dark) 0.36 else 0.24

    /** How much of a colour there is in its middle. */
    fun strength(color: Int, ground: Ground) = (if (ground == Ground.Dark) 0.42 else 0.4) * (if (color == 1) 0.75 else 1.0)

    /** How much of the page is over the colours. Keeps white text readable over bright covers. */
    fun veil(ground: Ground) = if (ground == Ground.Dark) 0.28 else 0.0

    /** What is left of a colour at a [distance] from its middle, in parts of its radius. */
    fun rest(distance: Double): Double {
        val (near, far) = fade.zipWithNext().firstOrNull { distance <= it.second.first } ?: return 0.0
        return near.second + (far.second - near.second) * (distance - near.first) / (far.first - near.first)
    }

    /** The middle of a colour when [turn], from 0 to 1, of the period has passed. */
    fun center(color: Int, turn: Double): Pair<Double, Double> {
        val (x, y) = anchors[color]
        val (across, down) = laps[color]
        val phase = color / 3.0
        return x + REACH * sin((turn * across + phase) * 2 * PI) to y + REACH * cos((turn * down + phase) * 2 * PI)
    }
}
