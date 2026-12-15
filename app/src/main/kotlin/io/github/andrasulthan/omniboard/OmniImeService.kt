package io.github.andrasulthan.omniboard

import android.content.Context
import android.content.pm.ApplicationInfo
import android.inputmethodservice.InputMethodService
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.util.Log
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.FrameLayout
import android.widget.LinearLayout
import org.json.JSONArray
import org.json.JSONObject

/**
 * The Android side of the keyboard. It only carries out what the Rust core
 * (rust/core) asks for: type text, delete, move the cursor, start timers,
 * vibrate and redraw. It never reads the text you type.
 */
class OmniImeService :
    InputMethodService(),
    KeyboardView.Listener,
    EmojiView.Listener,
    EmojiSearchBar.Listener {

    private var keyboard: KeyboardView? = null
    private var emojiPanel: EmojiView? = null
    private var searchBar: EmojiSearchBar? = null
    private val timers = Handler(Looper.getMainLooper())

    /** Passwords and fields that ask us not to learn: no emoji history there. */
    private var privateField = false

    private val debug by lazy { (applicationInfo.flags and ApplicationInfo.FLAG_DEBUGGABLE) != 0 }

    override fun onCreate() {
        super.onCreate()
        CrashLog.install(this)
    }

    /**
     * Never take over the whole screen in landscape (the default for keyboards).
     * The app stays visible and the keys get lower instead.
     */
    override fun onEvaluateFullscreenMode(): Boolean = false

    override fun onCreateInputView(): View {
        val kb = KeyboardView(this)
        kb.listener = this
        kb.setDark(Prefs(this).isDark(this))
        val ev = EmojiView(this, this)
        ev.visibility = View.GONE
        val sb = EmojiSearchBar(this, this)
        sb.visibility = View.GONE
        keyboard = kb
        emojiPanel = ev
        searchBar = sb
        val keys = FrameLayout(this).apply {
            addView(
                kb,
                FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT),
            )
            addView(
                ev,
                FrameLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT),
            )
        }
        // The emoji search line sits above the keys while it is open.
        return LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            addView(sb, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            addView(keys, LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT))
        }
    }

    override fun onStartInputView(info: EditorInfo, restarting: Boolean) {
        super.onStartInputView(info, restarting)
        hideEmoji()
        searchBar?.visibility = View.GONE
        val prefs = Prefs(this)
        keyboard?.setDark(prefs.isDark(this))
        apply(
            Native.run(
                "kb.settings",
                JSONObject().put("haptics", prefs.haptics).put("auto_cap", prefs.autoCap),
            ),
        )
        privateField = Native.run(
            "field.info",
            JSONObject().put("input_type", info.inputType).put("ime_options", info.imeOptions),
        )?.optBoolean("private", true) ?: true
        apply(
            Native.run(
                "kb.start",
                JSONObject()
                    .put("input_type", info.inputType)
                    .put("ime_options", info.imeOptions)
                    .put("sel_start", info.initialSelStart)
                    .put("sel_end", info.initialSelEnd),
            ),
        )
    }

    override fun onFinishInputView(finishingInput: Boolean) {
        super.onFinishInputView(finishingInput)
        timers.removeCallbacksAndMessages(null)
        hideEmoji()
        searchBar?.visibility = View.GONE
        apply(Native.run("kb.finish"))
        keyboard?.reset()
    }

    override fun onUpdateSelection(
        oldSelStart: Int, oldSelEnd: Int,
        newSelStart: Int, newSelEnd: Int,
        candidatesStart: Int, candidatesEnd: Int,
    ) {
        super.onUpdateSelection(oldSelStart, oldSelEnd, newSelStart, newSelEnd, candidatesStart, candidatesEnd)
        // Only positions, never the text itself.
        apply(
            Native.run(
                "kb.selection",
                JSONObject()
                    .put("sel_start", newSelStart)
                    .put("sel_end", newSelEnd)
                    .put("t", SystemClock.uptimeMillis()),
            ),
        )
    }

    // ---------- KeyboardView.Listener ----------

    override fun onMetrics(width: Int, landscape: Boolean, bottomInset: Int) {
        apply(
            Native.run(
                "kb.metrics",
                JSONObject()
                    .put("width", width)
                    .put("density", resources.displayMetrics.density.toDouble())
                    .put("landscape", landscape)
                    .put("bottom_inset", bottomInset),
            ),
        )
    }

    override fun onTouch(action: String, id: Int, x: Float, y: Float, t: Long) {
        apply(
            Native.run(
                "kb.touch",
                JSONObject()
                    .put("action", action)
                    .put("id", id)
                    .put("x", x.toDouble())
                    .put("y", y.toDouble())
                    .put("t", t),
            ),
        )
    }

    // ---------- carrying out what the core says ----------

    private fun apply(out: JSONObject?) {
        out ?: return
        if (out.optBoolean("cancel_timers")) timers.removeCallbacksAndMessages(null)
        out.optJSONArray("actions")?.let { perform(it) }
        out.optJSONArray("timers")?.let { arr ->
            for (i in 0 until arr.length()) {
                val tm = arr.optJSONObject(i) ?: continue
                val name = tm.optString("name")
                val gen = tm.optLong("gen")
                timers.postDelayed({
                    apply(
                        Native.run(
                            "kb.timer",
                            JSONObject().put("name", name).put("gen", gen).put("t", SystemClock.uptimeMillis()),
                        ),
                    )
                }, tm.optLong("ms"))
            }
        }
        val kb = keyboard
        if (kb != null) {
            if (out.has("haptic")) kb.haptic(out.optString("haptic"))
            if (out.has("trackpad")) kb.setTrackpad(out.optBoolean("trackpad"))
            out.optJSONObject("frame")?.let { kb.setFrame(it, out.optBoolean("layout")) }
        }
        out.optJSONObject("search")?.let { showSearch(it) }
        if (out.optBoolean("caps")) askCaps()
    }

    /** Is a capital letter due here? Android answers from the field's own rules. */
    private fun askCaps() {
        val info = currentInputEditorInfo ?: return
        val ic = currentInputConnection ?: return
        val on = ic.getCursorCapsMode(info.inputType) != 0
        apply(Native.run("kb.caps", JSONObject().put("on", on)))
    }

    private fun perform(actions: JSONArray) {
        for (i in 0 until actions.length()) {
            val a = actions.optJSONObject(i) ?: continue
            val ic = currentInputConnection
            when (a.optString("type")) {
                "commit" -> ic?.commitText(a.optString("text"), 1)
                "delete_selection" -> ic?.commitText("", 1)
                "backspace" -> sendDownUpKeyEvents(KeyEvent.KEYCODE_DEL)
                "editor" -> ic?.performEditorAction(a.optInt("action"))
                "newline" -> sendKeyChar('\n')
                "select" -> {
                    val p = a.optLong("pos").coerceIn(0L, Int.MAX_VALUE.toLong()).toInt()
                    ic?.setSelection(p, p)
                }
                "arrow" -> {
                    val code = when (a.optString("key")) {
                        "left" -> KeyEvent.KEYCODE_DPAD_LEFT
                        "right" -> KeyEvent.KEYCODE_DPAD_RIGHT
                        "up" -> KeyEvent.KEYCODE_DPAD_UP
                        else -> KeyEvent.KEYCODE_DPAD_DOWN
                    }
                    repeat(a.optInt("times").coerceIn(0, 50)) { sendDownUpKeyEvents(code) }
                }
                "show_emoji" -> showEmoji()
                "picker" -> {
                    val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
                    imm.showInputMethodPicker()
                }
            }
        }
    }

    // ---------- emoji panel ----------

    private fun showEmoji() {
        val kb = keyboard ?: return
        val ev = emojiPanel ?: return
        val prefs = Prefs(this)
        ev.hapticsEnabled = prefs.haptics
        ev.setPalette(if (prefs.isDark(this)) Palette.DARK else Palette.LIGHT)
        ev.setPadding(0, 0, 0, kb.bottomInset)
        // Same height as the keyboard, so nothing jumps when switching.
        ev.layoutParams = ev.layoutParams.apply { height = kb.height }
        ev.show(if (privateField) emptyList() else prefs.recentEmojis)
        ev.visibility = View.VISIBLE
        kb.visibility = View.INVISIBLE
        if (debug) Log.i("OBTEST", "emoji shown")
    }

    private fun hideEmoji() {
        emojiPanel?.let {
            it.reset()
            it.visibility = View.GONE
        }
        keyboard?.visibility = View.VISIBLE
    }

    override fun onEmoji(emoji: String) {
        currentInputConnection?.commitText(emoji, 1)
        if (privateField) return
        val prefs = Prefs(this)
        val list = Native.run(
            "emoji.pick",
            JSONObject().put("recent", JSONArray(prefs.recentEmojis)).put("emoji", emoji).put("private", false),
        )?.optJSONArray("recent") ?: return
        prefs.recentEmojis = (0 until list.length()).map { list.optString(it) }
    }

    override fun onEmojiDelete() = apply(Native.run("kb.press", JSONObject().put("kind", "delete")))

    override fun onEmojiSearch() {
        apply(Native.run("kb.search", JSONObject().put("on", true)))
    }

    // ---------- emoji search ----------

    /** While the search is open the letters fill the search box (decided in Rust). */
    private fun showSearch(s: JSONObject) {
        val sb = searchBar ?: return
        if (!s.optBoolean("active")) {
            sb.visibility = View.GONE
            return
        }
        if (sb.visibility != View.VISIBLE) {
            val prefs = Prefs(this)
            sb.hapticsEnabled = prefs.haptics
            sb.setPalette(if (prefs.isDark(this)) Palette.DARK else Palette.LIGHT)
            sb.open(if (privateField) emptyList() else EmojiData.drawable(prefs.recentEmojis))
            hideEmoji()
            sb.visibility = View.VISIBLE
            if (debug) Log.i("OBTEST", "search shown")
        }
        val arr = s.optJSONArray("results")
        val found = if (arr == null) emptyList() else (0 until arr.length()).map { arr.optString(it) }
        val query = s.optString("query")
        sb.update(query, EmojiData.drawable(found))
        if (debug) Log.i("OBTEST", "search ${JSONObject.quote(query)} ${found.size}")
    }

    override fun onSearchPick(emoji: String) = onEmoji(emoji)

    override fun onSearchClose() {
        apply(Native.run("kb.search", JSONObject().put("on", false)))
        showEmoji()
    }

    override fun onEmojiBack() {
        hideEmoji()
        apply(Native.run("kb.press", JSONObject().put("kind", "letters")))
    }
}
