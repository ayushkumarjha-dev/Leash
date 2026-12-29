# ProGuard / R8 rules for Leash (LaptopControl)

# Strip verbose, debug, and info logs from release builds
-assumenosideeffects class android.util.Log {
    public static int v(...);
    public static int d(...);
    public static int i(...);
}

# Preserve app data / UI model classes referenced across Compose and state
-keep class com.laptopcontrol.app.data.** { *; }
-keep class com.laptopcontrol.app.ui.model.** { *; }
-keep class com.laptopcontrol.app.network.PairingPayload { *; }
-keep class com.laptopcontrol.app.network.ApiHttpException { *; }

# OkHttp / Okio optional platform dependencies
-dontwarn okhttp3.**
-dontwarn okio.**
-dontwarn org.conscrypt.**
-dontwarn org.bouncycastle.**
-dontwarn org.openjsse.**
-dontwarn javax.annotation.**

# ML Kit Barcode Scanning & CameraX
-keep class com.google.mlkit.** { *; }
-dontwarn com.google.mlkit.**
-keep class androidx.camera.** { *; }
-keep interface androidx.camera.** { *; }

# AndroidX Biometric / DataStore / Lifecycle
-keep class androidx.biometric.** { *; }
-keepclassmembers class * extends androidx.lifecycle.ViewModel {
    <init>(...);
}
-keepclassmembers class * extends androidx.lifecycle.AndroidViewModel {
    <init>(android.app.Application);
}

# Keep Kotlin metadata for reflection if needed by Compose/navigation
-keepattributes *Annotation*,Signature,InnerClasses,EnclosingMethod
-keepattributes SourceFile,LineNumberTable
-renamesourcefileattribute SourceFile
