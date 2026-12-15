package io.github.andrasulthan.omniboard

import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.ApplicationInfo
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.os.SystemClock
import android.util.Log
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import org.json.JSONArray
import org.json.JSONObject

/**
 * Emoji in rows that slide sideways, like the iPhone emoji keyboard.
 *
 * All of it is decided in Rust (rust/core/src/strip.rs): rows, positions, which
 * emoji a finger touches, sliding and flicking, the pinned section names and the
 * section in view. This view only draws the cells Rust lists and passes touches
 * and animation frames to it.
 */
class EmojiStrip(context: Context, private val id: String) : View(context) {

    class Section(val name: String, val items: List<String>)

    interface Listener {
        fun onPick(emoji: String)
        fun onSectionInView(index: Int) {}
    }

    var listener: Listener? = null
    var hapticsEnabled = true

    /** Section names above the grid (off for the one-line search results). */
    var showLabels = true

    /** Shown when there is nothing to show (no search results). */
    var emptyText = ""

    private val dm = resources.displayMetrics
    private fun dp(v: Float) = v * dm.density
    private val debug = (context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0

    private var palette = Palette.DARK
    private var frame: JSONObject? = null

    private val emojiPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = DotFont.get(context)
        textSize = dp(11f)
    }
    private val pressPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rect = RectF()

    private var ticking = false
    private val tick = object : Runnable {
        override fun run() {
            ticking = false
            handle(call("strip.tick", JSONObject().put("t", SystemClock.uptimeMillis())))
        }
    }

    fun setPalette(p: Palette) {
        palette = p
        invalidate()
    }

    fun setSections(list: List<Section>) {
        val arr = JSONArray()
        for (s in list) arr.put(JSONObject().put("name", s.name).put("items", JSONArray(s.items)))
        handle(call("strip.set", JSONObject().put("labels", showLabels).put("sections", arr)))
    }

    fun scrollToSection(index: Int) {
        handle(call("strip.jump", JSONObject().put("section", index).put("t", SystemClock.uptimeMillis())))
    }

    private fun call(op: String, args: JSONObject): JSONObject? = Native.run(op, args.put("id", id))

    private fun handle(out: JSONObject?) {
        out ?: return
        out.optJSONObject("frame")?.let {
            frame = it
            invalidate()
        }
        if (out.has("pick")) {
            val e = out.optString("pick")
            if (hapticsEnabled) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            listener?.onPick(e)
        }
        if (out.has("section")) {
            listener?.onSectionInView(out.optInt("section"))
        }
        if (out.optBoolean("animating") && !ticking) {
            ticking = true
            postOnAnimation(tick)
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        handle(
            call(
                "strip.size",
                JSONObject().put("width", w.toDouble()).put("height", h.toDouble()).put("density", dm.density.toDouble()),
            ),
        )
    }

    override fun onDetachedFromWindow() {
        super.onDetachedFromWindow()
        removeCallbacks(tick)
        ticking = false
    }

    // ---------- drawing ----------

    override fun onDraw(canvas: Canvas) {
        val f = frame
        if (f == null || f.optBoolean("empty", true)) {
            if (emptyText.isNotEmpty()) {
                labelPaint.color = palette.hint
                labelPaint.textAlign = Paint.Align.CENTER
                canvas.drawText(emptyText, width / 2f, height / 2f + labelPaint.textSize / 3, labelPaint)
                labelPaint.textAlign = Paint.Align.LEFT
            }
            return
        }
        val cell = f.optDouble("cell", 0.0).toFloat()
        if (cell <= 0f) return
        emojiPaint.textSize = cell * 0.62f

        f.optJSONArray("pressed")?.let {
            val x = it.optDouble(0).toFloat()
            val y = it.optDouble(1).toFloat()
            pressPaint.color = palette.special
            rect.set(x + dp(2f), y + dp(2f), x + cell - dp(2f), y + cell - dp(2f))
            canvas.drawRoundRect(rect, dp(10f), dp(10f), pressPaint)
        }

        val cells = f.optJSONArray("cells") ?: JSONArray()
        val lift = (emojiPaint.descent() + emojiPaint.ascent()) / 2f
        for (i in 0 until cells.length()) {
            val c = cells.optJSONObject(i) ?: continue
            val x = c.optDouble("x").toFloat()
            val y = c.optDouble("y").toFloat()
            canvas.drawText(c.optString("e"), x + cell / 2f, y + cell / 2f - lift, emojiPaint)
        }

        val labels = f.optJSONArray("labels") ?: JSONArray()
        labelPaint.color = palette.hint
        for (i in 0 until labels.length()) {
            val l = labels.optJSONObject(i) ?: continue
            canvas.drawText(l.optString("t"), l.optDouble("x").toFloat(), l.optDouble("y").toFloat(), labelPaint)
        }
    }

    // ---------- touch ----------

    private fun touch(action: String, e: MotionEvent) {
        handle(
            call(
                "strip.touch",
                JSONObject()
                    .put("action", action)
                    .put("x", e.x.toDouble())
                    .put("y", e.y.toDouble())
                    .put("t", e.eventTime),
            ),
        )
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                parent?.requestDisallowInterceptTouchEvent(true)
                touch("down", e)
            }
            MotionEvent.ACTION_MOVE -> touch("move", e)
            MotionEvent.ACTION_UP -> {
                touch("up", e)
                if (debug) Log.i("OBTEST", "strip up ${frame?.optJSONArray("cells")?.optJSONObject(0)?.optDouble("x")}")
            }
            MotionEvent.ACTION_CANCEL -> touch("cancel", e)
        }
        return true
    }
}
