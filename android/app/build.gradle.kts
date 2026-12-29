import org.gradle.api.GradleException
import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

val keystorePropsFile = rootProject.file("keystore.properties")
val keystoreProps = Properties().apply {
    if (keystorePropsFile.exists()) {
        keystorePropsFile.inputStream().use { load(it) }
    }
}

fun requireKeystoreProp(name: String): String {
    val value = keystoreProps.getProperty(name)?.trim()
    if (value.isNullOrEmpty()) {
        throw GradleException("Missing or blank '$name' in keystore.properties required for release signing.")
    }
    return value
}

val hasValidReleaseSigning = keystorePropsFile.exists() && run {
    val requiredKeys = listOf("storeFile", "storePassword", "keyAlias", "keyPassword")
    val allPresent = requiredKeys.all { !keystoreProps.getProperty(it).isNullOrBlank() }
    if (!allPresent) {
        false
    } else {
        rootProject.file(keystoreProps.getProperty("storeFile").trim()).exists()
    }
}

val isReleaseBuildRequested = gradle.startParameter.taskNames.any { task ->
    val lower = task.lowercase()
    lower.contains("release") && !lower.contains("test") && !lower.contains("lint")
}

if (isReleaseBuildRequested && !hasValidReleaseSigning) {
    throw GradleException(
        "Release build requires keystore.properties with valid non-blank storeFile, storePassword, keyAlias, and keyPassword (and an existing keystore file). Debug signing fallback is disabled.",
    )
}

android {
    namespace = "com.laptopcontrol.app"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.laptopcontrol.app"
        minSdk = 26
        targetSdk = 35
        versionCode = 1
        versionName = "0.1.0"

        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    signingConfigs {
        create("release") {
            if (hasValidReleaseSigning) {
                storeFile = rootProject.file(requireKeystoreProp("storeFile"))
                storePassword = requireKeystoreProp("storePassword")
                keyAlias = requireKeystoreProp("keyAlias")
                keyPassword = requireKeystoreProp("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            if (hasValidReleaseSigning) {
                signingConfig = signingConfigs.getByName("release")
            }
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    buildFeatures {
        compose = true
        buildConfig = true
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.ui)
    implementation(libs.androidx.ui.graphics)
    implementation(libs.androidx.ui.tooling.preview)
    implementation(libs.androidx.material3)
    implementation(libs.androidx.material.icons.extended)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.okhttp)
    implementation(libs.androidx.biometric)
    implementation(libs.androidx.datastore.preferences)
    implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle)
    implementation(libs.androidx.camera.view)
    implementation(libs.mlkit.barcode.scanning)

    testImplementation(libs.junit)
    debugImplementation(libs.androidx.ui.tooling)
}
