package io.github.kerxs.xxtplus

import android.app.Activity
import android.content.Context
import android.content.res.Resources
import android.os.Build
import android.view.Window
import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.FiniteAnimationSpec
import androidx.compose.animation.core.snap
import androidx.compose.animation.core.tween
import androidx.compose.foundation.IndicationNodeFactory
import androidx.compose.foundation.LocalIndication
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.InteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.LocalRippleConfiguration
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MotionScheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.ContentDrawScope
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.node.DelegatableNode
import androidx.compose.ui.node.DrawModifierNode
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.graphics.drawable.toDrawable
import androidx.core.view.WindowCompat
import kotlinx.coroutines.flow.collectLatest
import kotlinx.coroutines.launch
import org.json.JSONObject

/** Same tokens as the desktop theme.slint (light / dark). */
@Immutable
data class XColors(
    val dark: Boolean,
    val bg: Color, val pane: Color, val surface: Color, val surfaceAlt: Color,
    /** Controls on a card: buttons, switch tracks, the segmented control. */
    val fill: Color,
    val sunken: Color,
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

    /** On the way from this look to another: every colour as far as the others. */
    fun mix(to: XColors, t: Float) = XColors(
        to.dark, lerp(bg, to.bg, t), lerp(pane, to.pane, t), lerp(surface, to.surface, t), lerp(surfaceAlt, to.surfaceAlt, t),
        lerp(fill, to.fill, t), lerp(sunken, to.sunken, t), lerp(border, to.border, t), lerp(borderStrong, to.borderStrong, t),
        lerp(text, to.text, t), lerp(muted, to.muted, t), lerp(faint, to.faint, t),
        lerp(accent, to.accent, t), lerp(accentPressed, to.accentPressed, t), lerp(accentText, to.accentText, t),
        lerp(accentSoft, to.accentSoft, t),
        lerp(success, to.success, t), lerp(successSoft, to.successSoft, t), lerp(warning, to.warning, t),
        lerp(warningSoft, to.warningSoft, t), lerp(danger, to.danger, t), lerp(dangerSoft, to.dangerSoft, t),
    )
}

val LightColors = XColors(
    dark = false,
    bg = Color(0xFFF5F5F5), pane = Color(0xFFEFEFEF), surface = Color(0xFFFFFFFF), surfaceAlt = Color(0xFFF7F7F7),
    fill = Color(0xFFF0F0F0), sunken = Color(0xFFF0F0F0), border = Color(0xFFE5E5E5), borderStrong = Color(0xFFD4D4D4),
    text = Color(0xFF111111), muted = Color(0xFF5F5F63), faint = Color(0xFF8E8E93),
    accent = Color(0xFF111111), accentPressed = Color(0xFF000000), accentText = Color(0xFFFFFFFF), accentSoft = Color(0xFFEBEBEB),
    success = Color(0xFF13865A), successSoft = Color(0xFFE2F5EB), warning = Color(0xFFA86200), warningSoft = Color(0xFFFFF2DB),
    danger = Color(0xFFC8323F), dangerSoft = Color(0xFFFDE8EA),
)

val DarkColors = XColors(
    dark = true,
    bg = Color(0xFF111111), pane = Color(0xFF161616), surface = Color(0xFF1C1C1C), surfaceAlt = Color(0xFF242424),
    fill = Color(0xFF2A2A2A), sunken = Color(0xFF0C0C0C), border = Color(0xFF2A2A2A), borderStrong = Color(0xFF3A3A3A),
    text = Color(0xFFF5F5F5), muted = Color(0xFFA1A1A6), faint = Color(0xFF6E6E73),
    accent = Color(0xFFF5F5F5), accentPressed = Color(0xFFD9D9D9), accentText = Color(0xFF111111), accentSoft = Color(0xFF2C2C2C),
    success = Color(0xFF5FD39B), successSoft = Color(0xFF1E3A2D), warning = Color(0xFFF2C45F), warningSoft = Color(0xFF3D331B),
    danger = Color(0xFFFF8A8A), dangerSoft = Color(0xFF45242A),
)

/** 纯黑: only the backgrounds of the dark look. */
val BlackColors = DarkColors.copy(
    bg = Color(0xFF000000), pane = Color(0xFF060606), surface = Color(0xFF101010), surfaceAlt = Color(0xFF191919),
    fill = Color(0xFF1F1F1F), sunken = Color(0xFF000000), border = Color(0xFF242424),
)

