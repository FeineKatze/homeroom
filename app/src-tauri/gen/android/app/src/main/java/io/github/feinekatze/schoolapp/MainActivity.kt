package io.github.feinekatze.schoolapp

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Bundle
import androidx.activity.enableEdgeToEdge

class MainActivity : TauriActivity() {
  // Android drops incoming multicast packets unless a lock is held, which
  // would make mDNS discovery one-way. Held only while in the foreground.
  private var multicastLock: WifiManager.MulticastLock? = null

  override fun onCreate(savedInstanceState: Bundle?) {
    enableEdgeToEdge()
    super.onCreate(savedInstanceState)
    requestLocalNetworkAccess()
  }

  override fun onResume() {
    super.onResume()
    val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
    val lock = multicastLock ?: wifi.createMulticastLock("app-mdns").also {
      it.setReferenceCounted(false)
      multicastLock = it
    }
    lock.acquire()
    // Trial for background sync: from here, where starting it is always allowed.
    val sync = Intent(this, SyncService::class.java)
    if (Build.VERSION.SDK_INT >= 26) startForegroundService(sync) else startService(sync)
  }

  override fun onPause() {
    multicastLock?.let { if (it.isHeld) it.release() }
    super.onPause()
  }

  // Android 17 (API 37) and later ask the user before an app may reach other
  // devices on the local network.
  private fun requestLocalNetworkAccess() {
    if (Build.VERSION.SDK_INT < 37) return
    val permission = "android.permission.ACCESS_LOCAL_NETWORK"
    if (checkSelfPermission(permission) != PackageManager.PERMISSION_GRANTED) {
      requestPermissions(arrayOf(permission), 1)
    }
  }
}
