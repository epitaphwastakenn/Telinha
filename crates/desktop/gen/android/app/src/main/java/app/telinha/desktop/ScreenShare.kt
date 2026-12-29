package app.telinha.desktop

import android.content.Context
import android.graphics.SurfaceTexture
import android.hardware.display.DisplayManager
import android.hardware.display.VirtualDisplay
import android.media.MediaCodec
import android.media.MediaCodecInfo
import android.media.MediaFormat
import android.media.projection.MediaProjection
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES11Ext
import android.opengl.GLES20
import android.os.Bundle
import android.os.Handler
import android.os.HandlerThread
import android.os.SystemClock
import android.view.Surface
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer

object ScreenShare {
  init {
    System.loadLibrary("telinha_lib")
  }

  external fun frame(data: ByteArray, ptsUs: Long, key: Boolean): Boolean
  external fun ended()
}

class ScreenSpec(val width: Int, val height: Int, val fps: Int, val kbps: Int)

class ScreenCapture(private val context: Context, private val projection: MediaProjection, private val spec: ScreenSpec) {
  private val thread = HandlerThread("telinha-screen").apply { start() }
  private val handler = Handler(thread.looper)
  private val every = 1000L / spec.fps.coerceIn(5, 60)
  private val matrix = FloatArray(16)
  private var codec: MediaCodec? = null
  private var display: VirtualDisplay? = null
  private var config = ByteArray(0)
  private var eglDisplay: EGLDisplay = EGL14.EGL_NO_DISPLAY
  private var eglContext: EGLContext = EGL14.EGL_NO_CONTEXT
  private var eglSurface: EGLSurface = EGL14.EGL_NO_SURFACE
  private var screen: SurfaceTexture? = null
  private var input: Surface? = null
  private var program = 0
  private var texture = 0
  private var pictured = false
  private var dirty = false
  private var lastDraw = 0L
  @Volatile private var stopped = false

  private val watcher = object : MediaProjection.Callback() {
    override fun onStop() {
      if (!stopped) ScreenShare.ended()
    }
  }

  private val tick = object : Runnable {
    override fun run() {
      if (stopped) return
      if (pictured && (dirty || SystemClock.elapsedRealtime() - lastDraw >= 500)) draw()
      handler.postDelayed(this, every)
    }
  }

  fun start() {
    handler.post {
      try {
        open()
      } catch (_: Exception) {
        if (!stopped) ScreenShare.ended()
      }
    }
  }

  private fun open() {
    val format = MediaFormat.createVideoFormat(MediaFormat.MIMETYPE_VIDEO_AVC, spec.width, spec.height)
    format.setInteger(MediaFormat.KEY_COLOR_FORMAT, MediaCodecInfo.CodecCapabilities.COLOR_FormatSurface)
    format.setInteger(MediaFormat.KEY_BIT_RATE, spec.kbps * 1000)
    format.setInteger(MediaFormat.KEY_FRAME_RATE, spec.fps)
    format.setInteger(MediaFormat.KEY_I_FRAME_INTERVAL, 10)
    format.setLong(MediaFormat.KEY_REPEAT_PREVIOUS_FRAME_AFTER, 20_000_000)
    val encoder = MediaCodec.createEncoderByType(MediaFormat.MIMETYPE_VIDEO_AVC)
    encoder.setCallback(object : MediaCodec.Callback() {
      override fun onInputBufferAvailable(codec: MediaCodec, index: Int) {}

      override fun onOutputBufferAvailable(codec: MediaCodec, index: Int, info: MediaCodec.BufferInfo) {
        if (stopped) return
        try {
          val buffer = codec.getOutputBuffer(index)
          if (buffer != null && info.size > 0) {
            val bytes = ByteArray(info.size)
            buffer.position(info.offset)
            buffer.get(bytes)
            if (info.flags and MediaCodec.BUFFER_FLAG_CODEC_CONFIG != 0) {
              config = bytes
            } else {
              val key = info.flags and MediaCodec.BUFFER_FLAG_KEY_FRAME != 0
              if (ScreenShare.frame(if (key) config + bytes else bytes, info.presentationTimeUs, key)) keyframe()
            }
          }
          codec.releaseOutputBuffer(index, false)
        } catch (_: Exception) {
        }
      }

      override fun onError(codec: MediaCodec, error: MediaCodec.CodecException) {
        if (!stopped) ScreenShare.ended()
      }

      override fun onOutputFormatChanged(codec: MediaCodec, format: MediaFormat) {}
    }, handler)
    encoder.configure(format, null, null, MediaCodec.CONFIGURE_FLAG_ENCODE)
    val target = encoder.createInputSurface()
    encoder.start()
    codec = encoder
    canvas(target)
    val source = SurfaceTexture(texture)
    source.setDefaultBufferSize(spec.width, spec.height)
    source.setOnFrameAvailableListener({ arrived ->
      if (!stopped) {
        arrived.updateTexImage()
        arrived.getTransformMatrix(matrix)
        pictured = true
        dirty = true
      }
    }, handler)
    screen = source
    val surface = Surface(source)
    input = surface
    projection.registerCallback(watcher, handler)
    val dpi = context.resources.displayMetrics.densityDpi
    display = projection.createVirtualDisplay("telinha", spec.width, spec.height, dpi, DisplayManager.VIRTUAL_DISPLAY_FLAG_AUTO_MIRROR, surface, null, handler)
    handler.postDelayed(tick, every)
  }

