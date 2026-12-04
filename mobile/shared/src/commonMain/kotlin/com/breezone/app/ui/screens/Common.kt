package com.breezone.app.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.pullToRefresh
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.resources.Res
import com.breezone.app.resources.add_server_show_password
import com.breezone.app.resources.common_back
import com.breezone.app.resources.common_cancel
import com.breezone.app.resources.mode_confirm
import com.breezone.app.resources.mode_confirm_text
import com.breezone.app.resources.mode_confirm_title
import com.breezone.app.data.Mode
import com.breezone.app.ui.label
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.stringResource
import androidx.compose.foundation.text.input.TextObfuscationMode
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.foundation.text.input.setTextAndPlaceCursorAtEnd
import androidx.compose.material3.OutlinedSecureTextField
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.snapshotFlow

@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FzTopBar(title: String, subtitle: String? = null, onBack: (() -> Unit)? = null, actions: @Composable () -> Unit = {}) {
    TopAppBar(
        title = {
            Column {
                Text(title, style = MaterialTheme.typography.titleLarge, maxLines = 1, overflow = TextOverflow.Ellipsis)
                if (subtitle != null) Text(subtitle, style = MaterialTheme.typography.bodySmall, color = Fz.colors.muted, maxLines = 1)
            }
        },
        navigationIcon = {
            if (onBack != null) IconButton(onClick = onBack) { Icon(FzIcons.ChevronLeft, stringResource(Res.string.common_back)) }
        },
        actions = { actions() },
        colors = TopAppBarDefaults.topAppBarColors(containerColor = MaterialTheme.colorScheme.background),
    )
}

/** True for the two half cards of a row on the home: each takes the height of the taller one. */
val LocalCardFillsHeight = staticCompositionLocalOf { false }

/** The height of a card in a row of two half cards (see [LocalCardFillsHeight]). */
@Composable
fun Modifier.cardHeight(): Modifier = if (LocalCardFillsHeight.current) fillMaxHeight() else this

@Composable
fun SectionCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier
            .fillMaxWidth()
            .cardHeight()
            .clip(RoundedCornerShape(24.dp))
            .background(Fz.colors.card)
            .padding(18.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        content = content,
    )
}

@Composable
fun SectionTitle(text: String, icon: ImageVector? = null) {
    Row(verticalAlignment = Alignment.CenterVertically) {
        if (icon != null) {
            Icon(icon, null, Modifier.size(18.dp), tint = MaterialTheme.colorScheme.primary)
            Spacer(Modifier.size(8.dp))
        }
        Text(text, style = MaterialTheme.typography.titleMedium)
    }
}

@Composable
fun Muted(text: String, modifier: Modifier = Modifier) {
    Text(text, modifier = modifier, style = MaterialTheme.typography.bodyMedium, color = Fz.colors.muted)
}

/** Small secondary line under a title (12 sp, muted unless told otherwise). */
@Composable
fun Caption(text: String, modifier: Modifier = Modifier, color: Color = Fz.colors.muted, maxLines: Int = Int.MAX_VALUE) {
    Text(text, modifier = modifier, fontSize = 12.sp, color = color, maxLines = maxLines)
}

@Composable
fun IconTextButton(icon: ImageVector, text: String, onClick: () -> Unit, color: Color = Color.Unspecified) {
    TextButton(onClick = onClick) {
        Icon(icon, null, Modifier.size(16.dp), tint = if (color == Color.Unspecified) LocalContentColor.current else color)
        Spacer(Modifier.size(4.dp))
        Text(text, color = color)
    }
}

@Composable
fun ConfirmDialog(title: String, confirm: String, onConfirm: () -> Unit, onDismiss: () -> Unit, text: String? = null) {
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(title) },
        text = text?.let { { Text(it) } },
        confirmButton = { TextButton(onClick = onConfirm) { Text(confirm) } },
        dismissButton = { TextButton(onClick = onDismiss) { Text(stringResource(Res.string.common_cancel)) } },
    )
}

/** A mode applies to a whole system: an accidental tap must not switch it from heating to cooling. */
@Composable
fun ModeConfirmation(mode: Mode, onConfirm: () -> Unit, onDismiss: () -> Unit) {
    ConfirmDialog(
        title = stringResource(Res.string.mode_confirm_title, mode.label().lowercase()),
        confirm = stringResource(Res.string.mode_confirm),
        text = stringResource(Res.string.mode_confirm_text),
        onConfirm = {
            onDismiss()
            onConfirm()
        },
        onDismiss = onDismiss,
    )
}

@Composable
fun PasswordField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    imeAction: ImeAction = ImeAction.Done,
) {
    var visible by remember { mutableStateOf(false) }
    val state = rememberTextFieldState(value)
    LaunchedEffect(value) { if (state.text.toString() != value) state.setTextAndPlaceCursorAtEnd(value) }
    LaunchedEffect(state) { snapshotFlow { state.text.toString() }.collect { if (it != value) onValueChange(it) } }
    OutlinedSecureTextField(
        state = state,
        label = { Text(label) },
        textObfuscationMode = if (visible) TextObfuscationMode.Visible else TextObfuscationMode.RevealLastTyped,
        trailingIcon = {
            IconButton(onClick = { visible = !visible }) {
                Icon(if (visible) FzIcons.EyeOff else FzIcons.Eye, stringResource(Res.string.add_server_show_password))
            }
        },
        keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password, imeAction = imeAction),
        modifier = modifier.fillMaxWidth(),
        shape = Fz.shapes.field,
    )
}

/** Colors of the bottom navigation items: the selected label stays readable on the dark bar. */
@Composable
fun fzNavigationColors() = NavigationBarItemDefaults.colors(
    indicatorColor = MaterialTheme.colorScheme.primary.copy(alpha = 0.18f),
    selectedIconColor = MaterialTheme.colorScheme.primary,
    selectedTextColor = MaterialTheme.colorScheme.primary,
    unselectedIconColor = Fz.colors.muted,
    unselectedTextColor = Fz.colors.muted,
)

@OptIn(ExperimentalMaterial3ExpressiveApi::class)
@Composable
fun LoadingWave(modifier: Modifier = Modifier) {
    CircularWavyProgressIndicator(modifier)
}

/**
 * Pulling the content down reads it again ([onRefresh]); [top] puts the indicator below a bar the
 * content scrolls under.
 */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun FzPullRefresh(
    onRefresh: suspend () -> Unit,
    modifier: Modifier = Modifier,
    top: Dp = 0.dp,
    enabled: Boolean = true,
    content: @Composable BoxScope.() -> Unit,
) {
    val state = rememberPullToRefreshState()
    val scope = rememberCoroutineScope()
    var refreshing by remember { mutableStateOf(false) }
    Box(
        modifier.pullToRefresh(isRefreshing = refreshing, state = state, enabled = enabled) {
            refreshing = true
            scope.launch {
                try {
                    onRefresh()
                } finally {
                    refreshing = false
                }
            }
        },
    ) {
        content()
        PullToRefreshDefaults.Indicator(state = state, isRefreshing = refreshing, modifier = Modifier.align(Alignment.TopCenter).padding(top = top))
    }
}
