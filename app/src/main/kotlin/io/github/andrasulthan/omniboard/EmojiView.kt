package io.github.andrasulthan.omniboard

import android.annotation.SuppressLint
import android.content.Context
import android.content.pm.ApplicationInfo
import android.graphics.ColorMatrix
import android.graphics.ColorMatrixColorFilter
import android.graphics.Paint
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView

/**
 * The emoji panel, laid out like the iPhone one: a search box on top, emoji in
 * rows that slide sideways through all categories, and at the bottom "abc",
 * one icon per category and delete.
 */
class EmojiView(context: Context, private val listener: Listener) : LinearLayout(context) {

    interface Listener {
        fun onEmoji(emoji: String)
        fun onEmojiDelete()
        fun onEmojiBack()
        fun onEmojiSearch()
    }

    var hapticsEnabled = true
        set(v) {
            field = v
            strip.hapticsEnabled = v
        }

    private val match = ViewGroup.LayoutParams.MATCH_PARENT
    private val wrap = ViewGroup.LayoutParams.WRAP_CONTENT
    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()

    private var palette = Palette.DARK
    private val dotFont = DotFont.get(context)

    private val searchBox = LinearLayout(context)
    private val searchIcon = TextView(context)
    private val searchHint = TextView(context)
    private val strip = EmojiStrip(context, "panel")
    private val bottomRow = LinearLayout(context)
    private val abcKey = TextView(context)
    private val tabRow = LinearLayout(context)
    private val deleteKey = TextView(context)

    private val tabTexts = mutableListOf<TextView>()
    private val tabDots = mutableListOf<View>()
    private var hasRecent = false

    private val grayscale = Paint().apply {
        colorFilter = ColorMatrixColorFilter(ColorMatrix().apply { setSaturation(0f) })
    }

    private val handler = Handler(Looper.getMainLooper())
    private val repeatDelete = object : Runnable {
        override fun run() {
            listener.onEmojiDelete()
            handler.postDelayed(this, 50)
        }
    }

    init {
        orientation = VERTICAL

        // ---- search box ----
        searchBox.orientation = HORIZONTAL
        searchBox.gravity = Gravity.CENTER_VERTICAL
        searchBox.setPadding(dp(12), 0, dp(12), 0)
        searchIcon.text = "⌕"
        searchIcon.textSize = 17f
        searchHint.text = context.getString(R.string.search_emoji)
        searchHint.textSize = 14f
        searchBox.addView(searchIcon, LayoutParams(wrap, wrap))
        searchBox.addView(searchHint, LayoutParams(0, wrap, 1f).apply { marginStart = dp(8) })
        searchBox.setOnClickListener { tap(); listener.onEmojiSearch() }
        addView(searchBox, LayoutParams(match, dp(36)).apply { setMargins(dp(8), dp(6), dp(8), dp(2)) })

        // ---- emoji, sliding sideways ----
        strip.listener = object : EmojiStrip.Listener {
            override fun onPick(emoji: String) = listener.onEmoji(emoji)
            override fun onSectionInView(index: Int) = highlight(index)
        }
        addView(strip, LayoutParams(match, 0, 1f))

        // ---- abc | category icons | delete ----
        bottomRow.orientation = HORIZONTAL
        bottomRow.gravity = Gravity.CENTER_VERTICAL
        bottomRow.setPadding(dp(4), dp(2), dp(4), dp(4))

        abcKey.text = "abc"
        abcKey.typeface = dotFont
        abcKey.textSize = 14f
        abcKey.gravity = Gravity.CENTER
        abcKey.setOnClickListener { tap(); listener.onEmojiBack() }

        tabRow.orientation = HORIZONTAL
        tabRow.gravity = Gravity.CENTER_VERTICAL

        deleteKey.text = "⌫"
        deleteKey.textSize = 18f
        deleteKey.gravity = Gravity.CENTER
        setupDeleteRepeat()

        bottomRow.addView(abcKey, LayoutParams(dp(48), dp(34)))
        bottomRow.addView(tabRow, LayoutParams(0, match, 1f).apply { setMargins(dp(4), 0, dp(4), 0) })
        bottomRow.addView(deleteKey, LayoutParams(dp(48), dp(34)))
        addView(bottomRow, LayoutParams(match, dp(44)))

        setPalette(Palette.DARK)
    }

