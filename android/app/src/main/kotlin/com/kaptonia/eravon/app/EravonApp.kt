package com.kaptonia.eravon.app

import android.app.Application

class EravonApp : Application() {
    lateinit var host: Host
        private set

    override fun onCreate() {
        super.onCreate()
        host = Host(this)
        host.start()
    }
}
