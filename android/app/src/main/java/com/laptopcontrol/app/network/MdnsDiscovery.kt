package com.laptopcontrol.app.network

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.os.Build
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import java.net.Inet6Address
import java.net.InetAddress
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.Executors
import kotlin.coroutines.resume

/**
 * Discovers Leash (`_laptopcontrol._tcp.`) on the local Wi-Fi or hotspot via NsdManager.
 * Enforces matching non-blank `fp` TXT record whenever an expected fingerprint is supplied,
 * validates host & port, brackets IPv6 literals, and uses `registerServiceInfoCallback` on API 34+.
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

            val normalizedExpected = expectedFingerprint
                ?.takeIf { it.isNotBlank() }
                ?.let { QrPayloadParser.normalizeAndValidateFingerprint(it) }
            if (!expectedFingerprint.isNullOrBlank() && normalizedExpected == null) {
                cont.resume(null)
                return@suspendCancellableCoroutine
            }

            var discoveryListener: NsdManager.DiscoveryListener? = null
            val infoCallbacks = CopyOnWriteArrayList<NsdManager.ServiceInfoCallback>()
            val callbackExecutor = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                Executors.newSingleThreadExecutor()
            } else {
                null
            }

            fun stopQuietly() {
                discoveryListener?.let { runCatching { nsd.stopServiceDiscovery(it) } }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    infoCallbacks.forEach { cb ->
                        runCatching { nsd.unregisterServiceInfoCallback(cb) }
                    }
                    infoCallbacks.clear()
                }
                callbackExecutor?.shutdown()
            }

            fun handleResolved(resolved: NsdServiceInfo) {
                val fpAttr = resolved.attributes["fp"]?.let { String(it, Charsets.UTF_8) }
                val normalizedAttr = fpAttr?.let { QrPayloadParser.normalizeAndValidateFingerprint(it) }
                if (normalizedExpected != null) {
                    // Reject blank, malformed, or mismatched fingerprints and keep searching.
                    if (normalizedAttr == null || !normalizedAttr.equals(normalizedExpected, ignoreCase = true)) {
                        return
                    }
                }
                val candidate = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
                    resolved.hostAddresses.firstOrNull()
                } else {
                    @Suppress("DEPRECATION")
                    resolved.host
                } ?: return
                val formatted = formatHostPort(candidate, resolved.port) ?: return
                stopQuietly()
                if (cont.isActive) cont.resume(formatted)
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
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE && callbackExecutor != null) {
                        val cb = object : NsdManager.ServiceInfoCallback {
                            override fun onServiceInfoCallbackRegistrationFailed(errorCode: Int) = Unit
                            override fun onServiceUpdated(info: NsdServiceInfo) {
                                handleResolved(info)
                            }
                            override fun onServiceLost() = Unit
                            override fun onServiceInfoCallbackUnregistered() = Unit
                        }
                        infoCallbacks.add(cb)
                        runCatching {
                            nsd.registerServiceInfoCallback(serviceInfo, callbackExecutor, cb)
                        }
                    } else {
                        @Suppress("DEPRECATION")
                        nsd.resolveService(
                            serviceInfo,
                            object : NsdManager.ResolveListener {
                                override fun onResolveFailed(info: NsdServiceInfo?, errorCode: Int) = Unit
                                override fun onServiceResolved(resolved: NsdServiceInfo) {
                                    handleResolved(resolved)
                                }
                            },
                        )
                    }
                }
            }
            discoveryListener = listener
            runCatching {
                nsd.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
            }.onFailure {
                stopQuietly()
                if (cont.isActive) cont.resume(null)
            }
            cont.invokeOnCancellation { stopQuietly() }
        }
    }

    internal fun formatHostPort(addr: InetAddress, port: Int): String? {
        if (!QrPayloadParser.validatePort(port)) return null
        if (addr.isAnyLocalAddress || addr.isMulticastAddress) return null
        val raw = addr.hostAddress?.trim().orEmpty()
        if (raw.isEmpty() || raw.any { it.isWhitespace() || it.isISOControl() }) return null
        return if (addr is Inet6Address || raw.contains(':')) {
            // Strip zone suffix (e.g. %wlan0) because URL authorities cannot contain raw '%'.
            val noZone = raw.substringBefore('%')
            if (noZone.isEmpty() || noZone.contains('@') || noZone.contains('/')) return null
            "[$noZone]:$port"
        } else {
            if (raw.contains('@') || raw.contains('/')) return null
            "$raw:$port"
        }
    }
}
