package com.breezone.app.ui.components

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Immutable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.unit.dp
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.screens.Muted
import com.breezone.app.ui.screens.SectionCard
import com.breezone.app.ui.theme.Fz

enum class NoticeTone { Warning, Error }

/** A button of a notice. */
@Immutable
data class NoticeAction(val label: String, val onClick: () -> Unit)

/**
 * Something the user should know at the top of a page: a server to sign in to again, an update,
 * a linked server that no longer answers…
 */
@Immutable
data class Notice(
    /** Stable, for the lazy lists. */
    val key: String,
    val title: String,
    val text: String? = null,
    val tone: NoticeTone = NoticeTone.Warning,
    val icon: ImageVector = FzIcons.TriangleAlert,
    val action: NoticeAction? = null,
)

@Composable
private fun NoticeTone.color(): Color = when (this) {
    NoticeTone.Warning -> Fz.colors.warning
    NoticeTone.Error -> MaterialTheme.colorScheme.error
}

@Composable
fun NoticeCard(notice: Notice, modifier: Modifier = Modifier) {
    SectionCard(modifier) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Icon(notice.icon, null, tint = notice.tone.color(), modifier = Modifier.size(18.dp))
            Spacer(Modifier.size(8.dp))
            Text(notice.title, style = MaterialTheme.typography.titleSmall)
        }
        notice.text?.let { Muted(it) }
        notice.action?.let { a ->
            Button(onClick = a.onClick, shape = Fz.shapes.button) { Text(a.label) }
        }
    }
}

/** Several notices one under the other (one item of a lazy list). */
@Composable
fun NoticeCards(notices: List<Notice>, modifier: Modifier = Modifier) {
    if (notices.isEmpty()) return
    Column(modifier, verticalArrangement = Arrangement.spacedBy(12.dp)) {
        notices.forEach { NoticeCard(it) }
    }
}
