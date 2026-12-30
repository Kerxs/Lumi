# Code shrinking for the release APK. The native task core (libxxtplus.so) calls back into Kotlin
# methods by name: TaskService.Sink.emit(String), the run's event sink, and the screen of 屏幕读题
# (ScreenReadService.Reader: snapshot / act / screenshot / place / tint / stopped / byItself / report). The JNI functions themselves
# are kept by the default rules (native methods keep their names).
-keep class io.github.kerxs.xxtplus.TaskService$Sink { public void emit(java.lang.String); }
-keep class io.github.kerxs.xxtplus.ScreenReadService$Reader {
    public java.lang.String snapshot();
    public java.lang.String act(java.lang.String);
    public java.lang.String screenshot();
    public java.lang.String place(java.lang.String);
    public java.lang.String tint(java.lang.String);
    public java.lang.String stopped();
    public java.lang.String byItself();
    public void report(java.lang.String);
}
-keep class io.github.kerxs.xxtplus.NativeBridge { native <methods>; }
-keepattributes *Annotation*, Signature, InnerClasses, EnclosingMethod
