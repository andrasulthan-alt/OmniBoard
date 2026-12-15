package io.github.andrasulthan.omniboard

import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.ApplicationInfo
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.util.Log
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.VelocityTracker
import android.view.View
import android.view.ViewConfiguration
import android.widget.OverScroller
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt

/**
 * Emoji in a few rows that slide sideways, one section after another, like the
 * iPhone emoji keyboard. Each section starts in a new column and has its name
 * above it; the name of the section in view stays pinned at the left.
 *
 * With [showLabels] off and one row it is the result line of the emoji search.
 */
class EmojiStrip(context: Context) : View(context) {

    class Section(val name: String, val items: List<String>)

    interface Listener {
        fun onPick(emoji: String)
        fun onSectionInView(index: Int) {}
    }

    var listener: Listener? = null
    var hapticsEnabled = true
    var showLabels = true
        set(v) {
            field = v
            requestLayout()
        }

    /** Shown when there is nothing to show (no search results). */
    var emptyText = ""

    private val dm = resources.displayMetrics
    private fun dp(v: Float) = v * dm.density

    private val cellMin = dp(36f)
    private val sectionGap = dp(14f)
    private val padStart = dp(6f)
    private val labelHeight get() = if (showLabels) dp(18f) else 0f

    private var sections: List<Section> = emptyList()
    private var starts = IntArray(0) // first column of each section
    private var totalColumns = 0
    private var rows = 4
    private var cell = cellMin
    private var palette = Palette.DARK

