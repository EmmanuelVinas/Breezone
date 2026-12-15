package com.breezone.app.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.size
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.breezone.app.data.Hub
import com.breezone.app.data.ServerState
import com.breezone.app.data.User
import com.breezone.app.resources.account_sign_out
import com.breezone.app.resources.account_sign_out_title
import com.breezone.app.resources.account_sign_out_text
import com.breezone.app.resources.*
import com.breezone.app.ui.icons.FzIcons
import com.breezone.app.ui.theme.Fz
import kotlinx.coroutines.launch
import org.jetbrains.compose.resources.getString
import org.jetbrains.compose.resources.stringResource

private const val MIN_PASSWORD = 8

/** The account used on a server: its password, and those of the other users for an administrator. */
@Composable
internal fun AccountCard(hub: Hub, server: ServerState, showServer: Boolean) {
    val api = hub.api(server.account.id) ?: return
    val me = server.user
    val scope = rememberCoroutineScope()
    var changing by remember { mutableStateOf(false) }
    var signingOut by remember { mutableStateOf(false) }
    var resetting by remember { mutableStateOf<User?>(null) }
    var users by remember { mutableStateOf<List<User>>(emptyList()) }
    LaunchedEffect(server.account.id, me?.isAdmin) {
        // The admin's own password goes through the other form: a reset would sign this phone out too.
        if (me?.isAdmin == true) users = runCatching { api.users() }.getOrDefault(emptyList()).filter { it.id != me.id }.sortedBy { it.username.lowercase() }
    }

    SectionCard {
        SectionTitle(
            if (showServer) stringResource(Res.string.account_title_server, server.account.label) else stringResource(Res.string.account_title),
            FzIcons.User,
        )
        Muted(stringResource(Res.string.account_signed_in_as, server.account.username))
        OutlinedButton(onClick = { changing = true }, shape = Fz.shapes.button) {
            Icon(FzIcons.KeyRound, null, Modifier.size(16.dp))
            Spacer(Modifier.size(6.dp))
            Text(stringResource(Res.string.account_change_password))
        }
        OutlinedButton(onClick = { signingOut = true }, shape = Fz.shapes.button) {
            Icon(FzIcons.LogOut, null, Modifier.size(16.dp), tint = MaterialTheme.colorScheme.error)
            Spacer(Modifier.size(6.dp))
            Text(stringResource(Res.string.account_sign_out), color = MaterialTheme.colorScheme.error)
        }
        if (users.isNotEmpty()) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outlineVariant)
            Text(stringResource(Res.string.account_users_title), style = MaterialTheme.typography.titleSmall)
            Caption(stringResource(Res.string.account_users_hint))
            users.forEach { u ->
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Column(Modifier.weight(1f)) {
                        Text(u.username, fontSize = 14.sp)
                        Caption(stringResource(if (u.isAdmin) Res.string.account_role_admin else Res.string.account_role_user))
                    }
                    TextButton(onClick = { resetting = u }) { Text(stringResource(Res.string.account_set_password)) }
                }
            }
        }
    }

    if (signingOut) {
        ConfirmDialog(
            title = stringResource(Res.string.account_sign_out_title, server.account.label),
            text = stringResource(Res.string.account_sign_out_text),
            confirm = stringResource(Res.string.account_sign_out),
            onConfirm = {
                signingOut = false
                hub.signOut(server.account.id)
            },
            onDismiss = { signingOut = false },
        )
    }

    if (changing) {
        PasswordDialog(
            title = stringResource(Res.string.account_change_password),
            text = stringResource(Res.string.account_change_password_text),
            askCurrent = true,
            onDismiss = { changing = false },
            onSave = { current, new ->
                api.changePassword(current, new)
                changing = false
                scope.launch { hub.notify(getString(Res.string.account_password_changed)) }
            },
        )
    }
    resetting?.let { u ->
        PasswordDialog(
            title = stringResource(Res.string.account_set_password_title, u.username),
            text = stringResource(Res.string.account_set_password_text),
            askCurrent = false,
            onDismiss = { resetting = null },
            onSave = { _, new ->
                api.setUserPassword(u.id, new)
                resetting = null
                scope.launch { hub.notify(getString(Res.string.account_password_set, u.username)) }
            },
        )
    }
}

/** A new password typed twice; [onSave] throws to show the server's refusal. */
@Composable
private fun PasswordDialog(
    title: String,
    text: String,
    askCurrent: Boolean,
    onDismiss: () -> Unit,
    onSave: suspend (current: String, new: String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var current by remember { mutableStateOf("") }
    var new by remember { mutableStateOf("") }
    var confirm by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var error by remember { mutableStateOf<String?>(null) }
    val tooShort = new.isNotEmpty() && new.length < MIN_PASSWORD
    val mismatch = confirm.isNotEmpty() && confirm != new
    AlertDialog(
        onDismissRequest = { if (!busy) onDismiss() },
        title = { Text(title) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(text, fontSize = 13.sp)
                if (askCurrent) PasswordField(current, { current = it }, stringResource(Res.string.account_current_password), imeAction = ImeAction.Next)
                PasswordField(new, { new = it }, stringResource(Res.string.account_new_password), imeAction = ImeAction.Next)
                PasswordField(confirm, { confirm = it }, stringResource(Res.string.account_confirm_password))
                when {
                    tooShort -> Caption(stringResource(Res.string.account_password_too_short, MIN_PASSWORD), color = Fz.colors.warning)
                    mismatch -> Caption(stringResource(Res.string.account_password_mismatch), color = Fz.colors.warning)
                }
                error?.let { Text(it, color = MaterialTheme.colorScheme.error, fontSize = 13.sp) }
            }
        },
        confirmButton = {
            TextButton(
                enabled = !busy && (!askCurrent || current.isNotEmpty()) && new.length >= MIN_PASSWORD && confirm == new,
                onClick = {
                    busy = true
                    error = null
                    scope.launch {
                        runCatching { onSave(current, new) }.onFailure { error = it.message }
                        busy = false
                    }
                },
            ) { Text(stringResource(Res.string.common_save)) }
        },
        dismissButton = { TextButton(onClick = onDismiss, enabled = !busy) { Text(stringResource(Res.string.common_cancel)) } },
    )
}
