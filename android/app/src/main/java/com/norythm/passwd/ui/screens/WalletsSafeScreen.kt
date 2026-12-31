package com.norythm.passwd.ui.screens

import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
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
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileSafeFileMeta
import uniffi.masterpasswd_mobile.MobileWallet
import uniffi.masterpasswd_mobile.MobileWalletField
import java.io.File

private enum class MoreTabMode { WALLETS, SAFE }

@Composable
fun WalletsSafeScreen(onToast: (String) -> Unit) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var mode by remember { mutableStateOf(MoreTabMode.WALLETS) }
    var wallets by remember { mutableStateOf<List<MobileWallet>>(emptyList()) }
    var safeFiles by remember { mutableStateOf<List<MobileSafeFileMeta>>(emptyList()) }
    var revealedKeys by remember { mutableStateOf<Set<String>>(emptySet()) }
    var showAddWallet by remember { mutableStateOf(false) }
    var exportPendingId by remember { mutableStateOf<String?>(null) }

    val copiedStr = stringResource(R.string.copied_sensitive)

    fun reloadWallets() {
        scope.launch {
            runCatching { VaultRepository.listWallets() }
                .onSuccess { wallets = it }
                .onFailure { onToast(it.message ?: "Load failed") }
        }
    }

    fun reloadSafeFiles() {
        scope.launch {
            runCatching { VaultRepository.listSafeFiles() }
                .onSuccess { safeFiles = it }
                .onFailure { onToast(it.message ?: "Load failed") }
        }
    }

    LaunchedEffect(mode) {
        if (mode == MoreTabMode.WALLETS) reloadWallets() else reloadSafeFiles()
    }

    val safeAddPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val displayName = resolveDisplayName(context, uri) ?: "file.bin"
                val tmp = File(context.cacheDir, displayName)
                context.contentResolver.openInputStream(uri)?.use { input ->
                    tmp.outputStream().use { out -> input.copyTo(out) }
                } ?: error("Unable to open file")
                try {
                    VaultRepository.addSafeFile(tmp.absolutePath, "")
                } finally {
                    tmp.delete()
                }
            }.onSuccess {
                onToast("${it.originalName} encrypted")
                reloadSafeFiles()
            }.onFailure { onToast(it.message ?: "Encrypt failed") }
        }
    }

    val safeExportPicker = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("*/*")) { uri: Uri? ->
        val id = exportPendingId
        exportPendingId = null
        if (uri == null || id == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val tmpOut = File(context.cacheDir, "safe_export_$id")
                VaultRepository.exportSafeFile(id, tmpOut.absolutePath)
                try {
                    context.contentResolver.openOutputStream(uri)?.use { out ->
                        tmpOut.inputStream().use { inp -> inp.copyTo(out) }
                    } ?: error("Unable to write destination")
                } finally {
                    tmpOut.delete()
                }
            }.onSuccess { onToast("Exported") }
                .onFailure { onToast(it.message ?: "Export failed") }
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
                    selected = mode == MoreTabMode.WALLETS,
                    onClick = { mode = MoreTabMode.WALLETS },
                    label = { Text(stringResource(R.string.wallets)) },
                )
                FilterChip(
                    selected = mode == MoreTabMode.SAFE,
                    onClick = { mode = MoreTabMode.SAFE },
                    label = { Text(stringResource(R.string.digital_safe)) },
                )
            }
            if (mode == MoreTabMode.WALLETS) {
                Button(onClick = { showAddWallet = true }) {
                    Text(stringResource(R.string.new_wallet))
                }
            } else {
                Button(onClick = { safeAddPicker.launch(arrayOf("*/*")) }) {
                    Text(stringResource(R.string.add_file))
                }
            }
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        when (mode) {
            MoreTabMode.WALLETS -> {
                if (wallets.isEmpty()) {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = stringResource(R.string.no_wallets),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        items(wallets, key = { it.id }) { wallet ->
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
                                    Column {
                                        Text(wallet.name, fontWeight = FontWeight.SemiBold)
                                        Text(
                                            text = wallet.walletType,
                                            style = MaterialTheme.typography.labelSmall,
                                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        )
                                    }
                                    IconButton(onClick = {
                                        scope.launch {
                                            runCatching { VaultRepository.deleteWallet(wallet.id) }
                                                .onSuccess { reloadWallets() }
                                                .onFailure { onToast(it.message ?: "Delete failed") }
                                        }
                                    }) {
                                        Icon(
                                            imageVector = NorythmIcons.Trash,
                                            contentDescription = stringResource(R.string.delete),
                                            tint = MaterialTheme.colorScheme.error,
                                            modifier = Modifier.size(18.dp),
                                        )
                                    }
                                }
                                wallet.fields.forEachIndexed { idx, field ->
                                    val key = "${wallet.id}:$idx"
                                    val revealed = !field.isSecret || key in revealedKeys
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Text(
                                                text = field.name,
                                                style = MaterialTheme.typography.labelSmall,
                                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                            )
                                            Text(
                                                text = if (revealed) field.value else "••••••••",
                                                fontFamily = FontFamily.Monospace,
                                                style = MaterialTheme.typography.bodyMedium,
                                            )
                                        }
                                        Row {
                                            if (field.isSecret) {
                                                TextButton(onClick = {
                                                    revealedKeys = if (key in revealedKeys) {
                                                        revealedKeys - key
                                                    } else {
                                                        revealedKeys + key
                                                    }
                                                }) {
                                                    Text(stringResource(if (revealed) R.string.hide else R.string.show))
                                                }
                                            }
                                            IconButton(onClick = {
                                                if (VaultRepository.copySensitive(field.name, field.value)) {
                                                    onToast(copiedStr)
                                                }
                                            }) {
                                                Icon(
                                                    imageVector = NorythmIcons.Copy,
                                                    contentDescription = stringResource(R.string.copy),
                                                    modifier = Modifier.size(16.dp),
                                                )
                                            }
                                        }
                                    }
                                }
                            }
                            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
                        }
                    }
                }
            }

            MoreTabMode.SAFE -> {
                if (safeFiles.isEmpty()) {
                    Column(
                        modifier = Modifier
                            .fillMaxSize()
                            .padding(32.dp),
                        horizontalAlignment = Alignment.CenterHorizontally,
                        verticalArrangement = Arrangement.Center,
                    ) {
                        Text(
                            text = stringResource(R.string.no_safe_files),
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                } else {
                    LazyColumn(modifier = Modifier.fillMaxSize()) {
                        items(safeFiles, key = { it.id }) { file ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(horizontal = 16.dp, vertical = 12.dp),
                                horizontalArrangement = Arrangement.SpaceBetween,
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Column(modifier = Modifier.weight(1f)) {
                                    Text(file.originalName, fontWeight = FontWeight.Medium)
                                    Text(
                                        text = "${file.sizeBytes} B · ${file.sha256.take(12)}",
                                        fontFamily = FontFamily.Monospace,
                                        style = MaterialTheme.typography.bodySmall,
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    )
                                }
                                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                                    OutlinedButton(onClick = {
                                        exportPendingId = file.id
                                        safeExportPicker.launch(file.originalName)
                                    }) {
                                        Text(stringResource(R.string.export_file))
                                    }
                                    IconButton(onClick = {
                                        scope.launch {
                                            runCatching { VaultRepository.deleteSafeFile(file.id) }
                                                .onSuccess { reloadSafeFiles() }
                                                .onFailure { onToast(it.message ?: "Delete failed") }
                                        }
                                    }) {
                                        Icon(
                                            imageVector = NorythmIcons.Trash,
                                            contentDescription = stringResource(R.string.delete),
                                            tint = MaterialTheme.colorScheme.error,
                                            modifier = Modifier.size(18.dp),
                                        )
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

    if (showAddWallet) {
        AddWalletDialog(
            onDismiss = { showAddWallet = false },
            onSave = { wallet ->
                scope.launch {
                    runCatching { VaultRepository.upsertWallet(wallet) }
                        .onSuccess {
                            showAddWallet = false
                            reloadWallets()
                        }
                        .onFailure { onToast(it.message ?: "Save failed") }
                }
            },
        )
    }
}

@Composable
private fun AddWalletDialog(
    onDismiss: () -> Unit,
    onSave: (MobileWallet) -> Unit,
) {
    var name by remember { mutableStateOf("") }
    var walletType by remember { mutableStateOf("CREDIT_CARD") }
    val fields = remember {
        mutableStateListOf(
            MobileWalletField("Number", "", true),
            MobileWalletField("CVV / Secret", "", true),
        )
    }
    var newFieldName by remember { mutableStateOf("") }
    var newFieldValue by remember { mutableStateOf("") }
    var newFieldSecret by remember { mutableStateOf(true) }

    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.new_wallet)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                OutlinedTextField(
                    value = name,
                    onValueChange = { name = it },
                    label = { Text(stringResource(R.string.wallet_name)) },
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    listOf("CREDIT_CARD", "BANK_ACCOUNT", "CRYPTO").forEach { t ->
                        FilterChip(
                            selected = walletType == t,
                            onClick = { walletType = t },
                            label = { Text(t.replace("_", " "), maxLines = 1) },
                        )
                    }
                }
                fields.forEachIndexed { idx, field ->
                    OutlinedTextField(
                        value = field.value,
                        onValueChange = { v -> fields[idx] = field.copy(value = v) },
                        label = { Text(field.name) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    OutlinedTextField(
                        value = newFieldName,
                        onValueChange = { newFieldName = it },
                        placeholder = { Text("Field") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    OutlinedTextField(
                        value = newFieldValue,
                        onValueChange = { newFieldValue = it },
                        placeholder = { Text("Value") },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                }
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked = newFieldSecret, onCheckedChange = { newFieldSecret = it })
                        Text("Secret")
                    }
                    TextButton(onClick = {
                        if (newFieldName.isNotBlank()) {
                            fields.add(MobileWalletField(newFieldName.trim(), newFieldValue, newFieldSecret))
                            newFieldName = ""
                            newFieldValue = ""
                        }
                    }) { Text(stringResource(R.string.add_field)) }
                }
            }
        },
        confirmButton = {
            Button(onClick = {
                if (name.isBlank()) return@Button
                onSave(
                    MobileWallet(
                        id = "",
                        walletType = walletType,
                        name = name.trim(),
                        color = "#5EA2FF",
                        fields = fields.filter { it.name.isNotBlank() && it.value.isNotBlank() },
                    )
                )
            }) { Text(stringResource(R.string.save)) }
        },
        dismissButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.cancel)) }
        },
    )
}
