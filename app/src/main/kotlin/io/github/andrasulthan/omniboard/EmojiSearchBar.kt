package io.github.andrasulthan.omniboard

import android.content.Context
import android.content.pm.ApplicationInfo
import android.graphics.drawable.GradientDrawable
import android.util.Log
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.TextView

/**
 * Shown above the letters while searching emoji: a back arrow, the search text
 * (typed with OmniBoard's own keys) and one line of results that slides sideways.
 */
class EmojiSearchBar(context: Context, private val listener: Listener) : LinearLayout(context) {

    interface Listener {
        fun onSearchPick(emoji: String)
        fun onSearchClose()
    }

    var hapticsEnabled = true
        set(v) {
            field = v
            results.hapticsEnabled = v
        }

    private fun dp(v: Int) = (v * resources.displayMetrics.density).toInt()
    private val match = ViewGroup.LayoutParams.MATCH_PARENT

    private val top = LinearLayout(context)
    private val back = TextView(context)
    private val box = LinearLayout(context)
    private val text = TextView(context)
    private val cursor = TextView(context)
    private val results = EmojiStrip(context, "search")
    private var palette = Palette.DARK
    private var recent: List<String> = emptyList()

    init {
        orientation = VERTICAL

        top.orientation = HORIZONTAL
        top.gravity = Gravity.CENTER_VERTICAL
        back.text = "←"
        back.textSize = 20f
        back.gravity = Gravity.CENTER
        back.setOnClickListener {
            if (hapticsEnabled) performHapticFeedback(HapticFeedbackConstants.KEYBOARD_TAP)
            listener.onSearchClose()
        }
        box.orientation = HORIZONTAL
        box.gravity = Gravity.CENTER_VERTICAL
        box.setPadding(dp(12), 0, dp(12), 0)
        text.textSize = 15f
        text.maxLines = 1
        cursor.text = "|"
        cursor.textSize = 16f
        box.addView(text, LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        box.addView(cursor, LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        top.addView(back, LayoutParams(dp(44), match))
        top.addView(box, LayoutParams(0, dp(36), 1f).apply { marginEnd = dp(8) })
        addView(top, LayoutParams(match, dp(44)))

        results.showLabels = false
        results.listener = object : EmojiStrip.Listener {
            override fun onPick(emoji: String) = listener.onSearchPick(emoji)
        }
        addView(results, LayoutParams(match, dp(48)))

        setPalette(Palette.DARK)
    }

    fun setPalette(p: Palette) {
        palette = p
        setBackgroundColor(p.background)
        back.setTextColor(p.text)
        box.background = GradientDrawable().apply {
            cornerRadius = dp(18).toFloat()
            setColor(p.key)
        }
        cursor.setTextColor(p.accent)
        results.setPalette(p)
        update(text.tag as? String ?: "", emptyList())
    }

    /** Opens with the recent emoji in the result line until something is typed. */
    fun open(recentEmojis: List<String>) {
        recent = recentEmojis.filter { it.isNotBlank() }
        update("", emptyList())
        if ((context.applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0) {
            postDelayed({ logGeometry() }, 600)
        }
    }

    /** Debug builds only: where the result line is on screen, for the device test. */
    fun logGeometry() {
        val loc = IntArray(2)
        results.getLocationOnScreen(loc)
        Log.i("OBTEST", "searchresults ${loc[0]} ${loc[1]} ${results.width} ${results.height}")
    }

    fun update(query: String, found: List<String>) {
        text.tag = query
        results.emptyText = if (query.isEmpty()) "" else context.getString(R.string.no_emoji_found)
        if (query.isEmpty()) {
            text.text = context.getString(R.string.search_emoji)
            text.setTextColor(palette.hint)
            results.setSections(listOf(EmojiStrip.Section("", recent)))
        } else {
            text.text = query
            text.setTextColor(palette.text)
            results.setSections(listOf(EmojiStrip.Section("", found)))
        }
    }
}
