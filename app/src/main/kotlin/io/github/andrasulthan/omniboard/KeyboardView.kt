package io.github.andrasulthan.omniboard

import android.animation.ValueAnimator
import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.ApplicationInfo
import android.content.res.Configuration
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Path
import android.graphics.Point
import android.graphics.RectF
import android.os.Build
import android.util.Log
import android.util.TypedValue
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import org.json.JSONObject

/** One key as the Rust core describes it. */
class Key(
    val kind: String,
    val label: String,
    val hint: String?,
    val style: String,
    val pill: Boolean,
    val rect: RectF,
)

/**
 * Draws the keyboard the Rust core describes and passes touches back to it.
 * It decides nothing itself: which key was hit, long-press, repeat and the
 * space-bar trackpad all happen in rust/core/src/keyboard.rs.
 */
class KeyboardView(context: Context) : View(context) {

    interface Listener {
        /** The view got a (new) width: lay the keys out for it. */
        fun onMetrics(width: Int, landscape: Boolean, bottomInset: Int)
        fun onTouch(action: String, id: Int, x: Float, y: Float, t: Long)
    }

    var listener: Listener? = null

    /** Height of the navigation bar or gesture line under the keys. */
    var bottomInset = 0
        private set

    private val dm = resources.displayMetrics
    private fun dp(v: Float) = v * dm.density
    private fun sp(v: Float) = TypedValue.applyDimension(TypedValue.COMPLEX_UNIT_SP, v, dm)