    private fun buildTabs() {
        tabRow.removeAllViews()
        tabTexts.clear()
        tabDots.clear()
        val icons = (if (hasRecent) listOf("🕘") else emptyList()) + EmojiData.categories.map { it.icon }
        icons.forEachIndexed { i, icon ->
            val cell = LinearLayout(context).apply {
                orientation = VERTICAL
                gravity = Gravity.CENTER
            }
            val tv = TextView(context).apply {
                text = icon
                textSize = 15f
                gravity = Gravity.CENTER
            }
            val dot = View(context).apply {
                background = GradientDrawable().apply {
                    shape = GradientDrawable.OVAL
                    setColor(palette.accent)
                }
            }
            cell.addView(tv, LayoutParams(wrap, wrap))
            cell.addView(dot, LayoutParams(dp(4), dp(4)).apply { topMargin = dp(2) })
            cell.setOnClickListener { tap(); strip.scrollToSection(i) }
            tabRow.addView(cell, LayoutParams(0, match, 1f))
            tabTexts.add(tv)
            tabDots.add(dot)
        }
    }

    private val debug = (context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0

    private fun highlight(index: Int) {
        if (debug) Log.i("OBTEST", "emoji section $index")
        tabTexts.forEachIndexed { i, tv ->
            val on = i == index
            tv.alpha = if (on) 1f else 0.5f
            if (on) tv.setLayerType(View.LAYER_TYPE_NONE, null)
            else tv.setLayerType(View.LAYER_TYPE_HARDWARE, grayscale)
            tabDots[i].visibility = if (on) View.VISIBLE else View.INVISIBLE
        }
    }

    fun setPalette(p: Palette) {
        palette = p
        setBackgroundColor(p.background)
        searchBox.background = round(p.key, dp(18))
        searchIcon.setTextColor(p.hint)
        searchHint.setTextColor(p.hint)
        abcKey.setTextColor(p.text)
        abcKey.background = round(p.special, dp(10))
        deleteKey.setTextColor(p.text)
        deleteKey.background = round(p.special, dp(10))
        strip.setPalette(p)
        tabDots.forEach { (it.background as? GradientDrawable)?.setColor(p.accent) }
    }

    /** Called every time the panel opens: recent emoji first, if there are any. */
    fun show(recentEmojis: List<String>) {
        val recent = recentEmojis.filter { it.isNotBlank() }
        hasRecent = recent.isNotEmpty()
        val sections = mutableListOf<EmojiStrip.Section>()
        if (hasRecent) sections.add(EmojiStrip.Section(context.getString(R.string.recent_emoji), recent))
        EmojiData.categories.forEachIndexed { i, c ->
            sections.add(EmojiStrip.Section(c.name, EmojiData.supported(i)))
        }
        buildTabs()
        strip.setSections(sections)
        highlight(0)
        if (debug) postDelayed({ logGeometry() }, 600)
    }

    /** Debug builds only: where things are on screen, for the device test. */
    private fun logGeometry() {
        val loc = IntArray(2)
        searchBox.getLocationOnScreen(loc)
        Log.i("OBTEST", "emojibox ${loc[0] + searchBox.width / 2} ${loc[1] + searchBox.height / 2}")
        strip.getLocationOnScreen(loc)
        Log.i("OBTEST", "emojistrip ${loc[0]} ${loc[1]} ${strip.width} ${strip.height}")
        val last = tabRow.getChildAt(tabRow.childCount - 1) ?: return
        last.getLocationOnScreen(loc)
        Log.i("OBTEST", "emojilasttab ${loc[0] + last.width / 2} ${loc[1] + last.height / 2}")
    }

    fun reset() {
        handler.removeCallbacksAndMessages(null)
    }

    private fun tap() {
        if (hapticsEnabled) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
    }

    private fun round(color: Int, radius: Int) = GradientDrawable().apply {
        cornerRadius = radius.toFloat()
        setColor(color)
    }

    @SuppressLint("ClickableViewAccessibility")
    private fun setupDeleteRepeat() {
        deleteKey.setOnTouchListener { v, e ->
            when (e.actionMasked) {
                MotionEvent.ACTION_DOWN -> {
                    tap()
                    v.alpha = 0.6f
                    listener.onEmojiDelete()
                    handler.postDelayed(repeatDelete, 400)
                }
                MotionEvent.ACTION_UP, MotionEvent.ACTION_CANCEL -> {
                    v.alpha = 1f
                    handler.removeCallbacks(repeatDelete)
                }
            }
            true
        }
    }
}
