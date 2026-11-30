# R8 rules for the release and staging builds (isMinifyEnabled = true).
#
# AGP already applies the android-optimize defaults plus every rule the AARs ship
# (Compose, Material 3, Navigation, lifecycle, media3 and JankStats all carry their own),
# so this file only has to cover what R8 cannot see: reflection, JNI and anything whose
# NAME is data rather than code.

# ---- settings are persisted by enum constant name ----
#
# SettingsStore writes Quality.name / ThemeChoice.name into SharedPreferences and reads
# them back by comparing against `entries`, and the Settings screen shows ThemeChoice.name
# as the chip label. Obfuscating those fields would silently reset the owner's settings on
# the first staging install and put "a"/"b" on the chips.
-keepclassmembers enum com.vanwaaij.dunlin.** {
    public static **[] values();
    public static ** valueOf(java.lang.String);
    <fields>;
}

# ---- phase 8: the UniFFI / JNA bridge ----
#
# Not referenced yet (backend/rust/RustBackend.kt is a stub and no UniFFI dependency is
# declared), but the rules belong with the build type that needs them rather than in a
# commit three phases later. UniFFI's generated Kotlin calls into the Rust library through
# JNA, which resolves everything by name at runtime: JNA maps Java method names to native
# symbols, and Structure subclasses have their fields read reflectively in declaration
# order. R8 renaming any of it breaks the FFI at the first call, not at build time.
-keep class com.sun.jna.** { *; }
-keep interface com.sun.jna.** { *; }
-keepclassmembers class * extends com.sun.jna.Structure {
    <fields>;
}
-keep class * implements com.sun.jna.Library { *; }
-keep class * implements com.sun.jna.Callback { *; }
# The whole generated package: UniFFI's callback interfaces are called *from* Rust, so R8
# sees no caller for them and would otherwise shrink them away.
-keep class uniffi.** { *; }
# JNA is one jar for every platform, so it carries a desktop helper
# (com.sun.jna.Native$AWT) that names java.awt.Component / GraphicsEnvironment /
# HeadlessException / Window. There is no java.awt on Android and nothing here calls that
# helper, but the keep rule above means R8 does trace it, and a missing class is an R8
# error rather than a warning. This is the documented JNA-on-Android rule; without it the
# staging and release builds do not minify at all.
-dontwarn java.awt.**

# ---- not used yet ----
#
# kotlinx.serialization is NOT a dependency of this module (nothing is serialized: the fake
# backend is in memory and the settings are SharedPreferences primitives). Its rules are
# deliberately absent rather than copied in dead; add them with the dependency, if ever.

# ---- keep our own stack traces readable ----
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile
