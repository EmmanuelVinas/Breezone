package com.breezone.app.di

import com.breezone.app.data.Telemetry
import com.posthog.kmp.PostHogContext
import org.koin.mp.KoinPlatform
import kotlin.experimental.ExperimentalNativeApi

/** Swift entry point: `KoinIosKt.doInitKoinIos()` (Kotlin default arguments are not visible from Swift). */
@OptIn(ExperimentalNativeApi::class)
fun initKoinIos() {
    initKoin()
    KoinPlatform.getKoin().get<Telemetry>().start(PostHogContext(), enabled = !Platform.isDebugBinary)
}
