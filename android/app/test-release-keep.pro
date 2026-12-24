# Only with -Pxxtplus.testRelease=true (never in a published APK): the test APK calls the Kotlin
# standard library inside the app under its real names, so keep them. Of the app's own classes only the ones the tests call are kept: the
# Sink callback the native library needs is still tested as shrunk.
-keep class kotlin.** { *; }
-keep class androidx.tracing.** { *; }
# The tests call these app classes directly.
-keep class io.github.kerxs.xxtplus.TaskBridge { *; }
-keep class io.github.kerxs.xxtplus.NativeBridge { *; }
-keep class io.github.kerxs.xxtplus.Guide { *; }
-keep class io.github.kerxs.xxtplus.Updater { *; }
-keep class io.github.kerxs.xxtplus.UiPrefs { *; }
-keep class io.github.kerxs.xxtplus.Accent** { *; }
-keep class io.github.kerxs.xxtplus.XColors { *; }
-keep class io.github.kerxs.xxtplus.ThemeKt { *; }
-keep class io.github.kerxs.xxtplus.GlassKt { *** glassLimits(...); }
-keep class io.github.kerxs.xxtplus.RunNotice** { *; }
-keep class androidx.compose.ui.graphics.Color { *; }
-keep class androidx.core.view.WindowCompat { *; }
-keep class androidx.core.view.WindowInsetsControllerCompat { *; }