    private val radius = dp(12f)
    private val debug = (context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0

    // The frame from the Rust core.
    private var keys: List<Key> = emptyList()
    private var frameHeight = 0
    private var page = "letters"
    private var shift = "off"
    private var incognito = false
    private var trackpad = false
    private var pressed = -1
    private var enterIcon = "return"

    private var palette = Palette.DARK
    private var lastMetrics: Triple<Int, Boolean, Int>? = null
    private var measuring = false

    private val dotFont = DotFont.get(context)
    private val keyPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val textPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.CENTER
        typeface = dotFont
    }
    private val hintPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        textAlign = Paint.Align.RIGHT
        textSize = sp(10f)
        typeface = dotFont
    }
    private val iconPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        style = Paint.Style.STROKE
        strokeWidth = dp(1.8f)
        strokeCap = Paint.Cap.ROUND
        strokeJoin = Paint.Join.ROUND
    }
    private val dotPaint = Paint(Paint.ANTI_ALIAS_FLAG)
    private val path = Path()
    private val arcRect = RectF()

    // Labels fade out while the trackpad is active and fade back in afterwards.
    private var labelAlpha = 1f
    private var fadeAnim: ValueAnimator? = null

    // Debug builds: log the keys again whenever the keyboard moves on screen.
    private val loggedAt = IntArray(2)
    private val probe = IntArray(2)
    private val relog = Runnable { logKeys() }

    init {
        if (debug) {
            viewTreeObserver.addOnPreDrawListener {
                getLocationOnScreen(probe)
                if (keys.isNotEmpty() && (probe[0] != loggedAt[0] || probe[1] != loggedAt[1])) {
                    loggedAt[0] = probe[0]
                    loggedAt[1] = probe[1]
                    removeCallbacks(relog)
                    postDelayed(relog, 400)
                }
                true
            }
        }
        // Keep keys above the gesture / navigation bar.
        setOnApplyWindowInsetsListener { _, insets ->
            val bottom = navBar(insets)
            if (bottomInset != bottom) {
                bottomInset = bottom
                requestLayout()
            }
            insets
        }
    }

    /**
     * Space to keep free under the keys. On Android 13 and newer the system can
     * draw its own "hide keyboard" and "switch keyboard" buttons there, and their
     * touch area (tappable element) can be taller than the gesture line.
     */
    private fun navBar(insets: WindowInsets): Int = if (Build.VERSION.SDK_INT >= 30) {
        val nav = insets.getInsets(WindowInsets.Type.navigationBars()).bottom
        val tap = insets.getInsets(WindowInsets.Type.tappableElement()).bottom
        if (debug) Log.i("OBTEST", "insets nav $nav tappable $tap")
        maxOf(nav, tap)
    } else {
        @Suppress("DEPRECATION")
        insets.systemWindowInsetBottom
    }

    fun setDark(dark: Boolean) {
        palette = if (dark) Palette.DARK else Palette.LIGHT
        invalidate()
    }

    /** Ask for a fresh layout next time (new keyboard session). */
    fun forgetMetrics() {
        lastMetrics = null
        requestLayout()
    }

    fun setFrame(f: JSONObject, layoutChanged: Boolean) {
        val arr = f.optJSONArray("keys") ?: return
        val list = ArrayList<Key>(arr.length())
        for (i in 0 until arr.length()) {
            val k = arr.optJSONObject(i) ?: continue
            val x = k.optDouble("x").toFloat()
            val y = k.optDouble("y").toFloat()
            list.add(
                Key(
                    kind = k.optString("kind"),
                    label = k.optString("label"),
                    hint = if (k.isNull("hint")) null else k.optString("hint"),
                    style = k.optString("style"),
                    pill = k.optBoolean("pill"),
                    rect = RectF(
                        x, y,
                        x + k.optDouble("w").toFloat(),
                        y + k.optDouble("h").toFloat(),
                    ),
                ),
            )
        }
        keys = list
        page = f.optString("page", page)
        shift = f.optString("shift", "off")
        incognito = f.optBoolean("incognito")
        trackpad = f.optBoolean("trackpad")
        pressed = if (f.isNull("pressed")) -1 else f.optInt("pressed", -1)
        enterIcon = f.optString("enter", "return")
        val h = f.optDouble("height", 0.0).toInt()
        if (h != frameHeight) {
            frameHeight = h
            if (!measuring) requestLayout()
        }
        invalidate()
        if (debug && layoutChanged) postDelayed({ logKeys() }, 500)
    }

    fun setTrackpad(on: Boolean) = fadeLabels(if (on) 0f else 1f)

    fun haptic(kind: String) {
        when (kind) {
            "tap" -> performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            "long" -> performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
        }
    }

    fun reset() {
        fadeAnim?.cancel()
        labelAlpha = 1f
        invalidate()
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = MeasureSpec.getSize(widthMeasureSpec)
        val landscape = isLandscape()
        val m = Triple(w, landscape, bottomInset)
        if (w > 0 && m != lastMetrics) {
            lastMetrics = m
            measuring = true
            try {
                listener?.onMetrics(w, landscape, bottomInset)
            } finally {
                measuring = false
            }
        }
        val h = if (frameHeight > 0) frameHeight else (dp(54f) * 4 + dp(5f)).toInt() + bottomInset
        setMeasuredDimension(w, h)
    }

    /**
     * The keyboard's configuration can lag behind a rotation on older Android
     * versions, so the real screen size decides too.
     */
    private fun isLandscape(): Boolean {
        if (resources.configuration.orientation == Configuration.ORIENTATION_LANDSCAPE) return true
        return try {
            val wm = context.getSystemService(Context.WINDOW_SERVICE) as WindowManager
            val size = Point()
            @Suppress("DEPRECATION")
            wm.defaultDisplay.getRealSize(size)
            size.x > size.y
        } catch (e: Exception) {
            false
        }
    }

    // ---------- drawing ----------

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(palette.background)
        if (keys.isEmpty()) {
            // The Rust core did not load: say so instead of showing an empty box.
            textPaint.color = palette.hint
            textPaint.textSize = sp(14f)
            canvas.drawText("omniboard core missing", width / 2f, height / 2f, textPaint)
            return
        }
        keys.forEachIndexed { i, k ->
            val r = if (k.pill) k.rect.height() / 2f else radius
            val isDown = i == pressed && !trackpad

            canvas.save()
            if (isDown) canvas.scale(0.94f, 0.94f, k.rect.centerX(), k.rect.centerY())

            // Keys stay visible as shapes; in trackpad mode they all turn the same grey.
            keyPaint.color = when {
                trackpad -> palette.key
                k.style == "accent" -> palette.accent
                isDown -> palette.pressedKey
                k.style == "key" -> palette.key
                else -> palette.special
            }
            canvas.drawRoundRect(k.rect, r, r, keyPaint)

            if (labelAlpha > 0.01f) {
                val fading = labelAlpha < 0.99f
                if (fading) canvas.saveLayerAlpha(k.rect, (labelAlpha * 255).toInt())

                when (k.kind) {
                    "shift" -> drawShift(canvas, k)
                    "delete" -> drawBackspace(canvas, k)
                    "enter" -> drawEnter(canvas, k)
                    "space" -> drawSpace(canvas, k)
                    "emoji" -> drawEmojiKey(canvas, k)
                    else -> drawLabel(canvas, k)
                }
                k.hint?.let {
                    hintPaint.color = palette.hint
                    canvas.drawText(it, k.rect.right - dp(6f), k.rect.top + dp(13f), hintPaint)
                }

                if (fading) canvas.restore()
            }
            canvas.restore()
        }
    }

    private fun drawLabel(canvas: Canvas, k: Key) {
        textPaint.color = palette.text
        textPaint.textSize = if (k.label.length > 1) sp(14f) else sp(22f)
        val y = k.rect.centerY() - (textPaint.descent() + textPaint.ascent()) / 2f
        canvas.drawText(k.label, k.rect.centerX(), y, textPaint)
    }

    private fun iconSize(k: Key) = k.rect.height() * 0.42f

    private fun drawShift(canvas: Canvas, k: Key) {
        val cx = k.rect.centerX()
        val cy = k.rect.centerY()
        val s = iconSize(k)
        path.reset()
        path.moveTo(cx, cy - s / 2f)
        path.lineTo(cx + s / 2f, cy)
        path.lineTo(cx + s / 4f, cy)
        path.lineTo(cx + s / 4f, cy + s / 2f)
        path.lineTo(cx - s / 4f, cy + s / 2f)
        path.lineTo(cx - s / 4f, cy)
        path.lineTo(cx - s / 2f, cy)
        path.close()
        iconPaint.color = palette.text
        iconPaint.style = if (shift == "off") Paint.Style.STROKE else Paint.Style.FILL_AND_STROKE
        canvas.drawPath(path, iconPaint)
        iconPaint.style = Paint.Style.STROKE
        if (shift == "locked") {
            dotPaint.color = palette.accent
            dotPaint.style = Paint.Style.FILL
            canvas.drawCircle(cx, cy + s / 2f + dp(6f), dp(2.5f), dotPaint)
        }
    }

    private fun drawBackspace(canvas: Canvas, k: Key) {
        val cx = k.rect.centerX()
        val cy = k.rect.centerY()
        val s = iconSize(k)
        path.reset()
        path.moveTo(cx - s * 0.6f, cy)
        path.lineTo(cx - s * 0.25f, cy - s * 0.4f)
        path.lineTo(cx + s * 0.6f, cy - s * 0.4f)
        path.lineTo(cx + s * 0.6f, cy + s * 0.4f)
        path.lineTo(cx - s * 0.25f, cy + s * 0.4f)
        path.close()
        path.moveTo(cx - s * 0.02f, cy - s * 0.15f)
        path.lineTo(cx + s * 0.3f, cy + s * 0.15f)
        path.moveTo(cx + s * 0.3f, cy - s * 0.15f)
        path.lineTo(cx - s * 0.02f, cy + s * 0.15f)
        iconPaint.color = palette.text
        canvas.drawPath(path, iconPaint)
    }

    private fun drawEmojiKey(canvas: Canvas, k: Key) {
        val cx = k.rect.centerX()
        val cy = k.rect.centerY()
        val s = iconSize(k)
        iconPaint.color = palette.text
        canvas.drawCircle(cx, cy, s * 0.5f, iconPaint)
        dotPaint.color = palette.text
        dotPaint.style = Paint.Style.FILL
        canvas.drawCircle(cx - s * 0.17f, cy - s * 0.1f, s * 0.06f, dotPaint)
        canvas.drawCircle(cx + s * 0.17f, cy - s * 0.1f, s * 0.06f, dotPaint)
        arcRect.set(cx - s * 0.25f, cy - s * 0.18f, cx + s * 0.25f, cy + s * 0.28f)
        canvas.drawArc(arcRect, 20f, 140f, false, iconPaint)
    }

    private fun drawEnter(canvas: Canvas, k: Key) {
        val cx = k.rect.centerX()
        val cy = k.rect.centerY()
        val s = iconSize(k)
        iconPaint.color = Color.WHITE
        path.reset()
        when (enterIcon) {
            "search" -> {
                canvas.drawCircle(cx - s * 0.1f, cy - s * 0.1f, s * 0.3f, iconPaint)
                path.moveTo(cx + s * 0.12f, cy + s * 0.12f)
                path.lineTo(cx + s * 0.42f, cy + s * 0.42f)
            }
            "go", "send", "next" -> {
                path.moveTo(cx - s * 0.45f, cy)
                path.lineTo(cx + s * 0.45f, cy)
                path.moveTo(cx + s * 0.15f, cy - s * 0.3f)
                path.lineTo(cx + s * 0.45f, cy)
                path.lineTo(cx + s * 0.15f, cy + s * 0.3f)
            }
            "previous" -> {
                path.moveTo(cx + s * 0.45f, cy)
                path.lineTo(cx - s * 0.45f, cy)
                path.moveTo(cx - s * 0.15f, cy - s * 0.3f)
                path.lineTo(cx - s * 0.45f, cy)
                path.lineTo(cx - s * 0.15f, cy + s * 0.3f)
            }
            "done" -> {
                path.moveTo(cx - s * 0.4f, cy)
                path.lineTo(cx - s * 0.1f, cy + s * 0.3f)
                path.lineTo(cx + s * 0.45f, cy - s * 0.3f)
            }
            else -> {
                path.moveTo(cx + s * 0.45f, cy - s * 0.4f)
                path.lineTo(cx + s * 0.45f, cy + s * 0.1f)
                path.lineTo(cx - s * 0.45f, cy + s * 0.1f)
                path.moveTo(cx - s * 0.2f, cy - s * 0.15f)
                path.lineTo(cx - s * 0.45f, cy + s * 0.1f)
                path.lineTo(cx - s * 0.2f, cy + s * 0.35f)
            }
        }
        canvas.drawPath(path, iconPaint)
    }

    private fun drawSpace(canvas: Canvas, k: Key) {
        val label = "omniboard"
        textPaint.color = palette.hint
        textPaint.textSize = sp(11f)
        val textW = textPaint.measureText(label)
        val r = dp(3.5f)
        val between = dp(7f)
        val total = 2 * r + between + textW
        val startX = k.rect.centerX() - total / 2f
        val cy = k.rect.centerY()

        // Red dot: filled normally, hollow in password fields (nothing is remembered there).
        dotPaint.color = palette.accent
        dotPaint.style = if (incognito) Paint.Style.STROKE else Paint.Style.FILL
        dotPaint.strokeWidth = dp(1.5f)
        canvas.drawCircle(startX + r, cy, r, dotPaint)

        val y = cy - (textPaint.descent() + textPaint.ascent()) / 2f
        canvas.drawText(label, startX + 2 * r + between + textW / 2f, y, textPaint)
    }

    private fun fadeLabels(to: Float) {
        fadeAnim?.cancel()
        fadeAnim = ValueAnimator.ofFloat(labelAlpha, to).apply {
            duration = 180
            addUpdateListener {
                labelAlpha = it.animatedValue as Float
                invalidate()
            }
            start()
        }
    }

    /** Debug builds only: where each key is on screen, for the automatic device test. */
    private fun logKeys() {
        val loc = IntArray(2)
        getLocationOnScreen(loc)
        Log.i("OBTEST", "page $page ${keys.size}")
        Log.i("OBTEST", "metrics $lastMetrics height $frameHeight")
        for (k in keys) {
            val name = if (k.kind == "text") "text:${k.label.lowercase()}" else k.kind
            Log.i(
                "OBTEST",
                "key $name ${(loc[0] + k.rect.centerX()).toInt()} ${(loc[1] + k.rect.centerY()).toInt()}",
            )
        }
        Log.i("OBTEST", "keys done")
    }

    // ---------- touch ----------

    private fun send(action: String, e: MotionEvent, i: Int) {
        listener?.onTouch(action, e.getPointerId(i), e.getX(i), e.getY(i), e.eventTime)
    }

    @SuppressLint("ClickableViewAccessibility")
    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> send("down", e, 0)
            MotionEvent.ACTION_POINTER_DOWN -> send("pointer_down", e, e.actionIndex)
            // The core only follows the finger that is holding a key.
            MotionEvent.ACTION_MOVE -> for (i in 0 until e.pointerCount) send("move", e, i)
            MotionEvent.ACTION_POINTER_UP -> send("pointer_up", e, e.actionIndex)
            MotionEvent.ACTION_UP -> send("up", e, e.actionIndex)
            MotionEvent.ACTION_CANCEL -> send("cancel", e, 0)
        }
        return true
    }
}
