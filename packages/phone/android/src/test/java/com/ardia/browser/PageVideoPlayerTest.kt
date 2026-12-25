package com.ardia.browser

import java.io.File
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class PageVideoPlayerTest {
    private val script = PageVideoPlayer.assemble { File("src/main/assets/ardia-browser/$it").readText() }

    @Test
    fun theStylesAndTheSitePlayerRulesAreBuiltIntoOneScript() {
        assertFalse(script.contains(PageVideoPlayer.STYLE_PLACEHOLDER))
        assertFalse(script.contains(PageVideoPlayer.SITES_PLACEHOLDER))
        assertTrue(script.contains("data-ardia-covered"))
        assertTrue(script.contains(".middle .toggle"))
        assertTrue(script.contains(PageVideoPlayer.SKIP_PLACEHOLDER))
    }
}