  private fun canvas(target: Surface) {
    eglDisplay = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
    val version = IntArray(2)
    check(EGL14.eglInitialize(eglDisplay, version, 0, version, 1))
    val wanted = intArrayOf(EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_RENDERABLE_TYPE, EGL14.EGL_OPENGL_ES2_BIT, 0x3142, 1, EGL14.EGL_NONE)
    val configs = arrayOfNulls<EGLConfig>(1)
    val count = IntArray(1)
    check(EGL14.eglChooseConfig(eglDisplay, wanted, 0, configs, 0, 1, count, 0) && count[0] > 0)
    eglContext = EGL14.eglCreateContext(eglDisplay, configs[0], EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 2, EGL14.EGL_NONE), 0)
    eglSurface = EGL14.eglCreateWindowSurface(eglDisplay, configs[0], target, intArrayOf(EGL14.EGL_NONE), 0)
    check(EGL14.eglMakeCurrent(eglDisplay, eglSurface, eglSurface, eglContext))
    val vertex = "attribute vec4 aPosition; attribute vec4 aCoord; uniform mat4 uMatrix; varying vec2 vCoord; void main() { gl_Position = aPosition; vCoord = (uMatrix * aCoord).xy; }"
    val fragment = "#extension GL_OES_EGL_image_external : require\nprecision mediump float; varying vec2 vCoord; uniform samplerExternalOES sScreen; void main() { gl_FragColor = texture2D(sScreen, vCoord); }"
    program = GLES20.glCreateProgram()
    for ((kind, source) in listOf(GLES20.GL_VERTEX_SHADER to vertex, GLES20.GL_FRAGMENT_SHADER to fragment)) {
      val shader = GLES20.glCreateShader(kind)
      GLES20.glShaderSource(shader, source)
      GLES20.glCompileShader(shader)
      GLES20.glAttachShader(program, shader)
    }
    GLES20.glLinkProgram(program)
    val linked = IntArray(1)
    GLES20.glGetProgramiv(program, GLES20.GL_LINK_STATUS, linked, 0)
    check(linked[0] == GLES20.GL_TRUE)
    val ids = IntArray(1)
    GLES20.glGenTextures(1, ids, 0)
    texture = ids[0]
    GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, texture)
    GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MIN_FILTER, GLES20.GL_LINEAR)
    GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_MAG_FILTER, GLES20.GL_LINEAR)
    GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_WRAP_S, GLES20.GL_CLAMP_TO_EDGE)
    GLES20.glTexParameteri(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, GLES20.GL_TEXTURE_WRAP_T, GLES20.GL_CLAMP_TO_EDGE)
  }

  private fun floats(values: FloatArray): FloatBuffer {
    val buffer = ByteBuffer.allocateDirect(values.size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer()
    buffer.put(values).position(0)
    return buffer
  }

  private val corners = floats(floatArrayOf(-1f, -1f, 1f, -1f, -1f, 1f, 1f, 1f))
  private val coords = floats(floatArrayOf(0f, 0f, 1f, 0f, 0f, 1f, 1f, 1f))

  private fun draw() {
    dirty = false
    lastDraw = SystemClock.elapsedRealtime()
    try {
      GLES20.glViewport(0, 0, spec.width, spec.height)
      GLES20.glUseProgram(program)
      GLES20.glActiveTexture(GLES20.GL_TEXTURE0)
      GLES20.glBindTexture(GLES11Ext.GL_TEXTURE_EXTERNAL_OES, texture)
      val position = GLES20.glGetAttribLocation(program, "aPosition")
      val coord = GLES20.glGetAttribLocation(program, "aCoord")
      GLES20.glEnableVertexAttribArray(position)
      GLES20.glVertexAttribPointer(position, 2, GLES20.GL_FLOAT, false, 0, corners)
      GLES20.glEnableVertexAttribArray(coord)
      GLES20.glVertexAttribPointer(coord, 2, GLES20.GL_FLOAT, false, 0, coords)
      GLES20.glUniformMatrix4fv(GLES20.glGetUniformLocation(program, "uMatrix"), 1, false, matrix, 0)
      GLES20.glUniform1i(GLES20.glGetUniformLocation(program, "sScreen"), 0)
      GLES20.glDrawArrays(GLES20.GL_TRIANGLE_STRIP, 0, 4)
      EGLExt.eglPresentationTimeANDROID(eglDisplay, eglSurface, System.nanoTime())
      EGL14.eglSwapBuffers(eglDisplay, eglSurface)
    } catch (_: Exception) {
    }
  }

  private fun keyframe() {
    try {
      codec?.setParameters(Bundle().apply { putInt(MediaCodec.PARAMETER_KEY_REQUEST_SYNC_FRAME, 0) })
    } catch (_: Exception) {
    }
  }

  fun refresh() {
    handler.post {
      if (stopped) return@post
      keyframe()
      dirty = true
    }
  }

  fun stop() {
    if (stopped) return
    stopped = true
    handler.removeCallbacksAndMessages(null)
    handler.post {
      try {
        display?.release()
      } catch (_: Exception) {
      }
      try {
        codec?.stop()
        codec?.release()
      } catch (_: Exception) {
      }
      try {
        input?.release()
        screen?.release()
        if (eglDisplay != EGL14.EGL_NO_DISPLAY) {
          EGL14.eglMakeCurrent(eglDisplay, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
          EGL14.eglDestroySurface(eglDisplay, eglSurface)
          EGL14.eglDestroyContext(eglDisplay, eglContext)
          EGL14.eglTerminate(eglDisplay)
        }
      } catch (_: Exception) {
      }
      try {
        projection.unregisterCallback(watcher)
        projection.stop()
      } catch (_: Exception) {
      }
      thread.quitSafely()
    }
  }
}
