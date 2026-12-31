package com.norythm.passwd.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.norythm.passwd.R
import com.norythm.passwd.VaultRepository
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileEmailBackupInfo
import uniffi.masterpasswd_mobile.MobileEmailSyncConfig

@Composable
fun GmailSyncScreen(onToast: (String) -> Unit) {
    val scope = rememberCoroutineScope()
    var host by remember { mutableStateOf("imap.gmail.com") }
    var port by remember { mutableStateOf("993") }
    var mailbox by remember { mutableStateOf("NorythmPasswd") }
    var email by remember { mutableStateOf("") }
    var appPassword by remember { mutableStateOf("") }
    var backupPassword by remember { mutableStateOf("") }
    var overwrite by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var backups by remember { mutableStateOf<List<MobileEmailBackupInfo>>(emptyList()) }

    val pushedMsg = stringResource(R.string.backup_pushed)

    fun buildConfig(): MobileEmailSyncConfig = MobileEmailSyncConfig(
        host = host.trim().ifEmpty { "imap.gmail.com" },
        port = port.toUShortOrNull() ?: 993.toUShort(),
        email = email.trim(),
        mailbox = mailbox.trim().ifEmpty { "NorythmPasswd" },
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = stringResource(R.string.gmail_sync_title),
            style = MaterialTheme.typography.titleMedium,
            fontWeight = FontWeight.SemiBold,
        )

        OutlinedTextField(
            value = email,
            onValueChange = { email = it },
            label = { Text(stringResource(R.string.imap_email)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = appPassword,
            onValueChange = { appPassword = it },
            label = { Text(stringResource(R.string.imap_app_password)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = host,
                onValueChange = { host = it },
                label = { Text(stringResource(R.string.imap_host)) },
                singleLine = true,
                modifier = Modifier.weight(2f),
            )
            OutlinedTextField(
                value = port,
                onValueChange = { port = it.filter(Char::isDigit) },
                label = { Text(stringResource(R.string.imap_port)) },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
        }
        OutlinedTextField(
            value = mailbox,
            onValueChange = { mailbox = it },
            label = { Text(stringResource(R.string.imap_mailbox)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = backupPassword,
            onValueChange = { backupPassword = it },
            label = { Text(stringResource(R.string.backup_password_optional)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                onClick = {
                    busy = true
                    scope.launch {
                        runCatching {
                            VaultRepository.gmailPushBackup(
                                cfg = buildConfig(),
                                appPassword = appPassword,
                                backupPassword = backupPassword.ifBlank { null },
                            )
                        }.onSuccess {
                            onToast(pushedMsg)
                            runCatching { VaultRepository.gmailListBackups(buildConfig(), appPassword) }
                                .onSuccess { backups = it }
                        }.onFailure { onToast(it.message ?: "Push failed") }
                        busy = false
                    }
                },
                enabled = !busy && email.isNotBlank() && appPassword.isNotBlank(),
                modifier = Modifier.weight(1f),
            ) {
                if (busy) {
                    CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
                } else {
                    Text(stringResource(R.string.push_backup))
                }
            }

            OutlinedButton(
                onClick = {
                    busy = true
                    scope.launch {
                        runCatching { VaultRepository.gmailListBackups(buildConfig(), appPassword) }
                            .onSuccess { backups = it }
                            .onFailure { onToast(it.message ?: "List failed") }
                        busy = false
                    }
                },
                enabled = !busy && email.isNotBlank() && appPassword.isNotBlank(),
            ) {
                Text(stringResource(R.string.refresh_list))
            }
        }

        Row(verticalAlignment = Alignment.CenterVertically) {
            Checkbox(checked = overwrite, onCheckedChange = { overwrite = it })
            Text(
                text = stringResource(R.string.overwrite_conflicts),
                style = MaterialTheme.typography.bodyMedium,
            )
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        if (backups.isEmpty()) {
            Text(
                text = stringResource(R.string.no_gmail_backups),
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                style = MaterialTheme.typography.bodyMedium,
            )
        } else {
            backups.forEach { info ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 8.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(info.filename, fontWeight = FontWeight.Medium)
                        Text(
                            text = "${info.date} · ${info.sizeBytes / 1024uL} KB",
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    OutlinedButton(
                        onClick = {
                            busy = true
                            scope.launch {
                                runCatching {
                                    VaultRepository.gmailPullAndMerge(
                                        cfg = buildConfig(),
                                        appPassword = appPassword,
                                        uid = info.uid,
                                        backupPassword = backupPassword.ifBlank { null },
                                        overwrite = overwrite,
                                    )
                                }.onSuccess { stats ->
                                    onToast("+${stats.entriesAdded} added, ${stats.entriesUpdated} updated")
                                }.onFailure { onToast(it.message ?: "Restore failed") }
                                busy = false
                            }
                        },
                        enabled = !busy,
                    ) {
                        Text(stringResource(R.string.restore_and_merge))
                    }
                }
                HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
            }
        }
    }
}
