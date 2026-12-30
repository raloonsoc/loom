package loom.core

/** How a text that does not fit slides, like on the desktop: it waits, goes round once and waits again. */
object Marquee {
    /** Between the end of the text and its next start. */
    const val GAP = 40f
    private const val PER_SECOND = 28f
    private const val WAIT_MS = 2000L

    /** How far a text [width] wide has gone after [ms]. Everything is in the same unit as [GAP]. */
    fun offset(ms: Long, width: Float): Float {
        val round = width + GAP
        val at = ms % (WAIT_MS + (round / PER_SECOND * 1000).toLong())
        return ((at - WAIT_MS).coerceAtLeast(0) * PER_SECOND / 1000).coerceAtMost(round)
    }
}
