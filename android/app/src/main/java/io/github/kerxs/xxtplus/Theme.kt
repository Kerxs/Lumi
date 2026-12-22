package io.github.kerxs.xxtplus

import android.app.Activity
import android.content.Context
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.tween
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.view.WindowCompat

/** Same tokens as the desktop theme.slint (light / dark). */
@Immutable
data class XColors(
    val dark: Boolean,
    val bg: Color, val pane: Color, val surface: Color, val surfaceAlt: Color, val sunken: Color,
    val border: Color, val borderStrong: Color,
    val text: Color, val muted: Color, val faint: Color,
    val accent: Color, val accentPressed: Color, val accentText: Color, val accentSoft: Color,
    val success: Color, val successSoft: Color, val warning: Color, val warningSoft: Color,
    val danger: Color, val dangerSoft: Color,
) {
    fun levelColor(level: String) = when (level) {
        "ERROR", "CRITICAL" -> danger
        "WARNING" -> warning
        "SUCCESS" -> success
        else -> muted
    }
}

val LightColors = XColors(
    dark = false,
    bg = Color(0xFFF5F5F5), pane = Color(0xFFEFEFEF), surface = Color(0xFFFFFFFF), surfaceAlt = Color(0xFFF7F7F7),
    sunken = Color(0xFFF0F0F0), border = Color(0xFFE5E5E5), borderStrong = Color(0xFFD4D4D4),
    text = Color(0xFF111111), muted = Color(0xFF5F5F63), faint = Color(0xFF8E8E93),
    accent = Color(0xFF111111), accentPressed = Color(0xFF000000), accentText = Color(0xFFFFFFFF), accentSoft = Color(0xFFEBEBEB),
    success = Color(0xFF13865A), successSoft = Color(0xFFE2F5EB), warning = Color(0xFFA86200), warningSoft = Color(0xFFFFF2DB),
    danger = Color(0xFFC8323F), dangerSoft = Color(0xFFFDE8EA),
)

val DarkColors = XColors(
    dark = true,
    bg = Color(0xFF111111), pane = Color(0xFF161616), surface = Color(0xFF1C1C1C), surfaceAlt = Color(0xFF242424),
    sunken = Color(0xFF0C0C0C), border = Color(0xFF2A2A2A), borderStrong = Color(0xFF3A3A3A),
    text = Color(0xFFF5F5F5), muted = Color(0xFFA1A1A6), faint = Color(0xFF6E6E73),
    accent = Color(0xFFF5F5F5), accentPressed = Color(0xFFD9D9D9), accentText = Color(0xFF111111), accentSoft = Color(0xFF2C2C2C),
    success = Color(0xFF5FD39B), successSoft = Color(0xFF1E3A2D), warning = Color(0xFFF2C45F), warningSoft = Color(0xFF3D331B),
    danger = Color(0xFFFF8A8A), dangerSoft = Color(0xFF45242A),
)

/** Desktop Theme.fast / normal / slow; all 0 when 界面动画 is off (like Theme.motion). */
@Immutable
data class Motion(val enabled: Boolean) {
    val fast get() = if (enabled) 140 else 0
    val normal get() = if (enabled) 240 else 0
    val slow get() = if (enabled) 380 else 0
    fun <T> fastSpec(): FiniteAnimationSpec<T> = tween(fast, easing = OutCubic)
    fun <T> normalSpec(): FiniteAnimationSpec<T> = tween(normal, easing = OutCubic)
    fun <T> slowSpec(): FiniteAnimationSpec<T> = tween(slow, easing = OutCubic)
}

val OutCubic: Easing = CubicBezierEasing(0.33f, 1f, 0.68f, 1f)
val OutBack: Easing = CubicBezierEasing(0.34f, 1.56f, 0.64f, 1f)

object Dimens {
    val radius = 10.dp
    val radiusLarge = 14.dp
    val gap = 12.dp
    val pad = 16.dp
}

val LocalXColors = staticCompositionLocalOf { LightColors }
val LocalMotion = staticCompositionLocalOf { Motion(true) }

object X {
    val colors: XColors @Composable get() = LocalXColors.current
    val motion: Motion @Composable get() = LocalMotion.current
}

/** UI preferences, like the desktop's: theme (system / light / dark) and 界面动画. */
object UiPrefs {
    var theme by mutableStateOf("system")
    var motion by mutableStateOf(true)
    var splash by mutableStateOf(true)          // 启动动画
    var alertOnFinish by mutableStateOf(true)   // 运行结束提醒
    var autoUpdate by mutableStateOf(true)      // 启动时检查更新

    fun load(ctx: Context) {
        val p = ctx.getSharedPreferences("app", Context.MODE_PRIVATE)
        theme = p.getString("theme", "system") ?: "system"
        motion = p.getBoolean("motion", true)
        splash = p.getBoolean("splash", true)
        alertOnFinish = p.getBoolean("alertOnFinish", true)
        autoUpdate = p.getBoolean("autoUpdate", true)
    }

    fun save(ctx: Context) {
        ctx.getSharedPreferences("app", Context.MODE_PRIVATE).edit()
            .putString("theme", theme).putBoolean("motion", motion).putBoolean("splash", splash)
            .putBoolean("alertOnFinish", alertOnFinish).putBoolean("autoUpdate", autoUpdate).apply()
    }
}

@Composable
fun AppTheme(content: @Composable () -> Unit) {
    val dark = when (UiPrefs.theme) {
        "light" -> false
        "dark" -> true
        else -> isSystemInDarkTheme()
    }
    // enableEdgeToEdge only follows the system: with the theme fixed here, the time and the battery
    // were dark on dark (or light on light).
    val view = LocalView.current
    SideEffect {
        val window = (view.context as? Activity)?.window ?: return@SideEffect
        WindowCompat.getInsetsController(window, view).run {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }
    val c = if (dark) DarkColors else LightColors
    val base = if (dark) darkColorScheme() else lightColorScheme()
    val scheme = base.copy(
        primary = c.accent, onPrimary = c.accentText, primaryContainer = c.accentSoft, onPrimaryContainer = c.accent,
        secondary = c.accent, onSecondary = c.accentText, secondaryContainer = c.accentSoft, onSecondaryContainer = c.accent,
        background = c.bg, onBackground = c.text, surface = c.surface, onSurface = c.text,
        surfaceVariant = c.surfaceAlt, onSurfaceVariant = c.muted, surfaceContainer = c.surface,
        surfaceContainerLow = c.surface, surfaceContainerHigh = c.surfaceAlt, surfaceContainerHighest = c.sunken,
        outline = c.borderStrong, outlineVariant = c.border, error = c.danger, onError = Color.White,
        errorContainer = c.dangerSoft, onErrorContainer = c.danger,
    )
    // Desktop sizes (px) scaled a little for a phone held at reading distance.
    val type = Typography(
        titleLarge = TextStyle(fontSize = 20.sp, fontWeight = FontWeight.Bold, color = c.text),
        titleMedium = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.SemiBold),
        titleSmall = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.SemiBold),
        bodyLarge = TextStyle(fontSize = 15.sp),
        bodyMedium = TextStyle(fontSize = 14.sp),
        bodySmall = TextStyle(fontSize = 12.sp),
        labelLarge = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.Medium),
        labelMedium = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.SemiBold),
        labelSmall = TextStyle(fontSize = 11.sp),
    )
    CompositionLocalProvider(LocalXColors provides c, LocalMotion provides Motion(UiPrefs.motion)) {
        MaterialTheme(colorScheme = scheme, typography = type, content = content)
    }
}
