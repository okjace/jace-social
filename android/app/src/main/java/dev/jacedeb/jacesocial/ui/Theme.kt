package dev.jacedeb.jacesocial.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Density
import dev.jacedeb.jacesocial.data.Settings

/** Colors: Jace OneClient's (its "PolyGlass Dark" and "PolyGlass Light" themes: navy pages and
 *  cards, blue-white text, its blue accent, red and green) for Dark and Light, plus the website's
 *  Midnight and Forest. Your accent color from Settings -> Appearance replaces the blue. */
object JaceColors {
    var bg by mutableStateOf(Color(0xFF11171C)); private set
    var bg2 by mutableStateOf(Color(0xFF151C22)); private set
    var panel by mutableStateOf(Color(0xFF1A2229)); private set
    var text by mutableStateOf(Color(0xFFD5DBFF)); private set
    var muted by mutableStateOf(Color(0xFF757883)); private set
    var green by mutableStateOf(ONECLIENT_ACCENT); private set
    var onGreen by mutableStateOf(Color.White); private set
    val red = Color(0xFFFF4444)                 // Jace OneClient's danger
    val yellow = Color(0xFFE0B44A)
    val online = Color(0xFF239A60)              // Jace OneClient's success
    var gray by mutableStateOf(Color(0xFF5C6370)); private set
    var light by mutableStateOf(false); private set
    /** Settings -> Appearance -> Less motion */
    var lessMotion by mutableStateOf(false)

    fun apply(theme: String, accent: Color) {
        light = theme == "light"
        when (theme) {
            "midnight" -> { bg = Color(0xFF000000); bg2 = Color(0xFF07080A); panel = Color(0xFF0E1013); text = Color(0xFFE6E8EC); muted = Color(0xFF8B919C); gray = Color(0xFF6B717C) }
            "forest" -> { bg = Color(0xFF0E1512); bg2 = Color(0xFF121B17); panel = Color(0xFF17221D); text = Color(0xFFE6E8EC); muted = Color(0xFF8EA398); gray = Color(0xFF6B717C) }
            "light" -> { bg = Color(0xFFD0D7F3); bg2 = Color(0xFFD9E0F7); panel = Color(0xFFEBF2FF); text = Color(0xFF000000); muted = Color(0xFF4E5661); gray = Color(0xFF7A8290) }
            else -> { bg = Color(0xFF11171C); bg2 = Color(0xFF151C22); panel = Color(0xFF1A2229); text = Color(0xFFD5DBFF); muted = Color(0xFF757883); gray = Color(0xFF5C6370) }
        }
        green = accent
        // readable text on the accent (dark on light accents, white on dark ones)
        onGreen = if (accent.red * 299 + accent.green * 587 + accent.blue * 114 > 140f / 255f * 1000) Color(0xFF0C1410) else Color.White
    }
}

/** Jace OneClient's accent: the color when you haven't picked one. */
val ONECLIENT_ACCENT = Color(0xFF2B4BFF)
const val DEFAULT_ACCENT = "#2b4bff"
val ACCENTS = listOf(DEFAULT_ACCENT, "#3ddc84", "#4f8fd6", "#b07cf0", "#e0605a", "#e0b44a", "#ef7fb4", "#3cc8d8", "#f08a3c")
val THEMES = listOf("dark" to "Dark", "midnight" to "Midnight", "forest" to "Forest", "light" to "Light", "system" to "Match my phone")

fun hexColor(hex: String?, fallback: Color = Color(0xFF3DDC84)): Color =
    hex?.takeIf { Regex("^#[0-9a-fA-F]{6}$").matches(it) }?.let { Color(0xFF000000 or it.drop(1).toLong(16)) } ?: fallback

fun Color.toHex(): String = "#%02x%02x%02x".format((red * 255).toInt(), (green * 255).toInt(), (blue * 255).toInt())

fun statusColor(status: String): Color = when (status) {
    "online" -> JaceColors.online
    "idle" -> JaceColors.yellow
    "dnd" -> JaceColors.red
    else -> JaceColors.gray
}

@Composable
fun JaceTheme(settings: Settings? = null, content: @Composable () -> Unit) {
    val system = isSystemInDarkTheme()
    val theme = when (val t = settings?.theme ?: "dark") { "system" -> if (system) "dark" else "light"; else -> t }
    JaceColors.apply(theme, hexColor(settings?.accent, ONECLIENT_ACCENT))
    JaceColors.lessMotion = settings?.reduce_motion == true
    val c = JaceColors
    val scheme = if (c.light) lightColorScheme(
        primary = c.green, onPrimary = c.onGreen, background = c.bg, onBackground = c.text, surface = c.panel, onSurface = c.text,
        surfaceVariant = c.bg2, onSurfaceVariant = c.muted, error = c.red, surfaceContainer = c.bg2, surfaceContainerHigh = c.panel,
    ) else darkColorScheme(
        primary = c.green, onPrimary = c.onGreen, background = c.bg, onBackground = c.text, surface = c.panel, onSurface = c.text,
        surfaceVariant = c.bg2, onSurfaceVariant = c.muted, error = c.red, surfaceContainer = c.bg2, surfaceContainerHigh = c.panel,
    )
    val density = LocalDensity.current
    val scale = (settings?.font_scale ?: 1.0).coerceIn(0.8, 1.4).toFloat()
    CompositionLocalProvider(LocalDensity provides Density(density.density, density.fontScale * scale)) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
