package com.norythm.passwd.ui.screens

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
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
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import com.norythm.passwd.R
import com.norythm.passwd.UnlockFailedException
import com.norythm.passwd.VaultRepository
import com.norythm.passwd.ui.icons.NorythmIcons
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileEmailBackupInfo
import uniffi.masterpasswd_mobile.MobileEmailSyncConfig

private enum class UnlockMode { OPEN, CREATE, RESTORE_GMAIL }

@Composable
fun UnlockScreen(
    onBiometricRequest: (onSuccess: () -> Unit, onError: (String) -> Unit) -> Unit,
    canUseBiometrics: Boolean,
    onLockoutClose: () -> Unit,
    onLanguageToggle: (String) -> Unit,
) {
    val hasVault = remember { VaultRepository.vaultExists() }
    val biometricEnabled by VaultRepository.biometricEnabled.collectAsState()
    val langCode by VaultRepository.langCode.collectAsState()
    val scope = rememberCoroutineScope()

    var mode by remember { mutableStateOf(if (hasVault) UnlockMode.OPEN else UnlockMode.CREATE) }
    var password by remember { mutableStateOf("") }
    var confirmPassword by remember { mutableStateOf("") }
    var showPassword by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var errorMsg by remember { mutableStateOf<String?>(null) }

    // Restore from Gmail state
    var imapHost by remember { mutableStateOf("imap.gmail.com") }
    var imapPort by remember { mutableStateOf("993") }
    var imapMailbox by remember { mutableStateOf("NorythmPasswd") }
    var imapEmail by remember { mutableStateOf("") }
    var imapAppPassword by remember { mutableStateOf("") }
    var backupPassword by remember { mutableStateOf("") }
    var remoteBackups by remember { mutableStateOf<List<MobileEmailBackupInfo>>(emptyList()) }

    val pwRequiredStr = stringResource(R.string.password_required)
    val pwMin8Str = stringResource(R.string.password_min_8)
    val pwMismatchStr = stringResource(R.string.password_mismatch)
    val vaultExistsStr = stringResource(R.string.vault_already_exists)
    val attemptsFmt = stringResource(R.string.incorrect_password_attempts)

    LaunchedEffect(hasVault, biometricEnabled, canUseBiometrics) {
        if (hasVault && biometricEnabled && canUseBiometrics && VaultRepository.hasBiometricSecret()) {
            onBiometricRequest(
                {
                    scope.launch {
                        busy = true
                        VaultRepository.unlockWithBiometricKeystore()
                            .onFailure { errorMsg = it.message }
                        busy = false
                    }
                },
                { msg -> errorMsg = msg },
            )
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 20.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                Icon(
                    imageVector = NorythmIcons.Lock,
                    contentDescription = null,
                    tint = MaterialTheme.colorScheme.primary,
                    modifier = Modifier.size(24.dp),
                )
                Text(
                    text = stringResource(R.string.app_name),
                    style = MaterialTheme.typography.titleLarge,
                    fontWeight = FontWeight.Bold,
                )
            }

            TextButton(onClick = { onLanguageToggle(if (langCode == "ar") "en" else "ar") }) {
                Text(if (langCode == "ar") "EN" else "عربي")
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            FilterChip(
                selected = mode == UnlockMode.OPEN,
                onClick = { mode = UnlockMode.OPEN; errorMsg = null },
                label = { Text(stringResource(R.string.open_vault), maxLines = 1) },
            )
            FilterChip(
                selected = mode == UnlockMode.CREATE,
                onClick = { mode = UnlockMode.CREATE; errorMsg = null },
                label = { Text(stringResource(R.string.create_vault), maxLines = 1) },
            )
            FilterChip(
                selected = mode == UnlockMode.RESTORE_GMAIL,
                onClick = { mode = UnlockMode.RESTORE_GMAIL; errorMsg = null },
                label = { Text(stringResource(R.string.restore_gmail), maxLines = 1) },
            )
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        when (mode) {
            UnlockMode.OPEN -> {
                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it; errorMsg = null },
                    label = { Text(stringResource(R.string.master_password)) },
                    singleLine = true,
                    visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                    trailingIcon = {
                        TextButton(onClick = { showPassword = !showPassword }) {
                            Text(stringResource(if (showPassword) R.string.hide else R.string.show))
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                )

                Button(
                    onClick = {
                        if (password.isEmpty()) {
                            errorMsg = pwRequiredStr
                            return@Button
                        }
                        busy = true
                        errorMsg = null
                        val attemptPw = password
                        scope.launch {
                            val res = VaultRepository.unlockVault(attemptPw)
                            password = ""
                            busy = false
                            res.onFailure { err ->
                                if (err is UnlockFailedException) {
                                    if (err.remainingAttempts <= 0) {
                                        onLockoutClose()
                                    } else {
                                        errorMsg = attemptsFmt.format(err.remainingAttempts)
                                    }
                                } else {
                                    errorMsg = err.message
                                }
                            }
                        }
                    },
                    enabled = !busy,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    if (busy) {
                        CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
                    } else {
                        Text(stringResource(R.string.unlock))
                    }
                }

                if (hasVault && biometricEnabled && canUseBiometrics && VaultRepository.hasBiometricSecret()) {
                    OutlinedButton(
                        onClick = {
                            onBiometricRequest(
                                {
                                    scope.launch {
                                        busy = true
                                        VaultRepository.unlockWithBiometricKeystore()
                                            .onFailure { errorMsg = it.message }
                                        busy = false
                                    }
                                },
                                { msg -> errorMsg = msg },
                            )
                        },
                        enabled = !busy,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(stringResource(R.string.unlock_biometric))
                    }
                }
            }

            UnlockMode.CREATE -> {
                if (VaultRepository.vaultExists()) {
                    Text(
                        text = vaultExistsStr,
                        color = MaterialTheme.colorScheme.error,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }

                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it; errorMsg = null },
                    label = { Text(stringResource(R.string.master_password)) },
                    singleLine = true,
                    visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = confirmPassword,
                    onValueChange = { confirmPassword = it; errorMsg = null },
                    label = { Text(stringResource(R.string.confirm_password)) },
                    singleLine = true,
                    visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
                Button(
                    onClick = {
                        when {
                            VaultRepository.vaultExists() -> errorMsg = vaultExistsStr
                            password.length < 8 -> errorMsg = pwMin8Str
                            password != confirmPassword -> errorMsg = pwMismatchStr
                            else -> {
                                busy = true
                                errorMsg = null
                                val pw = password
                                scope.launch {
                                    val res = VaultRepository.createVault(pw)
                                    password = ""
                                    confirmPassword = ""
                                    busy = false
                                    res.onFailure { errorMsg = it.message }
                                }
                            }
                        }
                    },
                    enabled = !busy && !VaultRepository.vaultExists(),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    if (busy) {
                        CircularProgressIndicator(modifier = Modifier.size(18.dp), strokeWidth = 2.dp)
                    } else {
                        Text(stringResource(R.string.create))
                    }
                }
            }

            UnlockMode.RESTORE_GMAIL -> {
                OutlinedTextField(
                    value = imapEmail,
                    onValueChange = { imapEmail = it },
                    label = { Text(stringResource(R.string.imap_email)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = imapAppPassword,
                    onValueChange = { imapAppPassword = it },
                    label = { Text(stringResource(R.string.imap_app_password)) },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedTextField(
                        value = imapHost,
                        onValueChange = { imapHost = it },
                        label = { Text(stringResource(R.string.imap_host)) },
                        singleLine = true,
                        modifier = Modifier.weight(2f),
                    )
                    OutlinedTextField(
                        value = imapPort,
                        onValueChange = { imapPort = it.filter(Char::isDigit) },
                        label = { Text(stringResource(R.string.imap_port)) },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                }
                OutlinedTextField(
                    value = imapMailbox,
                    onValueChange = { imapMailbox = it },
                    label = { Text(stringResource(R.string.imap_mailbox)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it },
                    label = { Text(stringResource(R.string.master_password)) },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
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

                OutlinedButton(
                    onClick = {
                        busy = true
                        errorMsg = null
                        val cfg = MobileEmailSyncConfig(
                            host = imapHost.trim().ifEmpty { "imap.gmail.com" },
                            port = (imapPort.toUShortOrNull() ?: 993.toUShort()),
                            email = imapEmail.trim(),
                            mailbox = imapMailbox.trim().ifEmpty { "NorythmPasswd" },
                        )
                        scope.launch {
                            runCatching { VaultRepository.gmailListBackups(cfg, imapAppPassword) }
                                .onSuccess { remoteBackups = it }
                                .onFailure { errorMsg = it.message }
                            busy = false
                        }
                    },
                    enabled = !busy && imapEmail.isNotBlank() && imapAppPassword.isNotBlank(),
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.refresh_list))
                }

                remoteBackups.forEach { info ->
                    HorizontalDivider(color = MaterialTheme.colorScheme.outline)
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
                                text = info.date,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                        Button(
                            onClick = {
                                if (password.length < 8) {
                                    errorMsg = pwMin8Str
                                    return@Button
                                }
                                busy = true
                                errorMsg = null
                                val cfg = MobileEmailSyncConfig(
                                    host = imapHost.trim().ifEmpty { "imap.gmail.com" },
                                    port = (imapPort.toUShortOrNull() ?: 993.toUShort()),
                                    email = imapEmail.trim(),
                                    mailbox = imapMailbox.trim().ifEmpty { "NorythmPasswd" },
                                )
                                scope.launch {
                                    VaultRepository.restoreFromGmailOnNewPhone(
                                        cfg = cfg,
                                        appPassword = imapAppPassword,
                                        uid = info.uid,
                                        backupPassword = backupPassword,
                                        newMasterPassword = password,
                                    ).onFailure { errorMsg = it.message }
                                    busy = false
                                }
                            },
                            enabled = !busy,
                        ) {
                            Text(stringResource(R.string.restore_and_merge))
                        }
                    }
                }
            }
        }

        if (!errorMsg.isNullOrBlank()) {
            Spacer(modifier = Modifier.height(4.dp))
            Text(
                text = errorMsg!!,
                color = MaterialTheme.colorScheme.error,
                style = MaterialTheme.typography.bodyMedium,
            )
        }
    }
}