/** The picked colour in one look: itself, pressed, what is written on it, its quiet background. */
@Immutable
data class Shades(val accent: Color, val pressed: Color, val text: Color, val soft: Color)

/** 主题颜色: a picked colour with the shades the core worked out for it (palette.rs). 黑白 is none. */
@Immutable
data class Accent(val color: String, val name: String, val hue: Float, val light: Shades, val dark: Shades) {
    companion object {
        /** The reply of [TaskBridge.palette]; null for 黑白 and for anything that cannot be used. */
        fun read(json: String): Accent? = runCatching {
            val j = JSONObject(json)
            require(j.getBoolean("valid"))
            color(j.getString("color"))
            Accent(j.getString("color"), j.getString("name"), j.getDouble("hue").toFloat(),
                shades(j.getJSONObject("light")), shades(j.getJSONObject("dark")))
        }.getOrNull()

        /** "#RRGGBB" as the core writes it; anything else throws. */
        fun color(text: String): Color {
            require(HEX.matches(text))
            return Color(0xFF000000 or text.drop(1).toLong(16))
        }

        private val HEX = Regex("#[0-9A-Fa-f]{6}")

        private fun shades(j: JSONObject) = Shades(color(j.getString("accent")), color(j.getString("pressed")),
            color(j.getString("text")), color(j.getString("soft")))
    }
}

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
/** The long run-out of what flies across (splash, notices). */
val Glide: Easing = CubicBezierEasing(0.22f, 1f, 0.36f, 1f)

object Dimens {
    val radius = 12.dp
    val radiusLarge = 18.dp
    val radiusDialog = 22.dp
    val gap = 12.dp
    /** Between two cards that have their titles above them. */
    val gapCards = 20.dp
    val pad = 16.dp
}

// not static: while a look fades in only what shows a colour is composed again
val LocalXColors = compositionLocalOf { DarkColors }
val LocalMotion = staticCompositionLocalOf { Motion(true) }

object X {
    val colors: XColors @Composable get() = LocalXColors.current
    val motion: Motion @Composable get() = LocalMotion.current
}

/** UI preferences, like the desktop's: the look (明暗, 纯黑, 主题颜色) and 界面动画. */
object UiPrefs {
    var theme by mutableStateOf("dark")         // system / light / dark
    var black by mutableStateOf(false)          // 纯黑, used whenever the look is dark
    var accent by mutableStateOf<Accent?>(null) // 主题颜色; null is 黑白
        private set
    var glass by mutableStateOf("none")         // 液态玻璃: none / standard / ultra
    var glassPanes by mutableStateOf(false)     // 底板也用液态玻璃: the grounds of what floats too, not only what is pressed
    var motion by mutableStateOf(true)
    var splash by mutableStateOf(true)          // 启动动画
    var alertOnFinish by mutableStateOf(true)   // 运行结束提醒
    var autoUpdate by mutableStateOf(true)      // 启动时检查更新

    // the core's reply for [accent], kept so that starting the app needs no call into the core
    private var shades = ""

    fun load(ctx: Context) {
        val p = ctx.getSharedPreferences("app", Context.MODE_PRIVATE)
        // a value of another type counts as not stored: the app has to start whatever is in there
        fun text(key: String, default: String) = runCatching { p.getString(key, null) }.getOrNull() ?: default
        fun flag(key: String, default: Boolean) = runCatching { p.getBoolean(key, default) }.getOrDefault(default)
        theme = text("theme", "").takeIf { it == "system" || it == "light" } ?: "dark"
        black = flag("black", false)
        shades = text("shades", "")
        accent = Accent.read(shades)?.takeIf { it.color == text("accent", "") }
        glass = text("glass", "").takeIf { glassLevel(it) > 0 } ?: "none"
        glassPanes = flag("glassPanes", false)
        motion = flag("motion", true)
        splash = flag("splash", true)
        alertOnFinish = flag("alertOnFinish", true)
        autoUpdate = flag("autoUpdate", true)
    }

    fun save(ctx: Context) {
        ctx.getSharedPreferences("app", Context.MODE_PRIVATE).edit()
            .putString("theme", theme).putBoolean("black", black)
            .putString("accent", accent?.color ?: "").putString("shades", if (accent == null) "" else shades)
            .putString("glass", glass).putBoolean("glassPanes", glassPanes).putBoolean("motion", motion).putBoolean("splash", splash)
            .putBoolean("alertOnFinish", alertOnFinish).putBoolean("autoUpdate", autoUpdate).apply()
    }

