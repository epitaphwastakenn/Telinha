package app.telinha.desktop

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.PowerManager
import android.provider.Settings
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

@InvokeArg
class DutyArgs {
  var keep: Boolean = false
  var camera: Boolean = false
  var watching: Boolean = false
  var sharing: Boolean = false
}

@TauriPlugin
class LivePlugin(private val activity: Activity) : Plugin(activity) {
  private fun unrestricted(): Boolean {
    val power = activity.getSystemService(Context.POWER_SERVICE) as PowerManager
    return Build.VERSION.SDK_INT < 23 || power.isIgnoringBatteryOptimizations(activity.packageName)
  }

  private fun notifications(): Boolean {
    return Build.VERSION.SDK_INT < 33 || activity.checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
  }

  @Command
  fun setDuty(invoke: Invoke) {
    val args = invoke.parseArgs(DutyArgs::class.java)
    LiveService.set(activity, Duty(args.keep, args.camera, args.watching, args.sharing))
    invoke.resolve()
  }

  @Command
  fun status(invoke: Invoke) {
    val result = JSObject()
    result.put("supported", true)
    result.put("unrestricted", unrestricted())
    result.put("notifications", notifications())
    invoke.resolve(result)
  }

  @Command
  fun allow(invoke: Invoke) {
    try {
      if (!notifications()) activity.requestPermissions(arrayOf(android.Manifest.permission.POST_NOTIFICATIONS), 71)
      else if (!unrestricted()) activity.startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:${activity.packageName}")))
      invoke.resolve()
    } catch (ex: Exception) {
      invoke.reject(ex.message)
    }
  }

  @Command
  fun takeAlert(invoke: Invoke) {
    val result = JSObject()
    result.put("room", LiveService.pendingRoom)
    LiveService.pendingRoom = null
    invoke.resolve(result)
  }
}
