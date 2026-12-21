package io.github.feinekatze.schoolapp

import android.annotation.SuppressLint
import android.app.AlarmManager
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat
import org.json.JSONArray
import org.json.JSONObject

/** A reminder as the core plans it. Times are Unix milliseconds. */
data class Alarm(val id: Int, val title: String, val body: String, val at: Long, val until: Long)

// Reminders that ring with the app closed: an exact alarm for each, a receiver
// that shows the notification, and the list kept on the phone so that a restart
// of the phone or an update of the app can set them again. Needs neither the web
// view nor the core.
object ReminderAlarms {
  private const val CHANNEL = "reminders"
  private val lock = Any()

  private fun prefs(context: Context) =
    context.getSharedPreferences("reminder_alarms", Context.MODE_PRIVATE)

  private fun load(context: Context): MutableMap<Int, Alarm> {
    val map = LinkedHashMap<Int, Alarm>()
    try {
      val list = JSONArray(prefs(context).getString("list", "[]"))
      for (i in 0 until list.length()) {
        val o = list.getJSONObject(i)
        map[o.getInt("id")] = Alarm(
          o.getInt("id"), o.getString("title"), o.getString("body"), o.getLong("at"), o.getLong("until")
        )
      }
    } catch (e: Exception) {
      // Unreadable: start again with none; the core plans them again.
    }
    return map
  }

  private fun save(context: Context, map: Map<Int, Alarm>) {
    val list = JSONArray()
    for (a in map.values) {
      list.put(
        JSONObject().put("id", a.id).put("title", a.title).put("body", a.body)
          .put("at", a.at).put("until", a.until)
      )
    }
    prefs(context).edit().putString("list", list.toString()).apply()
  }

  private fun alarmManager(context: Context) =
    context.getSystemService(Context.ALARM_SERVICE) as AlarmManager

  private fun pending(context: Context, a: Alarm): PendingIntent {
    val intent = Intent(context, ReminderReceiver::class.java)
      .putExtra("id", a.id).putExtra("title", a.title).putExtra("body", a.body)
    return PendingIntent.getBroadcast(
      context, a.id, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    )
  }

  private fun arm(context: Context, a: Alarm) {
    val manager = alarmManager(context)
    val pending = pending(context, a)
    try {
      if (Build.VERSION.SDK_INT < 31 || manager.canScheduleExactAlarms()) {
        manager.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, a.at, pending)
        return
      }
    } catch (e: SecurityException) {
      // Not allowed after all: a little late is better than never.
    }
    manager.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, a.at, pending)
  }

  private fun disarm(context: Context, id: Int) {
    // The same intent without its extras is the same one to Android.
    val found = PendingIntent.getBroadcast(
      context, id, Intent(context, ReminderReceiver::class.java),
      PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE
    )
    if (found != null) {
      alarmManager(context).cancel(found)
      found.cancel()
    }
  }

  @JvmStatic
  private external fun takeOps(): String?

  private val timer = android.os.Handler(android.os.Looper.getMainLooper())
  private var poller: Runnable? = null

  /** Do what the core queued. It cannot call us once the window is gone, so we ask. */
  fun drain(context: Context) {
    val text = try {
      takeOps()
    } catch (e: UnsatisfiedLinkError) {
      null // The core is not loaded in this process.
    } ?: return
    try {
      val ops = JSONArray(text)
      for (i in 0 until ops.length()) {
        val op = ops.getJSONObject(i)
        when (op.getString("op")) {
          "set" -> {
            val list = op.getJSONArray("alarms")
            set(context, (0 until list.length()).map { alarm(list.getJSONObject(it)) })
          }
          "cancel" -> {
            val ids = op.getJSONArray("ids")
            cancel(context, (0 until ids.length()).map { ids.getInt(it) })
          }
          "show" -> show(context, alarm(op.getJSONObject("alarm")))
        }
      }
    } catch (e: Exception) {
      android.util.Log.w("Reminders", "cannot apply what the core planned", e)
    }
  }

  private fun alarm(o: JSONObject) =
    Alarm(o.getInt("id"), o.getString("title"), o.getString("body"), o.getLong("at"), o.getLong("until"))

  /** Ask now and then, for as long as the process lives. */
  fun startPolling(context: Context, every: Long) {
    if (poller != null) return
    val app = context.applicationContext
    val run = object : Runnable {
      override fun run() {
        drain(app)
        timer.postDelayed(this, every)
      }
    }
    poller = run
    timer.post(run)
  }

  /** Ring these when their time comes. One with the id of another replaces it. */
  fun set(context: Context, alarms: List<Alarm>) {
    synchronized(lock) {
      val map = load(context)
      val now = System.currentTimeMillis()
      for (a in alarms) {
        if (a.at <= now) continue
        map[a.id] = a
        arm(context, a)
      }
      save(context, map)
    }
  }

  /** Take these back, and take away the ones that are showing. */
  fun cancel(context: Context, ids: List<Int>) {
    synchronized(lock) {
      val map = load(context)
      val notifications = NotificationManagerCompat.from(context)
      for (id in ids) {
        disarm(context, id)
        notifications.cancel(id)
        map.remove(id)
      }
      save(context, map)
    }
  }

  /** The alarm rang: it need not be kept. */
  fun fired(context: Context, id: Int) {
    synchronized(lock) {
      val map = load(context)
      if (map.remove(id) != null) save(context, map)
    }
  }

  /** After a restart of the phone or an update, which drop every alarm. */
  fun restore(context: Context) {
    synchronized(lock) {
      val map = load(context)
      val now = System.currentTimeMillis()
      for (a in map.values.toList()) {
        when {
          a.at > now -> arm(context, a)
          // Rang while the phone was off.
          a.until > now -> { show(context, a); map.remove(a.id) }
          else -> map.remove(a.id)
        }
      }
      save(context, map)
    }
  }

  @SuppressLint("MissingPermission")
  fun show(context: Context, a: Alarm) {
    val notifications = NotificationManagerCompat.from(context)
    if (!notifications.areNotificationsEnabled()) return
    if (Build.VERSION.SDK_INT >= 26) {
      notifications.createNotificationChannel(
        NotificationChannel(
          CHANNEL, context.getString(R.string.reminders_channel), NotificationManager.IMPORTANCE_DEFAULT
        )
      )
    }
    val open = context.packageManager.getLaunchIntentForPackage(context.packageName)?.let {
      PendingIntent.getActivity(context, a.id, it, PendingIntent.FLAG_IMMUTABLE or PendingIntent.FLAG_UPDATE_CURRENT)
    }
    notifications.notify(
      a.id,
      NotificationCompat.Builder(context, CHANNEL)
        .setSmallIcon(android.R.drawable.ic_popup_reminder)
        .setContentTitle(a.title)
        .setContentText(a.body)
        .setContentIntent(open)
        .setAutoCancel(true)
        .setCategory(NotificationCompat.CATEGORY_REMINDER)
        .build()
    )
  }
}

/** An alarm went off. */
class ReminderReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    val id = intent.getIntExtra("id", 0)
    val alarm = Alarm(id, intent.getStringExtra("title") ?: "", intent.getStringExtra("body") ?: "", 0, 0)
    ReminderAlarms.show(context, alarm)
    ReminderAlarms.fired(context, id)
  }
}

/** The phone started again, or the app was updated. */
class RestoreReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent) {
    ReminderAlarms.restore(context)
    SyncSettings.start(context)
  }
}
