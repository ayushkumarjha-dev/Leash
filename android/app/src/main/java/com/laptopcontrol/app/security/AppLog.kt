package com.laptopcontrol.app.security

import android.util.Log
import com.laptopcontrol.app.BuildConfig

/**
 * Debug-only logger wrapper so release builds never leak URLs, IPs, tokens, or exception details.
 */
object AppLog {
    fun d(tag: String, message: String) {
        if (BuildConfig.DEBUG) {
            Log.d(tag, message)
        }
    }

    fun i(tag: String, message: String) {
        if (BuildConfig.DEBUG) {
            Log.i(tag, message)
        }
    }

    fun w(tag: String, message: String) {
        if (BuildConfig.DEBUG) {
            Log.w(tag, message)
        }
    }
}
