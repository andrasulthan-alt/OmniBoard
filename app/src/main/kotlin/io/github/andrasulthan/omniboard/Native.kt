package io.github.andrasulthan.omniboard

import android.util.Log
import org.json.JSONObject

/**
 * Bridge to the Rust core (rust/core, built into libomniboard.so).
 *
 * Every decision the keyboard makes goes through [run]: an operation name such
 * as "kb.touch" and a JSON object of inputs. The answer is a JSON object, or null
 * when the library is missing or the operation failed, so the keyboard never
 * crashes because of the bridge.
 */
object Native {
    private const val TAG = "OmniBoard"

    val loaded: Boolean = try {
        System.loadLibrary("omniboard")
        true
    } catch (t: Throwable) {
        Log.e(TAG, "Could not load the Rust core", t)
        false
    }

    @JvmStatic
    private external fun call(op: String, args: String): String?

    @JvmStatic
    private external fun version(): String?

    /** Version of the Rust core, or null when it isn't loaded. */
    fun coreVersion(): String? = if (!loaded) null else try {
        version()
    } catch (t: Throwable) {
        null
    }

    fun run(op: String, args: JSONObject? = null): JSONObject? {
        if (!loaded) return null
        return try {
            val out = call(op, args?.toString() ?: "{}") ?: return null
            val json = JSONObject(out)
            if (json.has("error")) {
                Log.w(TAG, "$op: ${json.optString("error")}")
                null
            } else {
                json
            }
        } catch (t: Throwable) {
            Log.w(TAG, "$op failed", t)
            null
        }
    }
}
