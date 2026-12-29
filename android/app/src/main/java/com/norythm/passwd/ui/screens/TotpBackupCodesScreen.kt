package com.norythm.passwd.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.norythm.passwd.R
import com.norythm.passwd.VaultRepository
import com.norythm.passwd.ui.icons.NorythmIcons
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileTotpEntry

private enum class TwoFactorMode { LIVE_2FA, BACKUP_CODES }

@Composable
fun TotpBackupCodesScreen(
    snackbarHostState: SnackbarHostState,
    onToast: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var mode by remember { mutableStateOf(TwoFactorMode.LIVE_2FA) }
    var totps by remember { mutableStateOf<List<MobileTotpEntry>>(emptyList()) }
    var backupGroups by remember { mutableStateOf<List<Pair<String, List<String>>>>(emptyList()) }

    val copiedStr = stringResource(R.string.copied_sensitive)
    val codeUsedStr = stringResource(R.string.code_used)
    val codeRestoredStr = stringResource(R.string.code_restored)
    val undoStr = stringResource(R.string.undo)

    fun refreshBackupGroups() {
        scope.launch {
            runCatching {
                val accounts = VaultRepository.listAccounts()
                accounts.mapNotNull { a ->
                    val codes = VaultRepository.getBackupCodes(a.platform)
                    if (codes.isEmpty()) null else a.platform to codes
                }
            }.onSuccess { backupGroups = it }
        }
    }

    LaunchedEffect(mode) {
        if (mode == TwoFactorMode.LIVE_2FA) {
            while (true) {
                runCatching { VaultRepository.listLiveTotps() }.onSuccess { totps = it }
                delay(1_000L)
            }
        } else {
            refreshBackupGroups()
        }
    }

    val txtPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val name = resolveDisplayName(context, uri) ?: "backup_codes.txt"
                val content = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                    ?: error("Read failed")
                val extracted = VaultRepository.parseBackupCodesFile(name, content)
                val target = extracted.matchedAccount ?: extracted.detectedService ?: name.substringBeforeLast('.')
                if (extracted.codes.isEmpty()) error("No backup codes found")
                VaultRepository.addBackupCodes(target, extracted.codes)
                target to extracted.codes.size
            }.onSuccess { (target, count) ->
                onToast("$target: +$count codes")
                refreshBackupGroups()
            }.onFailure { onToast(it.message ?: "Import failed") }
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 16.dp, vertical = 8.dp),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                FilterChip(
                    selected = mode == TwoFactorMode.LIVE_2FA,
                    onClick = { mode = TwoFactorMode.LIVE_2FA },
                    label = { Text(stringResource(R.string.live_2fa)) },
                )
                FilterChip(
                    selected = mode == TwoFactorMode.BACKUP_CODES,
                    onClick = { mode = TwoFactorMode.BACKUP_CODES },
                    label = { Text(stringResource(R.string.backup_codes)) },
                )
            }
            if (mode == TwoFactorMode.BACKUP_CODES) {
                OutlinedButton(onClick = { txtPicker.launch(arrayOf("text/*", "*/*")) }) {
                    Text(stringResource(R.string.import_txt))
                }
            }
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        when (mode) {
            TwoFactorMode.LIVE_2FA -> {
                if (totps.isEmpty()) {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = stringResource(R.string.no_2fa),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        items(totps, key = { it.platform }) { entry ->
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(entry.platform, fontWeight = FontWeight.SemiBold)
                                        if (entry.email.isNotBlank()) {
                                            Text(
                                                text = entry.email,
                                                style = MaterialTheme.typography.bodySmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            )
                                        }
                                    }
                                    Row(
                                        verticalAlignment = Alignment.CenterVertically,
                                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                                    ) {
                                        Text(
                                            text = entry.code.chunked(3).joinToString(" "),
                                            fontFamily = FontFamily.Monospace,
                                            style = MaterialTheme.typography.titleLarge,
                                            fontWeight = FontWeight.Bold,
                                            color = MaterialTheme.colorScheme.primary,
                                        )
                                        Text(
                                            text = "${entry.remainingSecs}s",
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                        IconButton(onClick = {
                                            if (VaultRepository.copySensitive("2FA", entry.code)) onToast(copiedStr)
                                        }) {
                                            Icon(
                                                imageVector = NorythmIcons.Copy,
                                                contentDescription = stringResource(R.string.copy),
                                                modifier = Modifier.size(18.dp),
                                            )
                                        }
                                    }
                                }
                                val progress = if (entry.period > 0uL) {
                                    (entry.remainingSecs.toFloat() / entry.period.toFloat()).coerceIn(0f, 1f)
                                } else 0f
                                LinearProgressIndicator(
                                    progress = { progress },
                                    modifier = Modifier
                                        .fillMaxWidth()
                                        .height(2.dp),
                                )
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
                        }
                    }
                }
            }

            TwoFactorMode.BACKUP_CODES -> {
                if (backupGroups.isEmpty()) {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = stringResource(R.string.no_backup_codes),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        items(backupGroups, key = { it.first }) { (platform, codes) ->
                            Column(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 10.dp),
                                verticalArrangement = Arrangement.spacedBy(6.dp),
                            ) {
                                Text(
                                    text = "$platform (${codes.size})",
                                    style = MaterialTheme.typography.titleSmall,
                                    fontWeight = FontWeight.SemiBold,
                                )
                                codes.forEachIndexed { idx, code ->
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Text(
                                            text = code,
                                            fontFamily = FontFamily.Monospace,
                                            modifier = Modifier.weight(1f),
                                        )
                                        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                            TextButton(onClick = {
                                                if (VaultRepository.copySensitive("Backup code", code)) onToast(copiedStr)
                                            }) { Text(stringResource(R.string.copy)) }

                                            Button(onClick = {
                                                if (!VaultRepository.copySensitive("Backup code", code)) {
                                                    onToast("Clipboard copy failed")
                                                    return@Button
                                                }
                                                scope.launch {
                                                    runCatching { VaultRepository.useBackupCode(platform, idx.toUInt()) }
                                                        .onSuccess { used ->
                                                            refreshBackupGroups()
                                                            val res = snackbarHostState.showSnackbar(
                                                                message = codeUsedStr,
                                                                actionLabel = undoStr,
                                                                duration = SnackbarDuration.Long,
                                                            )
                                                            if (res == SnackbarResult.ActionPerformed) {
                                                                VaultRepository.addBackupCodes(platform, listOf(used))
                                                                refreshBackupGroups()
                                                                onToast(codeRestoredStr)
                                                            }
                                                        }
                                                        .onFailure { onToast(it.message ?: "Failed") }
                                                }
                                            }) { Text(stringResource(R.string.copy_and_use)) }
                                        }
                                    }
                                }
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
                        }
                    }
                }
            }
        }
    }
}
