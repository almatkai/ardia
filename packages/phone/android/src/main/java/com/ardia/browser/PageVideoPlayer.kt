package com.ardia.browser

import android.content.res.AssetManager

object PageVideoPlayer {
    const val ASSET = "ardia-browser/video-player.js"

    @Volatile
    private var loaded: String? = null

    fun load(assets: AssetManager): String? =
        loaded ?: runCatching { assets.open(ASSET).bufferedReader().use { it.readText() } }.getOrNull()?.also { loaded = it }
}