    /** Uses this colour ("#3B82F6", "38f", "hue=210", "" for 黑白); false, and nothing changes, when it is none. */
    fun pickAccent(ctx: Context, text: String): Boolean {
        val reply = runCatching { TaskBridge.palette(ctx, text) }.getOrDefault("")
        val picked = Accent.read(reply)
        if (picked == null && text.isNotBlank()) return false
        shades = reply
        accent = picked
        return true
    }

    /** The system's window before the first frame, from the next start on (Android 12+; before, it is always dark). */
    fun dressStart(activity: Activity) {
        if (Build.VERSION.SDK_INT >= 31) activity.splashScreen.setSplashScreenTheme(when (theme) {
            "light" -> R.style.Theme_XxtPlus_Light
            "system" -> R.style.Theme_XxtPlus_System
            else -> Resources.ID_NULL
        })
    }

    fun isDark(system: Boolean) = when (theme) {
        "light" -> false
        "system" -> system
        else -> true
    }

    /** The colours of a look, with the picked colour in it. */
    fun look(dark: Boolean, black: Boolean = this.black): XColors {
        val base = if (!dark) LightColors else if (black) BlackColors else DarkColors
        val s = accent?.let { if (dark) it.dark else it.light } ?: return base
        return base.copy(accent = s.accent, accentPressed = s.pressed, accentText = s.text, accentSoft = s.soft)
    }
}

/**
 * A new look fades in (Motion.slow), all of it together. Dragging along the rainbow sets the next one
 * before the last is there: it goes on from where it is, without waiting for a first frame each time.
 * A composable of its own, so that a frame of the fade composes what shows a colour and nothing else.
 */
@Composable
private fun Fading(to: XColors, motion: Motion, content: @Composable () -> Unit) {
    val shown = remember { mutableStateOf(to) }
    val lastFrame = remember { longArrayOf(0L) }
    LaunchedEffect(to, motion) {
        val from = shown.value
        val ms = motion.slow * (coroutineContext[MotionDurationScale]?.scaleFactor ?: 1f)
        var start = lastFrame[0]
        while (shown.value != to) {
            val now = if (ms > 0f) withFrameNanos { it } else 0L
            if (start == 0L) start = now
            lastFrame[0] = now
            val t = if (ms > 0f) ((now - start) / 1e6f / ms).coerceIn(0f, 1f) else 1f
            shown.value = if (t >= 1f) to else from.mix(to, OutCubic.transform(t))
        }
        lastFrame[0] = 0L
    }
    CompositionLocalProvider(LocalXColors provides if (motion.enabled) shown.value else to, content = content)
}

/**
 * What a tap does to whatever has no look of its own for it: lights up at once, and fades when it is
 * let go. Instead of Material's ripple, which goes on moving with 界面动画 off.
 */
private data class PressLight(val dark: Boolean, val motion: Motion) : IndicationNodeFactory {
    override fun create(interactionSource: InteractionSource): DelegatableNode = PressLightNode(interactionSource, this)
}

private class PressLightNode(private val source: InteractionSource, private val look: PressLight) :
    Modifier.Node(), DrawModifierNode {
    private val light = Animatable(0f)

    override fun onAttach() {
        coroutineScope.launch {
            var focused = false
            source.interactions.collectLatest {
                when (it) {
                    is FocusInteraction.Focus -> focused = true
                    is FocusInteraction.Unfocus -> focused = false
                }
                if (it is PressInteraction.Press || focused) light.snapTo(1f)
                else light.animateTo(0f, look.motion.normalSpec())
            }
        }
    }

    override fun ContentDrawScope.draw() {
        drawContent()
        if (light.value > 0f) drawRect(if (look.dark) Color.White else Color.Black, alpha = 0.07f * light.value)
    }
}

/** 界面动画 off, for the controls that come with Material: nothing moves. */
private object NoMotion : MotionScheme {
    override fun <T> defaultSpatialSpec(): FiniteAnimationSpec<T> = snap()
    override fun <T> fastSpatialSpec(): FiniteAnimationSpec<T> = snap()
    override fun <T> slowSpatialSpec(): FiniteAnimationSpec<T> = snap()
    override fun <T> defaultEffectsSpec(): FiniteAnimationSpec<T> = snap()
    override fun <T> fastEffectsSpec(): FiniteAnimationSpec<T> = snap()
    override fun <T> slowEffectsSpec(): FiniteAnimationSpec<T> = snap()
}

