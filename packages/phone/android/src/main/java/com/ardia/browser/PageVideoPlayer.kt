package com.ardia.browser

import android.content.res.AssetManager

object PageVideoPlayer {
    const val ASSET = "ardia-browser/video-player.js"
    const val SKIP_PLACEHOLDER = "__ARDIA_SKIP_SECONDS__"

    @Volatile
    private var loaded: String? = null

    fun load(assets: AssetManager, skipSeconds: Int): String? {
        val script = loaded ?: runCatching { assets.open(ASSET).bufferedReader().use { it.readText() } }.getOrNull()?.also { loaded = it }
        return script?.replace(SKIP_PLACEHOLDER, skipSeconds.toString())
    }
}
