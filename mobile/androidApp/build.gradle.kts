import java.util.Properties
import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.androidApplication)
    alias(libs.plugins.composeCompiler)
}

// Firebase (crash reports, usage statistics): its configuration is not committed. Without
// google-services.json the app builds and sends nothing (see data/Telemetry.kt).

dependencies {
    implementation(projects.shared)
    implementation(libs.androidx.activity.compose)
    implementation(libs.compose.foundation)
    implementation(libs.koin.android)
}

// Release signing (never committed): mobile/docs/stores/android/keystore.properties (see the
// README of that folder), or mobile/keystore.properties.
//   storeFile=keys/breezone-upload.jks   (relative to the properties file, or absolute)
//   storePassword=…
//   keyAlias=upload
//   keyPassword=…
val keystoreFile = listOf(rootProject.file("docs/stores/android/keystore.properties"), rootProject.file("keystore.properties"))
    .firstOrNull { it.exists() }
val keystoreProperties = Properties().apply {
    keystoreFile?.inputStream()?.use { load(it) }
}

// -Pbreezone.smokeTest=true: the release build (minified by R8) signed with the debug key and with
// its own package, to launch it on a device or emulator next to the store version
// (scripts/android-release-smoke.sh). R8 breaks only what the debug build never shows.
val smokeTest = findProperty("breezone.smokeTest") == "true"

// Firebase (crash reports, usage statistics) for the store build only: its configuration is not
// committed and knows only the store package. Without it the app sends nothing (data/Telemetry.kt).
if (file("google-services.json").exists()) {
    apply(plugin = libs.plugins.googleServices.get().pluginId)
    apply(plugin = libs.plugins.firebaseCrashlytics.get().pluginId)
    tasks.configureEach {
        if (name == "processDebugGoogleServices" || (smokeTest && name == "processReleaseGoogleServices")) enabled = false
    }
}

android {
    namespace = "com.breezone.app"
    compileSdk {
        version = release(libs.versions.android.compileSdk.get().toInt()) {
            minorApiLevel = libs.versions.android.compileSdkMinor.get().toInt()
        }
    }

    defaultConfig {
        applicationId = "com.breezone.app"
        minSdk = libs.versions.android.minSdk.get().toInt()
        targetSdk = libs.versions.android.targetSdk.get().toInt()
        versionCode = (findProperty("breezone.versionCode") as String).toInt()
        versionName = findProperty("breezone.versionName") as String
        buildConfigField("boolean", "TELEMETRY", "false")
    }
    buildFeatures {
        buildConfig = true
    }
    signingConfigs {
        if (keystoreProperties.isNotEmpty()) {
            create("release") {
                storeFile = keystoreFile!!.parentFile.resolve(keystoreProperties.getProperty("storeFile"))
                storePassword = keystoreProperties.getProperty("storePassword")
                keyAlias = keystoreProperties.getProperty("keyAlias")
                keyPassword = keystoreProperties.getProperty("keyPassword")
            }
        }
    }
    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
    buildTypes {
        // Installed next to the store version: its own package, name and data (sessions, servers).
        getByName("debug") {
            applicationIdSuffix = ".debug"
            versionNameSuffix = "-debug"
        }
        getByName("release") {
            // R8: shrinks, optimizes and obfuscates the DEX (Play Console "DEX optimization").
            // The mapping file ships inside the AAB, so Play deobfuscates crash stack traces.
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (smokeTest) {
                applicationIdSuffix = ".smoke"
                versionNameSuffix = "-smoke"
                signingConfig = signingConfigs.getByName("debug")
            } else {
                signingConfig = signingConfigs.findByName("release")
                // Crash reports and usage statistics: store builds only (data/Telemetry.kt).
                buildConfigField("boolean", "TELEMETRY", "true")
            }
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }
}

kotlin {
    compilerOptions {
        jvmTarget = JvmTarget.JVM_11
    }
}
