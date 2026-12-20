package io.github.feinekatze.schoolapp

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import android.os.Handler
import android.os.HandlerThread
import android.os.IBinder
import android.os.Process
import androidx.core.app.NotificationCompat
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

// Trial for background sync: keeps the process alive and shows in its
// notification whether the sync core is still running.
class SyncService : Service() {
  private external fun coreSeconds(): Long
  private external fun devicesOnline(): Long
  private external fun lastSync(): Long
  private external fun lastChange(): Long

  // Not the main thread: the notification goes on if that one hangs.
  private val thread = HandlerThread("sync-status").apply { start() }
  private val handler = Handler(thread.looper)
  private var multicastLock: WifiManager.MulticastLock? = null
  private val since = System.currentTimeMillis()

  private val tick = object : Runnable {
    override fun run() {
      notifications().notify(ID, status())
      handler.postDelayed(this, 5000)
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    // Already loaded unless the system restarted only the service.
    System.loadLibrary("school_app_lib")
    if (Build.VERSION.SDK_INT >= 26) {
      notifications().createNotificationChannel(
        NotificationChannel(CHANNEL, "Background sync", NotificationManager.IMPORTANCE_LOW)
      )
    }
    val wifi = applicationContext.getSystemService(Context.WIFI_SERVICE) as WifiManager
    multicastLock = wifi.createMulticastLock("app-mdns-background").also {
      it.setReferenceCounted(false)
      it.acquire()
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (intent?.action == STOP) {
      stopSelf()
      return START_NOT_STICKY
    }
    if (Build.VERSION.SDK_INT >= 29) {
      startForeground(ID, status(), ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
    } else {
      startForeground(ID, status())
    }
    handler.removeCallbacks(tick)
    handler.postDelayed(tick, 5000)
    return START_STICKY
  }

  override fun onDestroy() {
    handler.removeCallbacks(tick)
    thread.quitSafely()
    multicastLock?.let { if (it.isHeld) it.release() }
    super.onDestroy()
  }

  private fun notifications() = getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

  private fun time(millis: Long) = SimpleDateFormat("HH:mm:ss", Locale.getDefault()).format(Date(millis))

  private fun status(): android.app.Notification {
    val seconds = coreSeconds()
    val last = lastSync()
    val changed = lastChange()
    val core = if (seconds < 0) {
      "Core NOT running"
    } else {
      "Core ran ${seconds}s, ${devicesOnline()} online, last sync " + (if (last > 0) time(last) else "never") +
        ", data changed " + (if (changed > 0) time(changed) else "never")
    }
    val text = "$core\nProcess ${Process.myPid()}, service since ${time(since)}, shown ${time(System.currentTimeMillis())}"
    val stop = PendingIntent.getService(
      this, 0, Intent(this, SyncService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE
    )
    return NotificationCompat.Builder(this, CHANNEL)
      .setSmallIcon(android.R.drawable.stat_notify_sync)
      .setContentTitle("Homeroom sync trial")
      .setContentText(core)
      .setStyle(NotificationCompat.BigTextStyle().bigText(text))
      .setOngoing(true)
      .setOnlyAlertOnce(true)
      .addAction(0, "Stop", stop)
      .build()
  }

  private companion object {
    const val CHANNEL = "sync"
    const val ID = 7001
    const val STOP = "stop"
  }
}
