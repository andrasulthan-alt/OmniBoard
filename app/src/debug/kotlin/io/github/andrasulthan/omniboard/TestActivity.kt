package io.github.andrasulthan.omniboard

import android.app.Activity
import android.os.Bundle
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.util.Log
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.LinearLayout
import org.json.JSONObject

/**
 * Debug builds only. Four text fields that write what happens in them to logcat
 * (tag OBTEST), so scripts/device_test.py can check the keyboard on an emulator.
 */
class TestActivity : Activity() {

    private val fields = LinkedHashMap<String, EditText>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(32, 96, 32, 32)
        }
        add(root, "main", InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or
            InputType.TYPE_TEXT_FLAG_MULTI_LINE, EditorInfo.IME_ACTION_NONE)
        add(root, "pass", InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD,
            EditorInfo.IME_ACTION_DONE)
        add(root, "num", InputType.TYPE_CLASS_NUMBER, EditorInfo.IME_ACTION_DONE)
        add(root, "search", InputType.TYPE_CLASS_TEXT, EditorInfo.IME_ACTION_SEARCH)
        setContentView(root)
        root.viewTreeObserver.addOnGlobalLayoutListener { logFields() }
    }

    private fun add(root: LinearLayout, tag: String, type: Int, action: Int) {
        val e = EditText(this)
        e.hint = tag
        e.inputType = type
        e.imeOptions = action
        e.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
            override fun afterTextChanged(s: Editable?) {
                Log.i(TAG, "text $tag ${JSONObject.quote(s?.toString() ?: "")}")
            }
        })
        e.setOnEditorActionListener { _, id, _ ->
            Log.i(TAG, "action $tag $id")
            // IME_NULL is the enter key itself: let the field add the new line.
            id != EditorInfo.IME_NULL
        }
        root.addView(e, LinearLayout.LayoutParams(LinearLayout.LayoutParams.MATCH_PARENT, 160))
        fields[tag] = e
    }

    private fun logFields() {
        val loc = IntArray(2)
        for ((tag, e) in fields) {
            e.getLocationOnScreen(loc)
            Log.i(TAG, "field $tag ${loc[0] + e.width / 2} ${loc[1] + e.height / 2}")
        }
    }

    companion object {
        private const val TAG = "OBTEST"
    }
}
