package com.ardia.browser

import android.annotation.SuppressLint
import android.webkit.WebView
import androidx.webkit.ProfileStore
import androidx.webkit.WebStorageCompat
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature

@SuppressLint("RequiresFeature")
internal object OwnProfiles {
    private const val PREFIX = "ardia-own-"

    fun isForgotten(name: String, kept: Set<String>?): Boolean = kept != null && name.startsWith(PREFIX) && name.removePrefix(PREFIX) !in kept

    fun adopt(webView: WebView, profile: String) {
        ProfileStore.getInstance().getOrCreateProfile(PREFIX + profile)
        WebViewCompat.setProfile(webView, PREFIX + profile)
    }

    fun cookieHeader(url: String, profile: String): String? =
        runCatching { ProfileStore.getInstance().getProfile(PREFIX + profile)?.cookieManager?.getCookie(url) }.getOrNull()

    fun erase(profile: String) = eraseWebsiteData(PREFIX + profile)

    fun eraseAll() {
        runCatching { ProfileStore.getInstance().allProfileNames.filter { it.startsWith(PREFIX) }.forEach(::eraseWebsiteData) }
    }

    fun eraseWebsiteData(name: String) {
        val profile = runCatching { ProfileStore.getInstance().getProfile(name) }.getOrNull() ?: return
        runCatching { profile.cookieManager.removeAllCookies { profile.cookieManager.flush() } }
        runCatching { profile.webStorage.deleteAllData() }
        runCatching { profile.geolocationPermissions.clearAll() }
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DELETE_BROWSING_DATA)) {
            runCatching { WebStorageCompat.deleteBrowsingData(profile.webStorage) {} }
        }
    }
}
