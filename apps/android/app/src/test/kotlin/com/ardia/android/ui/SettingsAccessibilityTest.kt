package com.ardia.android.ui

import androidx.compose.ui.unit.dp
import java.io.File
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class SettingsAccessibilityTest {
    private fun function(file: String, name: String): String {
        val source = File("src/main/kotlin/com/ardia/android/ui/$file.kt").readText()
        return source.substringAfter("fun $name(", "").substringBefore("\n}")
    }

    @Test
    fun searchKeepsItsLabelWhenPopulated() {
        assertTrue(function("SettingsHome", "SettingsSearch").contains("GlassSearch("))
        assertTrue(function("GlassRoom", "RowScope.GlassSearch").contains("decorationBox = fieldLabel(label)"))
    }

    @Test
    fun informationalRowsHaveNoClickAction() {
        val row = function("SettingsKit", "SettingsSegmentedRow")
        assertTrue(row.contains("if (onClick != null) Modifier.clickable("))
        assertTrue(Regex("""\bclickable\(""").findAll(row).count() == 1)
    }

    @Test
    fun onlyChoiceRowsUseRadioButtons() {
        val row = function("SettingsKit", "SettingsSegmentedRow")
        assertTrue(row.contains("actionRole: Role = Role.Button"))
        assertTrue(row.contains("role = actionRole"))
        assertFalse(Regex("""(?m)^\s*selected\s*=""").containsMatchIn(row))
        assertTrue(function("SettingsKit", "SettingsCheckRow").contains("actionRole = Role.RadioButton"))
        val toggle = function("SettingsKit", "SettingsToggleRow")
        assertTrue(toggle.contains("actionRole = Role.Switch"))
        assertTrue(toggle.contains("toggleableState = ToggleableState(on)"))
    }

    @Test
    fun controlsKeepTheirFullTouchSize() {
        assertTrue(function("SettingsKit", "SettingsSegmentedRow").contains(".heightIn(min = 56.dp)"))
        val button = Regex("""val button = (\d+)\.dp""").find(File("src/main/kotlin/com/ardia/android/ui/GlassRoom.kt").readText())
        assertTrue(checkNotNull(button).groupValues[1].toInt() >= 44)
        assertTrue(Bar.touchTarget >= 48.dp)
    }
}
