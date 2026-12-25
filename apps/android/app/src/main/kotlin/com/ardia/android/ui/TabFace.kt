package com.ardia.android.ui

import com.ardia.android.theme.GlassInk
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.compositeOver
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.MaterialType
import com.ardia.mobile.Tab

@Composable
fun TabFace(tab: Tab, title: String, tone: Color?) {
    val base = tone?.compositeOver(Color.White) ?: MaterialTheme.colorScheme.surface
    val ink = GlassInk.ink(base.luminance() < 0.4f)
    Box(
        Modifier
            .fillMaxSize()
            .background(Brush.verticalGradient(listOf(base, lerp(base, ink, 0.12f)))),
        contentAlignment = Alignment.Center,
    ) {
        Column(horizontalAlignment = Alignment.CenterHorizontally, verticalArrangement = Arrangement.spacedBy(12.dp), modifier = Modifier.padding(16.dp)) {
            TabMark(tab, 64.dp, 36.dp)
            Text(title, style = MaterialType.titleSmall, color = ink, maxLines = 3, overflow = TextOverflow.Ellipsis, textAlign = TextAlign.Center)
            Text(shownHost(tab.url), style = MaterialType.bodySmall, color = ink.copy(alpha = 0.72f), maxLines = 1)
        }
    }
}
