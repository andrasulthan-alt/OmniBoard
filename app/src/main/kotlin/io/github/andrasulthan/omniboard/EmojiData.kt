package io.github.andrasulthan.omniboard

import android.graphics.Paint

/** Emoji categories. The list itself lives in the Rust core (rust/core/src/emoji.rs). */
object EmojiData {

    class Category(val name: String, val icon: String, val all: List<String>)

    val categories: List<Category> by lazy { load() }

    private fun load(): List<Category> {
        val arr = Native.run("emoji.categories")?.optJSONArray("categories") ?: return emptyList()
        return (0 until arr.length()).mapNotNull { i ->
            val c = arr.optJSONObject(i) ?: return@mapNotNull null
            val items = c.optJSONArray("items") ?: return@mapNotNull null
            Category(
                c.optString("name"),
                c.optString("icon"),
                (0 until items.length()).map { items.optString(it) }.filter { it.isNotEmpty() },
            )
        }
    }

    private val paint = Paint()
    private val cache = HashMap<Int, List<String>>()

    /** Only the emoji this phone can draw. */
    fun drawable(list: List<String>): List<String> = list.filter { it.isNotBlank() && paint.hasGlyph(it) }

    /** Emoji of a category that this phone can actually display (older phones hide newer emoji). */
    fun supported(index: Int): List<String> = cache.getOrPut(index) {
        categories.getOrNull(index)?.all?.filter { paint.hasGlyph(it) } ?: emptyList()
    }
}
