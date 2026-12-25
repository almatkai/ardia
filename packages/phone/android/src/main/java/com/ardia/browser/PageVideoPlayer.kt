package com.ardia.browser

import android.content.res.AssetManager
import org.json.JSONObject

object PageVideoPlayer {
    const val SKIP_PLACEHOLDER = "__ARDIA_SKIP_SECONDS__"
    const val STYLE_PLACEHOLDER = "\"__ARDIA_PLAYER_CSS__\""
    const val SITES_PLACEHOLDER = "__ARDIA_SITE_PLAYERS__"

    @Volatile
    private var loaded: String? = null

    fun load(assets: AssetManager, skipSeconds: Int): String? {
        val script = loaded ?: runCatching { assemble { assets.open("ardia-browser/$it").bufferedReader().use { text -> text.readText() } } }.getOrNull()?.also { loaded = it }
        return script?.replace(SKIP_PLACEHOLDER, skipSeconds.toString())
    }

    internal fun assemble(read: (String) -> String): String = read("video-player.js")
        .replace(STYLE_PLACEHOLDER, JSONObject.quote(read("video-player.css")))
        .replace(SITES_PLACEHOLDER, read("video-site-player.js").trim())
}
