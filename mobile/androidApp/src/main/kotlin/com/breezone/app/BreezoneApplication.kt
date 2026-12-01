package com.breezone.app

import android.app.Application
import com.breezone.app.data.Telemetry
import com.breezone.app.data.start
import com.breezone.app.di.initKoin
import org.koin.android.ext.koin.androidContext

class BreezoneApplication : Application() {
    override fun onCreate() {
        super.onCreate()
        val koin = initKoin { androidContext(this@BreezoneApplication) }.koin
        koin.get<Telemetry>().start(this, enabled = BuildConfig.TELEMETRY)
    }
}
