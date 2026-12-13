package app.telinha.desktop

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.media.projection.MediaProjectionManager
import android.net.ConnectivityManager
import android.net.Network
import android.os.Build
import android.os.IBinder
import android.os.SystemClock
import androidx.core.app.NotificationCompat
import androidx.core.app.ServiceCompat
import androidx.core.content.ContextCompat

class Duty(val keep: Boolean = false, val camera: Boolean = false, val watching: Boolean = false, val sharing: Boolean = false) {
  val any get() = keep || camera || watching || sharing
}

class LiveService : Service(), AlertSink {
  companion object {
    private const val statusChannel = "telinha-status"
    private const val messageChannel = "telinha-messages"
    private const val statusId = 7001
    private const val pokeAction = "app.telinha.desktop.POKE"
    private const val pokeEveryMs = 8 * 60_000L
    const val roomExtra = "telinha.room"

    @Volatile var duty = Duty()
    @Volatile var visible = false
    @Volatile var pendingRoom: String? = null
    @Volatile private var grant: Intent? = null
    @Volatile private var spec: ScreenSpec? = null
    @Volatile private var capture: ScreenCapture? = null

    fun project(context: Context, consent: Intent, wanted: ScreenSpec) {
      grant = consent
      spec = wanted
      duty = Duty(duty.keep, duty.camera, duty.watching, true)
      apply(context)
    }

    fun keyframe() {
      capture?.refresh()
    }

    fun unproject(context: Context) {
      grant = null
      spec = null
      capture?.stop()
      capture = null
      if (!duty.sharing) return
      duty = Duty(duty.keep, duty.camera, duty.watching, false)
      apply(context)
    }

    private fun prefs(context: Context) = context.getSharedPreferences("telinha", Context.MODE_PRIVATE)

    fun kept(context: Context) = prefs(context).getBoolean("keep", false)

    fun set(context: Context, next: Duty) {
      duty = Duty(next.keep, next.camera, next.watching, duty.sharing)
      prefs(context).edit().putBoolean("keep", next.keep).apply()
      apply(context)
    }

    fun restore(context: Context) {
      if (!kept(context)) return
      duty = Duty(keep = true)
      apply(context)
    }

    fun shown(context: Context, now: Boolean) {
      visible = now
      if (now) clearAlerts(context)
      if (duty.any) apply(context)
    }

    private fun apply(context: Context) {
      val intent = Intent(context, LiveService::class.java)
      if (!duty.any) {
        context.stopService(intent)
        return
      }
      try {
        ContextCompat.startForegroundService(context, intent)
      } catch (_: Exception) {
      }
    }

    fun clearAlerts(context: Context) {
      val manager = context.getSystemService(NotificationManager::class.java)
      for (shown in manager.activeNotifications) if (shown.id != statusId) manager.cancel(shown.tag, shown.id)
    }
  }

  private var listening = false
  private var network: ConnectivityManager.NetworkCallback? = null

  override fun onBind(intent: Intent?): IBinder? = null

