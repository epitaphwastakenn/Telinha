package app.telinha.desktop

import android.content.Intent
import android.graphics.Color
import android.os.Bundle
import android.os.Process
import android.view.View
import androidx.activity.SystemBarStyle
import androidx.activity.enableEdgeToEdge
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat

class MainActivity : TauriActivity() {
  override fun onCreate(savedInstanceState: Bundle?) {
    // Light icons on the dark app, over bars that show the window's color.
    enableEdgeToEdge(SystemBarStyle.dark(Color.TRANSPARENT), SystemBarStyle.dark(Color.TRANSPARENT))
    super.onCreate(savedInstanceState)
    window.decorView.setBackgroundColor(Color.rgb(12, 12, 14))
    // The page gets the space between the status bar, the navigation bar and the
    // keyboard (Android draws apps under them): it resizes instead of sliding beneath.
    val content = findViewById<View>(android.R.id.content)
    ViewCompat.setOnApplyWindowInsetsListener(content) { view, insets ->
      val bars = insets.getInsets(
        WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout() or WindowInsetsCompat.Type.ime()
      )
      view.setPadding(bars.left, bars.top, bars.right, bars.bottom)
      WindowInsetsCompat.CONSUMED
    }
    intent?.getStringExtra(LiveService.roomExtra)?.let { LiveService.pendingRoom = it }
  }

  override fun onNewIntent(intent: Intent) {
    super.onNewIntent(intent)
    intent.getStringExtra(LiveService.roomExtra)?.let { LiveService.pendingRoom = it }
  }

  override fun onStart() {
    super.onStart()
    LiveService.shown(this, true)
  }

  override fun onStop() {
    LiveService.shown(this, false)
    super.onStop()
  }

  override fun onDestroy() {
    Sentinel.gone()
    if (isFinishing) Process.killProcess(Process.myPid())
    super.onDestroy()
  }
}
