package bloom.ui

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
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp
import bloom.R
import bloom.data.ThemeMode

@Immutable
data class Palette(
    val dark: Boolean,
    val page: Color,
    val surface: Color,
    val raised: Color,
    val border: Color,
    val text: Color,
    val muted: Color,
    /** Pink for small text and icons: darker in the light theme so it can be read. */
    val accent: Color,
    val playingRow: Color,
    val track: Color,
    val veil: Color,
    val veilStrong: Color,
)

val Pink = Color(0xFFFA45AB)

private val Dark = Palette(
    dark = true, page = Color(0xFF0D0D0F), surface = Color(0xFF17171A), raised = Color(0xFF242429), border = Color(0xFF26262B),
    text = Color(0xFFF5F5F7), muted = Color(0xFFA8A8B1), accent = Pink, playingRow = Color(0xFF33142A),
    track = Color(0x26FFFFFF), veil = Color(0x14F5F5F7), veilStrong = Color(0x29F5F5F7),
)

private val Light = Palette(
    dark = false, page = Color(0xFFF7F6F3), surface = Color.White, raised = Color.White, border = Color(0xFFE4E4E4),
    text = Color(0xFF18181B), muted = Color(0xFF5F5F66), accent = Color(0xFFB8156F), playingRow = Color(0xFFFDE6F3),
    track = Color(0x1F18181B), veil = Color(0x1418181B), veilStrong = Color(0x2218181B),
)

val LocalPalette = staticCompositionLocalOf { Dark }

val Inter = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

object Type {
    private val base = TextStyle(fontFamily = Inter)
    val title = base.copy(fontSize = 28.sp, lineHeight = 34.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.02).em)
    val heading = base.copy(fontSize = 22.sp, lineHeight = 28.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.02).em)
    val lyric = base.copy(fontSize = 26.sp, lineHeight = 32.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.015).em)
    val item = base.copy(fontSize = 15.sp, lineHeight = 20.sp, fontWeight = FontWeight.Medium)
    val body = base.copy(fontSize = 15.sp, lineHeight = 22.sp)
    val small = base.copy(fontSize = 13.sp, lineHeight = 18.sp)
    val label = base.copy(fontSize = 12.sp, lineHeight = 16.sp, fontWeight = FontWeight.SemiBold)
    val button = base.copy(fontSize = 14.sp, lineHeight = 18.sp, fontWeight = FontWeight.SemiBold)
    val digits = small.copy(fontFeatureSettings = "tnum")
}

@Composable
fun BloomTheme(mode: ThemeMode, content: @Composable () -> Unit) {
    val dark = when (mode) {
        ThemeMode.System -> isSystemInDarkTheme()
        ThemeMode.Light -> false
        ThemeMode.Dark -> true
    }
    val p = if (dark) Dark else Light
    val scheme = (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = p.accent, onPrimary = p.page, background = p.page, onBackground = p.text,
        surface = p.surface, onSurface = p.text, onSurfaceVariant = p.muted, outline = p.border, outlineVariant = p.border,
        surfaceContainer = p.surface, surfaceContainerLow = p.surface, surfaceContainerHigh = p.surface, surfaceContainerHighest = p.raised,
    )
    val type = Typography(
        bodyLarge = Type.body, bodyMedium = Type.body, bodySmall = Type.small,
        labelLarge = Type.button, titleMedium = Type.item, headlineSmall = Type.heading,
    )
    MaterialTheme(colorScheme = scheme, typography = type) {
        CompositionLocalProvider(
            LocalPalette provides p,
            LocalContentColor provides p.text,
            LocalTextSelectionColors provides TextSelectionColors(p.accent, p.accent.copy(alpha = 0.3f)),
            content = content,
        )
    }
}
