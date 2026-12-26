package com.ardia.android.ui

import android.app.Application
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Looper
import android.view.ViewGroup
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.ui.graphics.toArgb
import com.ardia.android.theme.ArdiaRustTheme
import com.ardia.android.theme.GlassInk
import com.ardia.android.theme.ThemeChoice
import java.time.Duration
import kotlin.math.abs
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@Config(sdk = [34], application = Application::class, qualifiers = "w400dp-h800dp-xhdpi")
@GraphicsMode(GraphicsMode.Mode.NATIVE)
class AppearancePictureTest {
    private data class Picture(val page: Int, val between: Int, val field: Int, val newTab: Int)

    private val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()

    private fun drawn(content: @Composable () -> Unit): Bitmap {
        activity.setContent(content = content)
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100))
        val view = activity.findViewById<ViewGroup>(android.R.id.content).getChildAt(0)
        return Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888).also { view.draw(Canvas(it)) }
    }

    private fun Bitmap.at(x: Float, y: Float): Int = getPixel((x * DENSITY).toInt(), (y * DENSITY).toInt())

    private fun preview(choice: ThemeChoice): Picture {
        val picture = drawn { ArdiaRustTheme(choice) { AppearancePreviewCard(choice) } }
        return Picture(picture.at(WIDTH / 2, 12f), picture.at(71f, 125f), picture.at(90f, 125f), picture.at(357f, 112f))
    }

    private fun thumb(choice: ThemeChoice): Picture {
        val picture = drawn { ArdiaRustTheme(choice) { StyleThumb(choice, MaterialTheme.colorScheme, tone) } }
        return Picture(picture.at(WIDTH / 2, 3f), picture.at(26.5f, 57f), picture.at(WIDTH / 2, 57f), picture.at(WIDTH - 11f, 57f))
    }

    private fun glassOn(page: Int, tone: Color, dark: Boolean): Int = GlassInk.fill(tone, dark, panel = false).compositeOver(Color(page)).toArgb()

    private fun assertNear(message: String, expected: Int, actual: Int) {
        val away = listOf(16, 8, 0).maxOf { abs((expected shr it and 0xff) - (actual shr it and 0xff)) }
        assertTrue("$message: expected #%08x, drew #%08x".format(expected, actual), away <= 2)
    }

    private val choices = listOf("light", "dark").flatMap { scheme ->
        listOf(true, false).map { matches -> ThemeChoice("plum", false, scheme, material = false, barMatchesPage = matches) } +
            ThemeChoice("plum", false, scheme, material = true)
    }

    @Test
    fun thePreviewPiecesAreTheGlassTheBrowserDraws() {
        for (choice in choices) {
            val shown = preview(choice)
            val glass = glassOn(shown.page, tone, choice.scheme == "dark")
            assertNear("$choice address", glass, shown.field)
            assertNear("$choice new tab", glass, shown.newTab)
        }
    }

    @Test
    fun theStylePicturesPiecesAreTheGlassTheBrowserDraws() {
        for (choice in choices) {
            val shown = thumb(choice)
            val glass = glassOn(shown.page, tone, choice.scheme == "dark")
            assertNear("$choice address", glass, shown.field)
            assertNear("$choice new tab", glass, shown.newTab)
        }
    }

    @Test
    fun thePageShowsBetweenTheBarsPieces() {
        for (choice in choices) for (shown in listOf(preview(choice), thumb(choice))) {
            assertEquals("$choice", shown.page, shown.between)
            assertNotEquals("$choice", shown.page, shown.field)
        }
    }

    @Test
    fun theColorAndTheSchemeAreVisibleInThePreview() {
        val plum = ThemeChoice("plum", false, "dark", material = false)
        val shown = listOf(plum, plum.copy(color = "green"), plum.copy(scheme = "light")).map { preview(it).field }
        assertEquals("$shown", shown.size, shown.toSet().size)
    }

    private companion object {
        const val DENSITY = 2f
        const val WIDTH = 400f
        val tone = GlassInk.toneOf("plum")
    }
}
