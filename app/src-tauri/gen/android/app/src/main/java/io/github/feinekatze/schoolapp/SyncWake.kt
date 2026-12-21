package io.github.feinekatze.schoolapp

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.SystemClock

// Android does not always start the service again after ending the process
// (Samsung did not after a kill). So while syncing in the background is on, an
// alarm rings now and then and starts it; if it runs already, nothing happens.
// An exact alarm is one of the things that may start a service from nowhere.
object SyncWake {
  // TEMPORARY 1 minute for the first test on a phone; 15 minutes after it.
  private const val EVERY = 1 * 60_000L

  private fun pending(context: Context) = PendingIntent.getBroadcast(
    context, 0, Intent(context, SyncWakeReceiver::class.java),
    PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
  )

  /** Ring in a while, replacing what was set before. */
  fun schedule(context: Context) {
    val manager = context.getSystemService(Context.ALARM_SERVICE) as AlarmManager
    val at = SystemClock.elapsedRealtime() + EVERY
    val pending = pending(context)
    try {
      if (Build.VERSION.SDK_INT < 31 || manager.canScheduleExactAlarms()) {
        manager.setExactAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, pending)
        return
      }
    } catch (e: SecurityException) {
      // Not allowed after all.
    }
    manager.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, at, pending)
  }

  fun cancel(context: Context) {
    (context.getSystemService(Context.ALARM_SERVICE) as AlarmManager).cancel(pending(context))
  }
}

/** Time to see that the service runs. */
class SyncWakeReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    // Sets the next alarm too, as long as the setting is on.
    SyncSettings.start(context)
  }
}
