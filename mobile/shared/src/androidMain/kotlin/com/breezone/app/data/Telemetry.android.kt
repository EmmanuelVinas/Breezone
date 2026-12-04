package com.breezone.app.data

import android.app.Application
import android.os.Bundle
import com.google.firebase.FirebaseApp
import com.google.firebase.analytics.FirebaseAnalytics
import com.google.firebase.crashlytics.FirebaseCrashlytics

/** Starts Firebase, unless the build has no Firebase configuration (google-services.json). */
fun Telemetry.start(application: Application, enabled: Boolean) {
    if (FirebaseApp.getApps(application).isNotEmpty()) start(FirebaseSink(application), enabled)
}

// Collection is off in the manifest until the user's choices are applied here.
private class FirebaseSink(private val application: Application) : TelemetrySink {
    private val analytics by lazy { FirebaseAnalytics.getInstance(application) }

    override fun start(crashReports: Boolean, usage: Boolean) {
        setCrashReports(crashReports)
        setUsage(usage)
    }

    override fun setCrashReports(on: Boolean) = FirebaseCrashlytics.getInstance().setCrashlyticsCollectionEnabled(on)

    override fun setUsage(on: Boolean) = analytics.setAnalyticsCollectionEnabled(on)

    override fun screen(name: String, properties: Map<String, String>) {
        val params = Bundle().apply {
            putString(FirebaseAnalytics.Param.SCREEN_NAME, name)
            putString(FirebaseAnalytics.Param.SCREEN_CLASS, name)
            properties.forEach { (key, value) -> putString(key, value) }
        }
        analytics.logEvent(FirebaseAnalytics.Event.SCREEN_VIEW, params)
    }
}
