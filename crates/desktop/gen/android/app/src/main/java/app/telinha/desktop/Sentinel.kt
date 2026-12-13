package app.telinha.desktop

object Sentinel {
  init {
    System.loadLibrary("telinha_lib")
  }

  external fun start(dataDir: String, sink: AlertSink)
  external fun stop()
  external fun poke()
  external fun gone()
}

interface AlertSink {
  fun alert(room: String, title: String, body: String)
}
