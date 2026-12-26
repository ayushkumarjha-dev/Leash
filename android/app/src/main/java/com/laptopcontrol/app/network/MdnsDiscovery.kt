package com.laptopcontrol.app.network

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume

/**
 * Discovers LaptopControl (`_laptopcontrol._tcp.`) on the local Wi-Fi or hotspot via NsdManager.
 */
object MdnsDiscovery {
    private const val SERVICE_TYPE = "_laptopcontrol._tcp."

    suspend fun discoverFirst(
        context: Context,
        expectedFingerprint: String? = null,
        timeoutMs: Long = 2_500L,
    ): String? = withTimeoutOrNull(timeoutMs) {
        suspendCancellableCoroutine { cont ->
            val nsd = context.getSystemService(Context.NSD_SERVICE) as? NsdManager
            if (nsd == null) {
                cont.resume(null)
                return@suspendCancellableCoroutine
            }

            var discoveryListener: NsdManager.DiscoveryListener? = null
            fun stopQuietly() {
                discoveryListener?.let { runCatching { nsd.stopServiceDiscovery(it) } }
            }

            val listener = object : NsdManager.DiscoveryListener {
                override fun onStartDiscoveryFailed(serviceType: String?, errorCode: Int) {
                    stopQuietly()
                    if (cont.isActive) cont.resume(null)
                }

                override fun onStopDiscoveryFailed(serviceType: String?, errorCode: Int) = Unit
                override fun onDiscoveryStarted(serviceType: String?) = Unit
                override fun onDiscoveryStopped(serviceType: String?) = Unit
                override fun onServiceLost(serviceInfo: NsdServiceInfo?) = Unit

                override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                    @Suppress("DEPRECATION")
                    nsd.resolveService(
                        serviceInfo,
                        object : NsdManager.ResolveListener {
                            override fun onResolveFailed(info: NsdServiceInfo?, errorCode: Int) = Unit

                            override fun onServiceResolved(resolved: NsdServiceInfo) {
                                val fpAttr = resolved.attributes["fp"]?.let { String(it, Charsets.UTF_8) }
                                if (!expectedFingerprint.isNullOrBlank() &&
                                    !fpAttr.isNullOrBlank() &&
                                    !fpAttr.equals(expectedFingerprint, ignoreCase = true)
                                ) {
                                    return
                                }
                                @Suppress("DEPRECATION")
                                val host = resolved.host?.hostAddress ?: return
                                val port = resolved.port
                                stopQuietly()
                                if (cont.isActive) cont.resume("$host:$port")
                            }
                        },
                    )
                }
            }
            discoveryListener = listener
            runCatching {
                nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
            }.onFailure {
                if (cont.isActive) cont.resume(null)
            }
            cont.invokeOnCancellation { stopQuietly() }
        }
    }
}
