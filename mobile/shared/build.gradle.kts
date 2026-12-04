import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    alias(libs.plugins.kotlinMultiplatform)
    alias(libs.plugins.androidMultiplatformLibrary)
    alias(libs.plugins.composeMultiplatform)
    alias(libs.plugins.composeCompiler)
    alias(libs.plugins.kotlinxSerialization)
}

// App version shown in Settings, generated from mobile/gradle.properties.
val generatedVersionDir = layout.buildDirectory.dir("generated/breezone/commonMain/kotlin")
val generateAppVersion = tasks.register("generateAppVersion") {
    val version = providers.gradleProperty("breezone.versionName")
    val out = generatedVersionDir
    inputs.property("version", version)
    outputs.dir(out)
    doLast {
        val file = out.get().file("com/breezone/app/AppVersion.kt").asFile
        file.parentFile.mkdirs()
        file.writeText(
            """
            |package com.breezone.app
            |
            |// Generated from mobile/gradle.properties.
            |const val APP_VERSION = "${version.get()}"
            |""".trimMargin(),
        )
    }
}

kotlin {
    listOf(
        iosArm64(),
        iosSimulatorArm64(),
    ).forEach { iosTarget ->
        iosTarget.binaries.framework {
            baseName = "Shared"
            isStatic = true
        }
    }

    android {
        namespace = "com.breezone.app.shared"
        compileSdk {
            version = release(libs.versions.android.compileSdk.get().toInt()) {
                minorApiLevel = libs.versions.android.compileSdkMinor.get().toInt()
            }
        }
        minSdk = libs.versions.android.minSdk.get().toInt()
        compilerOptions {
            jvmTarget = JvmTarget.JVM_11
        }
        androidResources {
            enable = true
        }
    }

    compilerOptions {
        freeCompilerArgs.add("-Xexpect-actual-classes")
    }

    // Crash reports and usage statistics on iOS (data/Telemetry.ios.kt), called from Kotlin.
    swiftPMDependencies {
        iosMinimumDeploymentTarget.set("15.0")
        swiftPackage(
            url = url("https://github.com/firebase/firebase-ios-sdk.git"),
            version = exact(libs.versions.firebase.ios.get()),
            products = listOf(product("FirebaseCore"), product("FirebaseCrashlytics"), product("FirebaseAnalytics")),
        )
    }

    sourceSets {
        commonMain { kotlin.srcDir(generateAppVersion.map { generatedVersionDir.get() }) }
        all {
            languageSettings.optIn("kotlin.time.ExperimentalTime")
        }
        androidMain.dependencies {
            implementation(libs.compose.uiToolingPreview)
            implementation(libs.androidx.activity.compose)
            implementation(libs.ktor.client.okhttp)
            implementation(libs.koin.android)
            // Crash reports and usage statistics (data/Telemetry.android.kt).
            implementation(project.dependencies.platform(libs.firebase.bom))
            implementation(libs.firebase.crashlytics)
            implementation(libs.firebase.analytics)
            // Widgets of the home screen of the phone.
            implementation(libs.glance.appwidget)
            implementation(libs.work.runtime)
            // The live view of the cameras.
            implementation(libs.media3.exoplayer)
            implementation(libs.media3.exoplayer.hls)
            implementation(libs.media3.ui)
        }
        iosMain.dependencies {
            implementation(libs.ktor.client.darwin)
            implementation(libs.multiplatform.settings)
        }
        commonMain.dependencies {
            implementation(libs.compose.runtime)
            implementation(libs.compose.foundation)
            implementation(libs.compose.material3)
            implementation(libs.compose.ui)
            implementation(libs.compose.components.resources)
            implementation(libs.compose.uiToolingPreview)
            implementation(libs.compose.material.icons.core)

            implementation(libs.navigation.compose)
            implementation(libs.androidx.lifecycle.runtimeCompose)
            implementation(libs.androidx.lifecycle.viewmodelCompose)

            implementation(libs.kotlinx.coroutines.core)
            implementation(libs.kotlinx.datetime)
            // Charts: zoom, scroll and touch markers.
            implementation(libs.vico.multiplatform)
            implementation(libs.ktor.client.core)
            // In-app demonstration server (store review, trying the app without hardware).
            implementation(libs.ktor.client.mock)
            implementation(libs.ktor.client.content.negotiation)
            implementation(libs.ktor.serialization.kotlinx.json)

            implementation(libs.koin.core)
            implementation(libs.koin.compose.viewmodel)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
            implementation(libs.kotlinx.coroutines.test)
            // Navigation between installations (ui/InstallationNavigationTest.kt).
            implementation(libs.compose.uiTest)
        }
    }
}

// Texts and other resources: shared/src/commonMain/composeResources (see the
// compose-multiplatform-breezone skill). Accessed through com.breezone.app.resources.Res.
compose.resources {
    packageOfResClass = "com.breezone.app.resources"
    publicResClass = false
    generateResClass = always
}

dependencies {
    androidRuntimeClasspath(libs.compose.uiTooling)
}
