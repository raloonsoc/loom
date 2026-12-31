package loom.ui

import androidx.compose.animation.animateColorAsState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.text.selection.LocalTextSelectionColors
import androidx.compose.foundation.text.selection.TextSelectionColors
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Stable
import androidx.compose.runtime.State
import androidx.compose.runtime.key
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import loom.R
import loom.core.Ground
import loom.core.accentOf
import loom.data.ThemeMode

@Stable
class Palette(
    val dark: Boolean,
    val page: Color,
    val surface: Color,
    val raised: Color,
    val border: Color,
    val text: Color,
    val muted: Color,
    val track: Color,
    val veil: Color,
    val veilStrong: Color,
    /** For errors and for what cannot be undone, so that no cover changes it. */
    val danger: Color,
    val heart: Color,
    private val ground: Ground,
    /** Read only where it is used: while it changes, nothing else has to be composed again. */
    private val lit: State<Color>,
) {
    /** From the cover of the current song, always readable. The green of Loom if the cover has no colour. */
    val accent get() = lit.value
    val playingRow get() = Color(ground.rowOf(accent.toArgb(), page.toArgb()))

    /** The same over a [page] of another color, with an accent that can be read on it. */
    fun on(page: Color, lit: State<Color>, raised: Color) = Palette(dark, page, surface, raised, border, text, muted, track, veil, veilStrong, danger, heart, ground, lit)
}

val Green = Color(0xFF8BD14A)

private fun paletteOf(ground: Ground, lit: State<Color>) = when (ground) {
    Ground.Dark -> Palette(
        dark = true, page = Color(ground.page), surface = Color(ground.surface), raised = Color(ground.raised), border = Color(0xFF26262B),
        text = Color(0xFFF5F5F7), muted = Color(ground.muted), track = Color(0x26FFFFFF), veil = Color(0x14F5F5F7), veilStrong = Color(0x29F5F5F7),
        danger = Color(0xFFFCA5A5), heart = Color(0xFFFF4B5F), ground = ground, lit = lit,
    )
    Ground.Light -> Palette(
        dark = false, page = Color(ground.page), surface = Color(ground.surface), raised = Color(ground.raised), border = Color(0xFFE4E4E4),
        text = Color(0xFF18181B), muted = Color(ground.muted), track = Color(0x1F18181B), veil = Color(0x1418181B), veilStrong = Color(0x2218181B),
        danger = Color(0xFFB91C1C), heart = Color(0xFFE0243C), ground = ground, lit = lit,
    )
}

val LocalPalette = staticCompositionLocalOf<Palette> { error("LoomTheme is missing") }

val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

object Type {
    private val base = TextStyle(fontFamily = Inter)
    val title = base.copy(fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.02).em)
    val greeting = base.copy(fontSize = 34.sp, lineHeight = 40.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.028).em)
    val heading = base.copy(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.02).em)
    val shelf = base.copy(fontSize = 20.sp, lineHeight = 26.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.02).em)
    val lyric = base.copy(fontSize = 31.sp, lineHeight = 38.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.025).em)
    /** What plays, in the player. */
    val song = base.copy(fontSize = 27.sp, lineHeight = 33.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.025).em)
    val artist = base.copy(fontSize = 17.sp, lineHeight = 22.sp)
    val item = base.copy(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium)
    val body = base.copy(fontSize = 15.sp, lineHeight = 22.sp)
    val small = base.copy(fontSize = 13.sp, lineHeight = 18.sp)
    val label = base.copy(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.SemiBold)
    val button = base.copy(fontSize = 14.sp, lineHeight = 18.sp, fontWeight = FontWeight.SemiBold)
    val digits = small.copy(fontFeatureSettings = "tnum")
}

/** [cover] is the one of the current song: the accent comes from it. */
@Composable
fun LoomTheme(mode: ThemeMode, cover: String?, content: @Composable () -> Unit) {
    val dark = when (mode) {
        ThemeMode.System -> isSystemInDarkTheme()
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val ground = if (dark) Ground.Dark else Ground.Light
    val colors = rememberCoverColors(cover)
    val accent = remember(colors, ground) { Color(colors?.let { accentOf(it, ground) } ?: ground.green) }
    // A new theme starts at its own accent: the one of the other theme could not be read while it fades.
    val lit = key(ground) { animateColorAsState(accent, tween(FADE), label = "accent") }
    val p = remember(ground, lit) { paletteOf(ground, lit) }
    val scheme = remember(p) { schemeOf(p, ground) }
    MaterialTheme(colorScheme = scheme, typography = Letters) {
        CompositionLocalProvider(
            LocalPalette provides p,
            LocalContentColor provides p.text,
            LocalTextSelectionColors provides remember(accent) { TextSelectionColors(accent, accent.copy(alpha = 0.3f)) },
            content = content,
        )
    }
}

private val Letters = Typography(
    bodyLarge = Type.body, bodyMedium = Type.body, bodySmall = Type.small,
    labelLarge = Type.button, titleMedium = Type.item, headlineSmall = Type.heading,
)

/** Keeps the green of Loom: Material composes everything again when its colours change. */
private fun schemeOf(p: Palette, ground: Ground) =
    (if (p.dark) darkColorScheme() else lightColorScheme()).copy(
        primary = Color(ground.green), onPrimary = p.page, background = p.page, onBackground = p.text,
        surface = p.surface, onSurface = p.text, onSurfaceVariant = p.muted, outline = p.border, outlineVariant = p.border,
        surfaceContainer = p.surface, surfaceContainerLow = p.surface, surfaceContainerHigh = p.surface, surfaceContainerHighest = p.raised,
    )
