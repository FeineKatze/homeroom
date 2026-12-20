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

// What the app asks of Android for syncing in the background. Called from Rust.
@TauriPlugin
class SyncPlugin(private val activity: Activity) : Plugin(activity) {
  @Command
  fun backgroundSync(invoke: Invoke) {
    val args = invoke.parseArgs(BackgroundSyncArgs::class.java)
    val on = SyncSettings.apply(activity.applicationContext, args.set, args.title, args.text, args.stop)
    invoke.resolve(JSObject().apply { put("enabled", on) })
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
