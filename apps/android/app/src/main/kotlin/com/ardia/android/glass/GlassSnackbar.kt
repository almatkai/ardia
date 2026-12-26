package com.ardia.android.glass

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.ardia.android.theme.MaterialType
import com.ardia.design.Radius

@Composable
fun GlassNotices(state: SnackbarHostState, modifier: Modifier = Modifier) {
    SnackbarHost(state, modifier) { notice ->
        GlassTheme {
            Box(Modifier.fillMaxWidth().padding(horizontal = 16.dp), contentAlignment = Alignment.Center) {
                Row(
                    Modifier.widthIn(max = 480.dp).glassPanel(Radius.panel, blur = 10.dp).heightIn(min = 48.dp).padding(start = 20.dp, end = if (notice.visuals.actionLabel == null) 20.dp else 6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Text(
                        notice.visuals.message,
                        modifier = Modifier.weight(1f, fill = false).padding(vertical = 10.dp),
                        style = MaterialType.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurface,
                    )
                    notice.visuals.actionLabel?.let { label -> GlassTextButton(onClick = notice::performAction) { Text(label) } }
                }
            }
        }
    }
}