    private val emojiPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER }
    private val labelPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = DotFont.get(context)
        textSize = dp(11f)
    }
    private val pressPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val rect = RectF()

    private val scroller = OverScroller(context)
    private var velocity: VelocityTracker? = null
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private val minFling = ViewConfiguration.get(context).scaledMinimumFlingVelocity
    private val maxFling = ViewConfiguration.get(context).scaledMaximumFlingVelocity

    private var scroll = 0f
    private var downX = 0f
    private var lastX = 0f
    private var dragging = false
    private var pressed = -1 // flat index of the pressed emoji
    private var sectionInView = -1
    private val debug = (context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0

    fun setPalette(p: Palette) {
        palette = p
        invalidate()
    }

    fun setSections(list: List<Section>) {
        sections = list.filter { it.items.isNotEmpty() }
        relayoutColumns()
        scroller.forceFinished(true)
        scroll = 0f
        sectionInView = -1
        reportSection()
        invalidate()
    }

    fun scrollToSection(index: Int) {
        if (index !in starts.indices) return
        val target = clampScroll(columnX(starts[index]) - padStart)
        scroller.forceFinished(true)
        scroller.startScroll(scroll.roundToInt(), 0, (target - scroll).roundToInt(), 0, 260)
        postInvalidateOnAnimation()
    }

    // ---------- geometry ----------

    private fun relayoutColumns() {
        val gridH = height - labelHeight
        rows = if (gridH <= 0f) 4 else max(1, (gridH / cellMin).toInt())
        cell = if (gridH <= 0f) cellMin else gridH / rows
        emojiPaint.textSize = cell * 0.62f
        starts = IntArray(sections.size)
        var col = 0
        sections.forEachIndexed { i, s ->
            starts[i] = col
            col += ceil(s.items.size / rows.toFloat()).toInt()
        }
        totalColumns = col
    }

    /** Sections before column [col] add a gap each. */
    private fun sectionOf(col: Int): Int {
        var s = 0
        while (s + 1 < starts.size && starts[s + 1] <= col) s++
        return s
    }

    private fun columnX(col: Int): Float = padStart + col * cell + sectionOf(col) * sectionGap

    private fun contentWidth(): Float =
        if (totalColumns == 0) 0f else columnX(totalColumns - 1) + cell + padStart

    private fun clampScroll(v: Float): Float = v.coerceIn(0f, max(0f, contentWidth() - width))

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        relayoutColumns()
        scroll = clampScroll(scroll)
    }

    // ---------- drawing ----------

    override fun onDraw(canvas: Canvas) {
        if (sections.isEmpty()) {
            if (emptyText.isNotEmpty()) {
                labelPaint.color = palette.hint
                labelPaint.textAlign = Paint.Align.CENTER
                canvas.drawText(emptyText, width / 2f, height / 2f + labelPaint.textSize / 3, labelPaint)
                labelPaint.textAlign = Paint.Align.LEFT
            }
            return
        }
        val top = labelHeight
        var flat = 0
        sections.forEachIndexed { si, s ->
            val first = starts[si]
            val cols = ceil(s.items.size / rows.toFloat()).toInt()
            val x0 = columnX(first) - scroll
            val x1 = x0 + cols * cell
            if (x1 >= 0 && x0 <= width) {
                s.items.forEachIndexed { i, e ->
                    val x = x0 + (i / rows) * cell
                    if (x + cell >= 0 && x <= width) {
                        val y = top + (i % rows) * cell
                        if (flat + i == pressed) {
                            pressPaint.color = palette.special
                            rect.set(x + dp(2f), y + dp(2f), x + cell - dp(2f), y + cell - dp(2f))
                            canvas.drawRoundRect(rect, dp(10f), dp(10f), pressPaint)
                        }
                        val ty = y + cell / 2f - (emojiPaint.descent() + emojiPaint.ascent()) / 2f
                        canvas.drawText(e, x + cell / 2f, ty, emojiPaint)
                    }
                }
            }
            if (showLabels) drawLabel(canvas, si, x0, x1)
            flat += s.items.size
        }
    }

    /** The name sticks to the left edge while its section is in view. */
    private fun drawLabel(canvas: Canvas, si: Int, x0: Float, x1: Float) {
        val name = sections[si].name.uppercase()
        val w = labelPaint.measureText(name)
        var x = max(x0 + dp(4f), padStart + dp(4f))
        x = min(x, x1 - w - dp(4f))
        if (x + w < 0 || x > width) return
        labelPaint.color = palette.hint
        canvas.drawText(name, x, labelHeight - dp(5f), labelPaint)
    }

    override fun computeScroll() {
        if (scroller.computeScrollOffset()) {
            scroll = clampScroll(scroller.currX.toFloat())
            reportSection()
            postInvalidateOnAnimation()
        }
    }

    private fun reportSection() {
        if (sections.isEmpty()) return
        // The section that fills the middle of the view.
        val mid = scroll + width / 3f
        var s = 0
        while (s + 1 < starts.size && columnX(starts[s + 1]) <= mid) s++
        if (scroll >= contentWidth() - width - 1 && width > 0) s = sections.lastIndex
        if (s != sectionInView) {
            sectionInView = s
            listener?.onSectionInView(s)
        }
    }

    // ---------- touch ----------

    private fun emojiAt(x: Float, y: Float): Int {
        if (y < labelHeight) return -1
        val row = ((y - labelHeight) / cell).toInt()
        if (row !in 0 until rows) return -1
        val cx = x + scroll
        var flat = 0
        sections.forEachIndexed { si, s ->
            val x0 = columnX(starts[si])
            val col = ((cx - x0) / cell).toInt()
            val cols = ceil(s.items.size / rows.toFloat()).toInt()
            if (cx >= x0 && col < cols) {
                val i = col * rows + row
                return if (i < s.items.size) flat + i else -1
            }
            flat += s.items.size
        }
        return -1
    }

    private fun emojiByFlat(flat: Int): String? {
        var f = flat
        for (s in sections) {
            if (f < s.items.size) return s.items[f]
            f -= s.items.size
        }
        return null
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (velocity == null) velocity = VelocityTracker.obtain()
        velocity?.addMovement(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                scroller.forceFinished(true)
                downX = e.x
                lastX = e.x
                dragging = false
                pressed = emojiAt(e.x, e.y)
                parent?.requestDisallowInterceptTouchEvent(true)
                invalidate()
            }
            MotionEvent.ACTION_MOVE -> {
                if (!dragging && abs(e.x - downX) > slop) {
                    dragging = true
                    pressed = -1
                }
                if (dragging) {
                    scroll = clampScroll(scroll + (lastX - e.x))
                    reportSection()
                    invalidate()
                }
                lastX = e.x
            }
            MotionEvent.ACTION_UP -> {
                if (debug) Log.i("OBTEST", "strip up dragged=$dragging scroll=${scroll.roundToInt()} max=${(contentWidth() - width).roundToInt()}")
                if (dragging) {
                    velocity?.computeCurrentVelocity(1000, maxFling.toFloat())
                    val vx = velocity?.xVelocity ?: 0f
                    if (abs(vx) > minFling) {
                        scroller.fling(
                            scroll.roundToInt(), 0, -vx.roundToInt(), 0,
                            0, max(0, (contentWidth() - width).roundToInt()), 0, 0,
                        )
                        postInvalidateOnAnimation()
                    }
                } else if (pressed >= 0) {
                    emojiByFlat(pressed)?.let {
                        if (hapticsEnabled) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
                        listener?.onPick(it)
                    }
                }
                pressed = -1
                dragging = false
                velocity?.recycle()
                velocity = null
                invalidate()
            }
            MotionEvent.ACTION_CANCEL -> {
                pressed = -1
                dragging = false
                velocity?.recycle()
                velocity = null
                invalidate()
            }
        }
        return true
    }
}
