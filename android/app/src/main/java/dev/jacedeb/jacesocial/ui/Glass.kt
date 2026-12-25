package dev.jacedeb.jacesocial.ui

import android.os.Build
import android.provider.Settings as SystemSettings
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBarColors
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.blur
import androidx.compose.ui.draw.clip
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.semantics.Role
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlin.math.max

// Jace Social's look on Android: the website's "glass + glow" (server/app/globals.css) and the
// iPhone app's (ios/JaceSocialKit/.../Glass.swift). Soft green, purple and blue glows sit behind
// everything (JaceBackdrop: the green is your accent colour); content sits on translucent frosted
// panels with rounded corners (Modifier.glass); controls that float - the tab bar, the message box,
// call buttons - are glass capsules and circles.
//
// Smooth scrolling: the only blur is the backdrop's, on Android 12+ (RenderEffect via Modifier.blur),
// and the backdrop never changes while you scroll, so its layer is drawn once and reused. Panels are
// plain translucent colour over it (no blur per frame). Android 8-11 get the same glows without blur.
// Nothing animates forever: the glows fade in once when the app opens (not at all with the
// system's "Remove animations" or Settings -> Appearance -> Less motion).

/** The website's other two glow colours (--purple, --blue). */
val GLOW_PURPLE = Color(0xFFB07CF0)
val GLOW_BLUE = Color(0xFF4F8FD6)

/** How see-through a panel is (the website's --glass-soft / --glass / --glass-strong). */
enum class GlassLevel(val alpha: Float) { Soft(0.45f), Normal(0.52f), Strong(0.68f) }

val GlassShape = RoundedCornerShape(22.dp)

/** Animations are off: Android's "Remove animations" (animator scale 0) or Less motion in Settings. */
@Composable
fun animationsOff(): Boolean {
    val context = LocalContext.current
    val less = JaceColors.lessMotion
    val scale = remember { runCatching { SystemSettings.Global.getFloat(context.contentResolver, SystemSettings.Global.ANIMATOR_DURATION_SCALE, 1f) }.getOrDefault(1f) }
    return less || scale == 0f
}

/** The glows behind every screen (the website's body::before). Follows the theme and the accent. */
@Composable
fun JaceBackdrop(modifier: Modifier = Modifier, animate: Boolean = true) {
    val c = JaceColors
    val off = animationsOff()
    val appear = remember { Animatable(if (animate && !off) 0f else 1f) }
    LaunchedEffect(Unit) { if (appear.value < 1f) appear.animateTo(1f, tween(700)) }
    val dark = !c.light
    val accent = c.green
    val blurred = Build.VERSION.SDK_INT >= Build.VERSION_CODES.S
    Box(modifier.fillMaxSize().background(c.bg)) {
        Canvas(Modifier.fillMaxSize()
            .then(if (blurred) Modifier.blur(48.dp, BlurredEdgeTreatment.Unbounded) else Modifier)
            .alpha(appear.value)) {
            val w = size.width
            val h = size.height
            val r = max(w, h) * 0.55f
            fun glow(color: Color, strength: Float, radius: Float, at: Offset) {
                drawCircle(Brush.radialGradient(
                    0f to color.copy(alpha = strength), 0.45f to color.copy(alpha = strength * 0.35f), 1f to Color.Transparent,
                    center = at, radius = radius), radius = radius, center = at)
            }
            glow(accent, if (dark) 0.42f else 0.30f, r, Offset(w * 0.12f, h * 0.14f))
            glow(GLOW_PURPLE, if (dark) 0.38f else 0.24f, r * 0.9f, Offset(w * 0.92f, h * 0.22f))
            glow(GLOW_BLUE, if (dark) 0.26f else 0.18f, r, Offset(w * 0.6f, h * 0.95f))
        }
    }
}

/** A frosted glass panel: translucent panel colour, a hairline edge and a soft sheen at the top. */
fun Modifier.glass(shape: Shape = GlassShape, level: GlassLevel = GlassLevel.Normal, tint: Color? = null, edge: Boolean = true): Modifier {
    val c = JaceColors
    val base = tint?.copy(alpha = 0.85f) ?: c.panel.copy(alpha = level.alpha)
    val sheen = Brush.verticalGradient(listOf(Color.White.copy(alpha = if (c.light) 0.22f else 0.05f), Color.Transparent))
    return this.clip(shape).background(base, shape).background(sheen, shape)
        .then(if (edge) Modifier.border(1.dp, c.text.copy(alpha = 0.09f), shape) else Modifier)
}

/** A list row as a soft glass pill (chats, channels, members). */
fun Modifier.pill(selected: Boolean = false): Modifier =
    this.padding(horizontal = 10.dp, vertical = 3.dp)
        .glass(RoundedCornerShape(18.dp), GlassLevel.Soft, tint = if (selected) JaceColors.green.copy(alpha = 0.22f) else null)

/** Title bars over the glows: see-through, a little glass when content scrolls under them. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun glassBarColors(): TopAppBarColors = TopAppBarDefaults.topAppBarColors(
    containerColor = Color.Transparent, scrolledContainerColor = JaceColors.bg.copy(alpha = 0.72f))

/** A round glass button with an icon (call controls, the message box). */
@Composable
fun GlassIconButton(icon: ImageVector, label: String, size: Dp = 44.dp, tint: Color? = null, foreground: Color = JaceColors.text,
                    enabled: Boolean = true, onClick: () -> Unit) {
    GlassCircle(size, tint, enabled, label, onClick) {
        Icon(icon, label, tint = if (enabled) foreground else foreground.copy(alpha = 0.4f), modifier = Modifier.size(size * 0.46f))
    }
}

/** A round glass button with an emoji or a symbol. */
@Composable
fun GlassTextButton(text: String, label: String, size: Dp = 58.dp, tint: Color? = null, onClick: () -> Unit) {
    GlassCircle(size, tint, true, label, onClick) { Text(text, style = androidx.compose.material3.MaterialTheme.typography.titleLarge) }
}

@Composable
private fun GlassCircle(size: Dp, tint: Color?, enabled: Boolean, label: String, onClick: () -> Unit, content: @Composable BoxScope.() -> Unit) {
    Box(Modifier.size(size).glass(CircleShape, GlassLevel.Normal, tint = tint)
        .clickable(enabled = enabled, onClickLabel = label, role = Role.Button, onClick = onClick),
        contentAlignment = Alignment.Center, content = content)
}
