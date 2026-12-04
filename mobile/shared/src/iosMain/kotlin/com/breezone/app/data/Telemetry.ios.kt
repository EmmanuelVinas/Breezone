package com.breezone.app.data

import kotlinx.cinterop.ExperimentalForeignApi
import platform.Foundation.NSBundle
import swiftPMImport.Breezone.shared.FIRAnalytics
import swiftPMImport.Breezone.shared.FIRApp
import swiftPMImport.Breezone.shared.FIRCrashlytics
import swiftPMImport.Breezone.shared.FIRExceptionModel
import swiftPMImport.Breezone.shared.FIRStackFrame
import swiftPMImport.Breezone.shared.kFIREventScreenView
import swiftPMImport.Breezone.shared.kFIRParameterScreenClass
import swiftPMImport.Breezone.shared.kFIRParameterScreenName
import kotlin.experimental.ExperimentalNativeApi

/** Starts Firebase, unless the build has no Firebase configuration (GoogleService-Info.plist). */
fun Telemetry.startFirebase(enabled: Boolean) {
    if (NSBundle.mainBundle.pathForResource("GoogleService-Info", ofType = "plist") != null) start(FirebaseSink(), enabled)
}

// Collection is off in Info.plist until the user's choices are applied here.
@OptIn(ExperimentalForeignApi::class)
private class FirebaseSink : TelemetrySink {
    override fun start(crashReports: Boolean, usage: Boolean) {
        FIRApp.configure()
        setCrashReports(crashReports)
        setUsage(usage)
        recordKotlinCrashes()
    }

    override fun setCrashReports(on: Boolean) = FIRCrashlytics.crashlytics().setCrashlyticsCollectionEnabled(on)

    override fun setUsage(on: Boolean) = FIRAnalytics.setAnalyticsCollectionEnabled(on)

    override fun screen(name: String, properties: Map<String, String>) {
        val event = kFIREventScreenView ?: return
        FIRAnalytics.logEventWithName(event, mapOf<Any?, Any?>(kFIRParameterScreenName to name, kFIRParameterScreenClass to name) + properties)
    }

    // A Kotlin exception ends in abort(): Crashlytics would only see the signal, without the
    // exception and its Kotlin stack, so they are recorded before the app stops.
    @OptIn(ExperimentalNativeApi::class)
    private fun recordKotlinCrashes() {
        val previous = getUnhandledExceptionHook()
        setUnhandledExceptionHook { e ->
            val model = FIRExceptionModel.exceptionModelWithName(e::class.qualifiedName ?: "Throwable", reason = e.message ?: "")
            model.setStackTrace(e.getStackTrace().map { FIRStackFrame.stackFrameWithSymbol(it, file = "", line = 0) })
            FIRCrashlytics.crashlytics().recordExceptionModel(model)
            previous?.invoke(e) ?: terminateWithUnhandledException(e)
        }
    }
}
