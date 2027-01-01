package io.github.feinekatze.homeroom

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
import android.os.IBinder
import android.os.Looper
import androidx.core.app.NotificationCompat

// Keeps the process, and so the sync core in it, alive while the app is closed.
// Shown to the user as a permanent notification.
class SyncService : Service() {
  private external fun coreRunning(): Long
  private external fun startCore(context: Context, dataDir: String): Boolean

  private val handler = Handler(Looper.getMainLooper())
  private var multicastLock: WifiManager.MulticastLock? = null
  private var missing = 0

  // Without the core there is nothing to keep alive: stop rather than promise
  // syncing that does not happen.
  private val check = object : Runnable {
    override fun run() {
      missing = if (coreRunning() == 1L) 0 else missing + 1
      if (missing >= 2) {
        stopSelf()
      } else {
        handler.postDelayed(this, 30_000)
      }
    }
  }

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    SyncSettings.running = true
    // Already loaded unless the system restarted only the service.
    System.loadLibrary("homeroom_app_lib")
    if (Build.VERSION.SDK_INT >= 26) {
      (getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager).createNotificationChannel(
        NotificationChannel(CHANNEL, SyncSettings.title(this), NotificationManager.IMPORTANCE_LOW)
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
      SyncSettings.apply(this, false, "", "", "")
      stopSelf()
      return START_NOT_STICKY
    }
    val notification = notification()
    if (Build.VERSION.SDK_INT >= 29) {
      startForeground(ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_CONNECTED_DEVICE)
    } else {
      startForeground(ID, notification)
    }
    // In a process that Android ended and started again for this service there
    // is no window to start the core.
    if (coreRunning() != 1L) startCore(applicationContext, applicationContext.dataDir.absolutePath)
    handler.removeCallbacks(check)
    handler.postDelayed(check, 30_000)
    // The core plans reminders even with the app closed; this is what hands them over.
    ReminderAlarms.startPolling(this, 2_000)
    return START_STICKY
  }

  override fun onDestroy() {
    SyncSettings.running = false
    handler.removeCallbacks(check)
    multicastLock?.let { if (it.isHeld) it.release() }
    super.onDestroy()
  }

  private fun notification(): android.app.Notification {
    val stop = PendingIntent.getService(
      this, 0, Intent(this, SyncService::class.java).setAction(STOP), PendingIntent.FLAG_IMMUTABLE
    )
    val open = packageManager.getLaunchIntentForPackage(packageName)?.let {
      PendingIntent.getActivity(this, 0, it, PendingIntent.FLAG_IMMUTABLE)
    }
    return NotificationCompat.Builder(this, CHANNEL)
      .setSmallIcon(android.R.drawable.stat_notify_sync)
      .setContentTitle(SyncSettings.title(this))
      .setContentText(SyncSettings.text(this))
      .setContentIntent(open)
      .setOngoing(true)
      .setOnlyAlertOnce(true)
      .addAction(0, SyncSettings.stop(this), stop)
      .build()
  }

  private companion object {
    const val CHANNEL = "sync"
    const val ID = 7001
    const val STOP = "stop"
  }
}

// The setting, and the words of the notification: written when the app tells
// them, and read here without it.
object SyncSettings {
  /** Whether the service runs in this process. */
  @Volatile var running = false

  private fun prefs(context: Context) =
    context.getSharedPreferences("background_sync", Context.MODE_PRIVATE)

  fun enabled(context: Context) = prefs(context).getBoolean("enabled", false)
  fun title(context: Context) = prefs(context).getString("title", null) ?: "Homeroom is syncing"
  fun text(context: Context) =
    prefs(context).getString("text", null) ?: "Keeps your tasks up to date."
  fun stop(context: Context) = prefs(context).getString("stop", null) ?: "Stop"

  /** Changes the setting if `set` is given, starts or stops the service to match,
   *  and returns the setting. Empty words stay as they were. */
  fun apply(context: Context, set: Boolean?, title: String, text: String, stop: String): Boolean {
    val editor = prefs(context).edit()
    if (set != null) editor.putBoolean("enabled", set)
    if (title.isNotEmpty()) editor.putString("title", title)
    if (text.isNotEmpty()) editor.putString("text", text)
    if (stop.isNotEmpty()) editor.putString("stop", stop)
    editor.apply()
    val on = enabled(context)
    if (on) {
      start(context)
    } else {
      SyncWake.cancel(context)
      context.stopService(Intent(context, SyncService::class.java))
    }
    return on
  }

  fun start(context: Context) {
    if (!enabled(context)) return
    // Before the start, so that there is another try if this one fails.
    SyncWake.schedule(context)
    val intent = Intent(context, SyncService::class.java)
    try {
      if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent) else context.startService(intent)
    } catch (e: Exception) {
      // Not allowed while the app is in the background; it starts with the app.
      android.util.Log.w("SyncService", "cannot start now", e)
    }
  }
}
