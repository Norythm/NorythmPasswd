package com.norythm.passwd

import android.app.Application
import androidx.lifecycle.DefaultLifecycleObserver
import androidx.lifecycle.LifecycleOwner
import androidx.lifecycle.ProcessLifecycleOwner

class NorythmApp : Application() {
    override fun onCreate() {
        super.onCreate()
        VaultRepository.init(this)

        ProcessLifecycleOwner.get().lifecycle.addObserver(object : DefaultLifecycleObserver {
            override fun onStop(owner: LifecycleOwner) {
                VaultRepository.onAppBackgrounded()
            }

            override fun onStart(owner: LifecycleOwner) {
                VaultRepository.onAppForegrounded()
            }
        })
    }
}
