package com.breezone.app.data

import android.app.Application
import com.posthog.kmp.PostHogContext

fun Telemetry.start(application: Application, enabled: Boolean) = start(PostHogContext(application), enabled)