  override fun onCreate() {
    super.onCreate()
    if (!duty.any && kept(this)) duty = Duty(keep = true)
    val manager = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 26) {
      val status = NotificationChannel(statusChannel, "Telinha em segundo plano", NotificationManager.IMPORTANCE_MIN)
      status.setShowBadge(false)
      manager.createNotificationChannel(status)
      manager.createNotificationChannel(NotificationChannel(messageChannel, "Mensagens", NotificationManager.IMPORTANCE_HIGH))
    }
  }

  override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
    if (!duty.any) {
      stopSelf()
      return START_NOT_STICKY
    }
    try {
      ServiceCompat.startForeground(this, statusId, status(), types())
    } catch (_: Exception) {
      if (duty.sharing) ScreenShare.ended()
      stopSelf()
      return START_NOT_STICKY
    }
    if (intent?.action == pokeAction && listening) Sentinel.poke()
    project()
    listen(duty.keep && !visible)
    return if (duty.keep) START_STICKY else START_NOT_STICKY
  }

  private fun project() {
    val consent = grant ?: return
    val wanted = spec ?: return
    if (capture != null) return
    grant = null
    try {
      val projection = getSystemService(MediaProjectionManager::class.java).getMediaProjection(android.app.Activity.RESULT_OK, consent) ?: throw IllegalStateException()
      val started = ScreenCapture(this, projection, wanted)
      capture = started
      started.start()
    } catch (_: Exception) {
      ScreenShare.ended()
    }
  }

  override fun onTaskRemoved(rootIntent: Intent?) {
    visible = false
    if (capture != null) ScreenShare.ended()
    unproject(this)
    duty = Duty(keep = duty.keep)
    if (duty.keep) {
      try {
        ServiceCompat.startForeground(this, statusId, status(), types())
      } catch (_: Exception) {
      }
      listen(true)
    } else stopSelf()
  }

  override fun onDestroy() {
    capture?.stop()
    capture = null
    listen(false)
    super.onDestroy()
  }

  private fun types(): Int {
    if (Build.VERSION.SDK_INT < 29) return 0
    var types = 0
    if (duty.watching) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
    if (duty.sharing) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PROJECTION
    if (duty.camera && Build.VERSION.SDK_INT >= 30 && checkSelfPermission(android.Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_CAMERA
    if (Build.VERSION.SDK_INT >= 34 && (duty.keep || types == 0)) types = types or ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE
    if (types == 0) types = ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK
    return types
  }

  private fun open(room: String?): PendingIntent {
    val intent = Intent(this, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NEW_TASK)
    if (room != null) intent.putExtra(roomExtra, room)
    return PendingIntent.getActivity(this, room?.hashCode() ?: 0, intent, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
  }

  private fun status(): Notification {
    val text = when {
      duty.sharing -> "Compartilhando a tela"
      duty.camera -> "Câmera ligada"
      duty.watching -> "Assistindo a uma transmissão"
      else -> "Conectado para avisar de mensagens novas"
    }
    return NotificationCompat.Builder(this, statusChannel)
      .setSmallIcon(R.drawable.ic_stat_telinha)
      .setContentTitle("Telinha")
      .setContentText(text)
      .setOngoing(true)
      .setShowWhen(false)
      .setPriority(NotificationCompat.PRIORITY_MIN)
      .setContentIntent(open(null))
      .build()
  }

  private fun listen(on: Boolean) {
    if (on == listening) return
    listening = on
    val alarms = getSystemService(AlarmManager::class.java)
    val poke = PendingIntent.getService(this, 1, Intent(this, LiveService::class.java).setAction(pokeAction), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
    val connectivity = getSystemService(ConnectivityManager::class.java)
    if (on) {
      Sentinel.start(dataDir.absolutePath, this)
      alarms.setInexactRepeating(AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + pokeEveryMs, pokeEveryMs, poke)
      val callback = object : ConnectivityManager.NetworkCallback() {
        override fun onAvailable(network: Network) {
          Sentinel.poke()
        }
      }
      network = callback
      try {
        connectivity.registerDefaultNetworkCallback(callback)
      } catch (_: Exception) {
        network = null
      }
    } else {
      Sentinel.stop()
      alarms.cancel(poke)
      network?.let { connectivity.unregisterNetworkCallback(it) }
      network = null
    }
  }

  override fun alert(room: String, title: String, body: String) {
    if (visible) return
    val manager = getSystemService(NotificationManager::class.java)
    if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) return
    val notification = NotificationCompat.Builder(this, messageChannel)
      .setSmallIcon(R.drawable.ic_stat_telinha)
      .setContentTitle(title)
      .setContentText(body)
      .setStyle(NotificationCompat.BigTextStyle().bigText(body))
      .setAutoCancel(true)
      .setCategory(NotificationCompat.CATEGORY_MESSAGE)
      .setPriority(NotificationCompat.PRIORITY_HIGH)
      .setContentIntent(open(room))
      .build()
    manager.notify(room, 1, notification)
  }
}
