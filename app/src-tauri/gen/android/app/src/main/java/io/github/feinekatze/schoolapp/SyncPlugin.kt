package io.github.feinekatze.schoolapp

import android.app.Activity
import android.content.Intent
import android.net.Uri
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class BackgroundSyncArgs {
  var set: Boolean? = null
  var title: String = ""
  var text: String = ""
  var stop: String = ""
}

@InvokeArg
class AlarmArg {
  var id: Int = 0
  var title: String = ""
  var body: String = ""
  var at: Long = 0
  var until: Long = 0
}

@InvokeArg
class SetAlarmsArgs {
  var alarms: List<AlarmArg> = listOf()
}

@InvokeArg
class CancelAlarmsArgs {
  var ids: List<Int> = listOf()
}

// What the app asks of Android: syncing in the background and reminders that
// ring with the app closed. Called from Rust.
@TauriPlugin
class SyncPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun backgroundSync(invoke: Invoke) {
    val args = invoke.parseArgs(BackgroundSyncArgs::class.java)
    val on = SyncSettings.apply(activity.applicationContext, args.set, args.title, args.text, args.stop)
    invoke.resolve(JSObject().apply { put("enabled", on) })
  }

  private fun alarm(a: AlarmArg) = Alarm(a.id, a.title, a.body, a.at, a.until)

  @Command
  fun setAlarms(invoke: Invoke) {
    val args = invoke.parseArgs(SetAlarmsArgs::class.java)
    ReminderAlarms.set(activity.applicationContext, args.alarms.map(::alarm))
    invoke.resolve()
  }

  @Command
  fun cancelAlarms(invoke: Invoke) {
    val args = invoke.parseArgs(CancelAlarmsArgs::class.java)
    ReminderAlarms.cancel(activity.applicationContext, args.ids)
    invoke.resolve()
  }

  @Command
  fun showReminder(invoke: Invoke) {
    val args = invoke.parseArgs(AlarmArg::class.java)
    ReminderAlarms.show(activity.applicationContext, alarm(args))
    invoke.resolve()
  }

  @Command
  fun openAppSettings(invoke: Invoke) {
    val context = activity.applicationContext
    val intent = Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:" + context.packageName))
      .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
    context.startActivity(intent)
    invoke.resolve()
  }
}