/**
 * The system bars over [window]. enableEdgeToEdge only follows the system: with the theme fixed here,
 * the time and the battery were dark on dark (or light on light), and the veil behind the buttons was
 * in the system's look too.
 */
@Composable
fun BarsInTheLook(window: Window?, dark: Boolean) = SideEffect {
    if (window != null) {
        if (Build.VERSION.SDK_INT >= 29) window.isNavigationBarContrastEnforced = false
        WindowCompat.getInsetsController(window, window.decorView).run {
            isAppearanceLightStatusBars = !dark
            isAppearanceLightNavigationBars = !dark
        }
    }
}

@Composable
fun AppTheme(content: @Composable () -> Unit) {
    val dark = UiPrefs.isDark(isSystemInDarkTheme())
    val motion = Motion(UiPrefs.motion)
    val c = remember(dark, UiPrefs.black, UiPrefs.accent) { UiPrefs.look(dark) }
    val view = LocalView.current
    val window = (view.context as? Activity)?.window
    BarsInTheLook(window, dark)
    LaunchedEffect(c) {
        // seen while the keyboard or a rotation resizes the window
        window?.setBackgroundDrawable(c.bg.toArgb().toDrawable())
    }
    LaunchedEffect(UiPrefs.theme) { (view.context as? Activity)?.let { UiPrefs.dressStart(it) } }
    // remembered: whoever reads Material's theme is composed again when it is another object
    val scheme = remember(c) { (if (dark) darkColorScheme() else lightColorScheme()).copy(
        primary = c.accent, onPrimary = c.accentText, primaryContainer = c.accentSoft, onPrimaryContainer = c.accent,
        secondary = c.accent, onSecondary = c.accentText, secondaryContainer = c.accentSoft, onSecondaryContainer = c.accent,
        tertiary = c.accent, onTertiary = c.accentText, tertiaryContainer = c.accentSoft, onTertiaryContainer = c.accent,
        background = c.bg, onBackground = c.text, surface = c.surface, onSurface = c.text, surfaceTint = c.surface,
        surfaceVariant = c.surfaceAlt, onSurfaceVariant = c.muted, surfaceContainer = c.surface,
        surfaceContainerLow = c.surface, surfaceContainerLowest = c.surface,
        surfaceContainerHigh = c.surface, surfaceContainerHighest = c.fill,
        inverseSurface = c.text, inverseOnSurface = c.bg, inversePrimary = c.accentText,
        outline = c.borderStrong, outlineVariant = c.border, error = c.danger, onError = Color.White,
        errorContainer = c.dangerSoft, onErrorContainer = c.danger,
    ) }
    val moves = remember(motion) { if (motion.enabled) MotionScheme.standard() else NoMotion }
    MaterialTheme(colorScheme = scheme, motionScheme = moves, typography = XType, shapes = XShapes) {
        CompositionLocalProvider(
            LocalMotion provides motion,
            LocalIndication provides PressLight(dark, motion),
            LocalRippleConfiguration provides if (motion.enabled) LocalRippleConfiguration.current else null,
        ) { Fading(c, motion, content) }
    }
}

// Desktop sizes (px) scaled a little for a phone held at reading distance.
private val XType = Typography(
    headlineSmall = TextStyle(fontSize = 18.sp, lineHeight = 25.sp, fontWeight = FontWeight.SemiBold),
    titleLarge = TextStyle(fontSize = 20.sp, fontWeight = FontWeight.Bold),
    titleMedium = TextStyle(fontSize = 16.sp, fontWeight = FontWeight.SemiBold),
    titleSmall = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.SemiBold),
    bodyLarge = TextStyle(fontSize = 15.sp),
    bodyMedium = TextStyle(fontSize = 14.sp),
    bodySmall = TextStyle(fontSize = 12.sp),
    labelLarge = TextStyle(fontSize = 14.sp, fontWeight = FontWeight.Medium),
    labelMedium = TextStyle(fontSize = 12.sp, fontWeight = FontWeight.SemiBold),
    labelSmall = TextStyle(fontSize = 11.sp),
)

private val XShapes = Shapes(
    extraSmall = RoundedCornerShape(Dimens.radius), small = RoundedCornerShape(Dimens.radius),
    medium = RoundedCornerShape(Dimens.radiusLarge), large = RoundedCornerShape(Dimens.radiusLarge),
    extraLarge = RoundedCornerShape(Dimens.radiusDialog),
)
