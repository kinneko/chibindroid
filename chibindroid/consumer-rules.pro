# The JNI back end: its native methods are bound by name, and it throws ChibiException by name.
-keep class io.github.kinneko.chibindroid.Native { native <methods>; }
-keep class io.github.kinneko.chibindroid.ChibiException { <init>(java.lang.String); }
