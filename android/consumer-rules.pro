# Kept in an app that shrinks its code (R8): JNA finds its classes and the core's structures by reflection, and
# the core's Kotlin bindings (uniffi, eu.liftradar.trailrider.core) are called from Rust through JNA.
-keep class com.sun.jna.** { *; }
-keep class * implements com.sun.jna.** { *; }
-keep class eu.liftradar.trailrider.core.** { *; }
-dontwarn java.awt.**
