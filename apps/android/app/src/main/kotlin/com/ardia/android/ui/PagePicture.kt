package com.ardia.android.ui

import androidx.compose.foundation.Image
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.ScaleFactor
import com.ardia.android.browse.Browser
import com.ardia.android.browse.parseTone
import com.ardia.mobile.Tab
import kotlin.math.max

internal object PageScale : ContentScale {
    private const val NEARLY_FULL = 0.8f

    override fun computeScaleFactor(srcSize: Size, dstSize: Size): ScaleFactor {
        val across = dstSize.width / srcSize.width
        val down = dstSize.height / srcSize.height
        val scale = if (srcSize.height * across >= dstSize.height * NEARLY_FULL) across else max(across, down)
        return ScaleFactor(scale, scale)
    }
}

@Composable
internal fun PagePicture(picture: ImageBitmap, modifier: Modifier = Modifier) {
    Image(bitmap = picture, contentDescription = null, contentScale = PageScale, alignment = Alignment.TopCenter, modifier = modifier)
}

@Composable
internal fun pageFloor(browser: Browser, tab: Tab): Color? {
    val live = browser.pageOf(tab.id)?.state?.collectAsState()?.value
    return live?.trayBackground()?.let { Color(it) } ?: parseTone(tab.themeColor)?.let { Color(it) }
}
