package com.norythm.passwd.ui.screens

import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Slider
import androidx.compose.material3.SnackbarDuration
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.SnackbarResult
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableFloatStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import com.norythm.passwd.R
import com.norythm.passwd.VaultRepository
import com.norythm.passwd.ui.icons.NorythmIcons
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileAccount
import uniffi.masterpasswd_mobile.MobileAccountInput
import uniffi.masterpasswd_mobile.MobileAccountSummary
import uniffi.masterpasswd_mobile.MobileExtractedBackupCodes
import uniffi.masterpasswd_mobile.MobileTotpCode

private sealed interface LoginsRoute {
    data object List : LoginsRoute
    data class Detail(val platform: String) : LoginsRoute
    data class Edit(val existing: MobileAccount?) : LoginsRoute
}

@Composable
fun LoginsScreen(
    snackbarHostState: SnackbarHostState,
    onToast: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var route by remember { mutableStateOf<LoginsRoute>(LoginsRoute.List) }
    var search by remember { mutableStateOf("") }
    var selectedCategory by remember { mutableStateOf<String?>(null) }
    var accounts by remember { mutableStateOf<List<MobileAccountSummary>>(emptyList()) }
    var customCategories by remember { mutableStateOf(VaultRepository.getCustomCategories()) }
    var showCategoryManager by remember { mutableStateOf(false) }
    var pendingImport by remember { mutableStateOf<MobileExtractedBackupCodes?>(null) }
    var importTarget by remember { mutableStateOf("") }

    fun reload() {
        scope.launch {
            runCatching { VaultRepository.listAccounts(search.ifBlank { null }, selectedCategory) }
                .onSuccess { accounts = it }
                .onFailure { onToast(it.message ?: "Load failed") }
        }
    }

    LaunchedEffect(search, selectedCategory, route) {
        if (route is LoginsRoute.List) reload()
    }

    val txtPicker = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val filename = resolveDisplayName(context, uri) ?: "codes.txt"
                val text = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                    ?: error("Unable to read file")
                VaultRepository.parseBackupCodesFile(filename, text)
            }.onSuccess { extracted ->
                if (extracted.codes.isEmpty()) {
                    onToast("No backup codes detected")
                } else {
                    pendingImport = extracted
                    importTarget = extracted.matchedAccount
                        ?: extracted.detectedService
                        ?: (route as? LoginsRoute.Detail)?.platform
                        ?: ""
                }
            }.onFailure { onToast(it.message ?: "Import error") }
        }
    }

    val allCategories = remember(accounts, customCategories) {
        (accounts.map { it.section.trim() }.filter { it.isNotEmpty() } + customCategories)
            .distinctBy { it.lowercase() }
            .sortedBy { it.lowercase() }
    }

    when (val r = route) {
        LoginsRoute.List -> {
            Box(modifier = Modifier.fillMaxSize()) {
                Column(modifier = Modifier.fillMaxSize()) {
                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .padding(horizontal = 16.dp, vertical = 8.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        OutlinedTextField(
                            value = search,
                            onValueChange = { search = it },
                            placeholder = { Text(stringResource(R.string.search_placeholder)) },
                            singleLine = true,
                            modifier = Modifier.weight(1f),
                        )
                        OutlinedButton(onClick = { txtPicker.launch(arrayOf("text/*", "*/*")) }) {
                            Text(stringResource(R.string.import_txt))
                        }
                    }

                    Row(
                        modifier = Modifier
                            .fillMaxWidth()
                            .horizontalScroll(rememberScrollState())
                            .padding(horizontal = 16.dp, vertical = 4.dp),
                        horizontalArrangement = Arrangement.spacedBy(6.dp),
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        FilterChip(
                            selected = selectedCategory == null,
                            onClick = { selectedCategory = null },
                            label = { Text(stringResource(R.string.all_categories)) },
                        )
                        allCategories.forEach { cat ->
                            FilterChip(
                                selected = selectedCategory.equals(cat, ignoreCase = true),
                                onClick = { selectedCategory = if (selectedCategory == cat) null else cat },
                                label = { Text(cat) },
                            )
                        }
                        TextButton(onClick = { showCategoryManager = true }) {
                            Text("+ " + stringResource(R.string.category))
                        }
                    }

                    HorizontalDivider(color = MaterialTheme.colorScheme.outline)

                    if (accounts.isEmpty()) {
                        Box(
                            modifier = Modifier
                                .fillMaxSize()
                                .padding(32.dp),
                            contentAlignment = Alignment.Center,
                        ) {
                            Text(
                                text = stringResource(R.string.no_entries),
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    } else {
                        LazyColumn(modifier = Modifier.fillMaxSize()) {
                            items(accounts, key = { it.platform }) { item ->
                                AccountFlatRow(
                                    item = item,
                                    onClick = { route = LoginsRoute.Detail(item.platform) },
                                )
                                HorizontalDivider(
                                    color = MaterialTheme.colorScheme.outline,
                                    thickness = 0.5.dp,
                                )
                            }
                        }
                    }
                }

                FloatingActionButton(
                    onClick = { route = LoginsRoute.Edit(null) },
                    containerColor = MaterialTheme.colorScheme.primary,
                    contentColor = MaterialTheme.colorScheme.onPrimary,
                    modifier = Modifier
                        .align(Alignment.BottomEnd)
                        .padding(16.dp),
                ) {
                    Icon(
                        imageVector = NorythmIcons.Plus,
                        contentDescription = stringResource(R.string.new_login),
                    )
                }
            }
        }

        is LoginsRoute.Detail -> {
            AccountDetailPane(
                platform = r.platform,
                snackbarHostState = snackbarHostState,
                onBack = { route = LoginsRoute.List },
                onEdit = { acct -> route = LoginsRoute.Edit(acct) },
                onImportTxt = { txtPicker.launch(arrayOf("text/*", "*/*")) },
                onDeleted = {
                    route = LoginsRoute.List
                    reload()
                },
                onToast = onToast,
            )
        }

        is LoginsRoute.Edit -> {
            AccountEditPane(
                existing = r.existing,
                categories = allCategories,
                onAddCategory = { newCat ->
                    VaultRepository.addCustomCategory(newCat)
                    customCategories = VaultRepository.getCustomCategories()
                },
                onCancel = {
                    route = if (r.existing != null) LoginsRoute.Detail(r.existing.platform) else LoginsRoute.List
                },
                onSaved = { savedPlatform ->
                    route = LoginsRoute.Detail(savedPlatform)
                    reload()
                },
                onToast = onToast,
            )
        }
    }

    if (showCategoryManager) {
        CategoryManagerDialog(
            categories = customCategories,
            onAdd = {
                VaultRepository.addCustomCategory(it)
                customCategories = VaultRepository.getCustomCategories()
            },
            onDelete = {
                VaultRepository.deleteCustomCategory(it)
                customCategories = VaultRepository.getCustomCategories()
                if (selectedCategory.equals(it, ignoreCase = true)) selectedCategory = null
            },
            onDismiss = { showCategoryManager = false },
        )
    }

    pendingImport?.let { extracted ->
        AlertDialog(
            onDismissRequest = { pendingImport = null },
            title = { Text("${stringResource(R.string.import_txt)} (${extracted.codes.size})") },
            text = {
                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                    extracted.detectedService?.let {
                        Text(
                            text = "${stringResource(R.string.service)}: $it",
                            style = MaterialTheme.typography.bodySmall,
                        )
                    }
                    OutlinedTextField(
                        value = importTarget,
                        onValueChange = { importTarget = it },
                        label = { Text(stringResource(R.string.service)) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Text(
                        text = extracted.codes.take(6).joinToString("  ·  "),
                        fontFamily = FontFamily.Monospace,
                        style = MaterialTheme.typography.bodySmall,
                    )
                }
            },
            confirmButton = {
                Button(
                    onClick = {
                        val target = importTarget.trim()
                        if (target.isEmpty()) return@Button
                        scope.launch {
                            runCatching { VaultRepository.addBackupCodes(target, extracted.codes) }
                                .onSuccess { total ->
                                    onToast("$target: $total codes")
                                    pendingImport = null
                                    reload()
                                }
                                .onFailure { onToast(it.message ?: "Save failed") }
                        }
                    },
                ) { Text(stringResource(R.string.save)) }
            },
            dismissButton = {
                TextButton(onClick = { pendingImport = null }) {
                    Text(stringResource(R.string.cancel))
                }
            },
        )
    }
}

@Composable
private fun AccountFlatRow(
    item: MobileAccountSummary,
    onClick: () -> Unit,
) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .clickable(onClick = onClick)
            .padding(horizontal = 16.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Box(
            modifier = Modifier
                .size(36.dp)
                .clip(CircleShape)
                .background(MaterialTheme.colorScheme.surfaceVariant),
            contentAlignment = Alignment.Center,
        ) {
            Text(
                text = item.platform.firstOrNull()?.uppercase() ?: "?",
                fontWeight = FontWeight.Bold,
                color = MaterialTheme.colorScheme.primary,
            )
        }

        Column(modifier = Modifier.weight(1f)) {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text(
                    text = item.platform,
                    style = MaterialTheme.typography.bodyLarge,
                    fontWeight = FontWeight.Medium,
                    maxLines = 1,
                )
                if (item.starred) {
                    Icon(
                        imageVector = NorythmIcons.Star,
                        contentDescription = null,
                        tint = MaterialTheme.colorScheme.primary,
                        modifier = Modifier.size(14.dp),
                    )
                }
            }
            if (item.email.isNotBlank()) {
                Text(
                    text = item.email,
                    style = MaterialTheme.typography.bodySmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    maxLines = 1,
                )
            }
        }

        if (item.hasTotp) {
            Text(
                text = "2FA",
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.secondary,
                fontWeight = FontWeight.SemiBold,
            )
        }
    }
}

@Composable
private fun AccountDetailPane(
    platform: String,
    snackbarHostState: SnackbarHostState,
    onBack: () -> Unit,
    onEdit: (MobileAccount) -> Unit,
    onImportTxt: () -> Unit,
    onDeleted: () -> Unit,
    onToast: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var account by remember { mutableStateOf<MobileAccount?>(null) }
    var showPassword by remember { mutableStateOf(false) }
    var liveTotp by remember { mutableStateOf<MobileTotpCode?>(null) }
    var pasteCodes by remember { mutableStateOf("") }
    var confirmDelete by remember { mutableStateOf(false) }

    val copiedStr = stringResource(R.string.copied_sensitive)
    val codeUsedStr = stringResource(R.string.code_used)
    val codeRestoredStr = stringResource(R.string.code_restored)
    val undoStr = stringResource(R.string.undo)

    fun refreshAccount() {
        scope.launch {
            runCatching { VaultRepository.getAccount(platform) }
                .onSuccess { account = it }
                .onFailure { onToast(it.message ?: "Not found") }
        }
    }

    LaunchedEffect(platform) { refreshAccount() }

    LaunchedEffect(account?.totpSecret) {
        val secret = account?.totpSecret?.trim().orEmpty()
        if (secret.isEmpty()) {
            liveTotp = null
            return@LaunchedEffect
        }
        while (true) {
            liveTotp = runCatching { VaultRepository.getLiveTotp(platform) }.getOrNull()
            delay(1_000L)
        }
    }

    val acct = account ?: return

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(12.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                IconButton(onClick = onBack) {
                    Icon(NorythmIcons.ArrowBack, contentDescription = null)
                }
                Column {
                    Text(
                        text = acct.platform,
                        style = MaterialTheme.typography.titleLarge,
                        fontWeight = FontWeight.Bold,
                    )
                    Text(
                        text = acct.section.ifBlank { stringResource(R.string.uncategorized) },
                        style = MaterialTheme.typography.labelSmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                }
            }
            Row {
                TextButton(onClick = { onEdit(acct) }) { Text(stringResource(R.string.edit)) }
                IconButton(onClick = { confirmDelete = true }) {
                    Icon(
                        imageVector = NorythmIcons.Trash,
                        contentDescription = stringResource(R.string.delete),
                        tint = MaterialTheme.colorScheme.error,
                    )
                }
            }
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        if (acct.email.isNotBlank()) {
            DetailFieldRow(
                label = stringResource(R.string.email),
                value = acct.email,
                onCopy = {
                    if (VaultRepository.copySensitive(acct.platform, acct.email)) onToast(copiedStr)
                },
            )
            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
        }

        DetailFieldRow(
            label = stringResource(R.string.password),
            value = if (showPassword) acct.password else "••••••••••••",
            monospace = showPassword,
            trailingActionLabel = stringResource(if (showPassword) R.string.hide else R.string.show),
            onTrailingAction = { showPassword = !showPassword },
            onCopy = {
                if (VaultRepository.copySensitive(acct.platform, acct.password)) onToast(copiedStr)
            },
        )

        liveTotp?.let { totp ->
            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
            Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column {
                        Text(
                            text = stringResource(R.string.live_2fa),
                            style = MaterialTheme.typography.labelSmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        Text(
                            text = totp.code.chunked(3).joinToString(" "),
                            style = MaterialTheme.typography.headlineSmall,
                            fontFamily = FontFamily.Monospace,
                            fontWeight = FontWeight.Bold,
                            color = MaterialTheme.colorScheme.primary,
                        )
                    }
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Text(
                            text = "${totp.remainingSecs}s",
                            style = MaterialTheme.typography.labelMedium,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                        IconButton(onClick = {
                            if (VaultRepository.copySensitive("2FA", totp.code)) onToast(copiedStr)
                        }) {
                            Icon(NorythmIcons.Copy, contentDescription = stringResource(R.string.copy))
                        }
                    }
                }
                val progress = if (totp.period > 0uL) {
                    (totp.remainingSecs.toFloat() / totp.period.toFloat()).coerceIn(0f, 1f)
                } else 0f
                LinearProgressIndicator(
                    progress = { progress },
                    modifier = Modifier
                        .fillMaxWidth()
                        .height(3.dp),
                )
            }
        }

        if (acct.phone.isNotBlank()) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
            DetailFieldRow(
                label = stringResource(R.string.phone),
                value = acct.phone,
                onCopy = {
                    if (VaultRepository.copySensitive("Phone", acct.phone)) onToast(copiedStr)
                },
            )
        }

        if (acct.notes.isNotBlank()) {
            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                Text(
                    text = stringResource(R.string.notes),
                    style = MaterialTheme.typography.labelSmall,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                )
                Text(acct.notes, style = MaterialTheme.typography.bodyMedium)
            }
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        // Backup codes panel
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = "${stringResource(R.string.backup_codes)} (${acct.backupCodes.size})",
                style = MaterialTheme.typography.titleSmall,
                fontWeight = FontWeight.SemiBold,
            )
            TextButton(onClick = onImportTxt) {
                Text(stringResource(R.string.import_txt))
            }
        }

        acct.backupCodes.forEachIndexed { idx, code ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .padding(vertical = 4.dp),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    text = code,
                    fontFamily = FontFamily.Monospace,
                    style = MaterialTheme.typography.bodyMedium,
                    modifier = Modifier.weight(1f),
                )
                Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                    TextButton(onClick = {
                        if (VaultRepository.copySensitive("Backup code", code)) onToast(copiedStr)
                    }) { Text(stringResource(R.string.copy)) }

                    OutlinedButton(onClick = {
                        if (!VaultRepository.copySensitive("Backup code", code)) {
                            onToast("Clipboard copy failed")
                            return@OutlinedButton
                        }
                        scope.launch {
                            runCatching { VaultRepository.useBackupCode(acct.platform, idx.toUInt()) }
                                .onSuccess { used ->
                                    refreshAccount()
                                    val res = snackbarHostState.showSnackbar(
                                        message = codeUsedStr,
                                        actionLabel = undoStr,
                                        duration = SnackbarDuration.Long,
                                    )
                                    if (res == SnackbarResult.ActionPerformed) {
                                        runCatching {
                                            VaultRepository.addBackupCodes(acct.platform, listOf(used))
                                        }.onSuccess {
                                            refreshAccount()
                                            onToast(codeRestoredStr)
                                        }
                                    }
                                }
                                .onFailure { onToast(it.message ?: "Failed") }
                        }
                    }) { Text(stringResource(R.string.copy_and_use)) }
                }
            }
            HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = pasteCodes,
                onValueChange = { pasteCodes = it },
                placeholder = { Text(stringResource(R.string.paste_codes_hint)) },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            Button(
                onClick = {
                    val tokens = pasteCodes
                        .split(Regex("[\\s,;]+"))
                        .map { it.trim() }
                        .filter { it.isNotEmpty() }
                    if (tokens.isEmpty()) return@Button
                    scope.launch {
                        runCatching { VaultRepository.addBackupCodes(acct.platform, tokens) }
                            .onSuccess {
                                pasteCodes = ""
                                refreshAccount()
                            }
                            .onFailure { onToast(it.message ?: "Failed") }
                    }
                },
            ) { Text(stringResource(R.string.add_codes)) }
        }
    }

    if (confirmDelete) {
        AlertDialog(
            onDismissRequest = { confirmDelete = false },
            title = { Text("${stringResource(R.string.delete)} ${acct.platform}?") },
            confirmButton = {
                Button(onClick = {
                    scope.launch {
                        runCatching { VaultRepository.deleteAccount(acct.platform) }
                            .onSuccess {
                                confirmDelete = false
                                onDeleted()
                            }
                            .onFailure { onToast(it.message ?: "Delete failed") }
                    }
                }) { Text(stringResource(R.string.delete)) }
            },
            dismissButton = {
                TextButton(onClick = { confirmDelete = false }) {
                    Text(stringResource(R.string.cancel))
                }
            },
        )
    }
}

@Composable
private fun DetailFieldRow(
    label: String,
    value: String,
    monospace: Boolean = false,
    trailingActionLabel: String? = null,
    onTrailingAction: (() -> Unit)? = null,
    onCopy: () -> Unit,
) {
    Row(
        modifier = Modifier.fillMaxWidth(),
        horizontalArrangement = Arrangement.SpaceBetween,
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Column(modifier = Modifier.weight(1f)) {
            Text(
                text = label,
                style = MaterialTheme.typography.labelSmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            Text(
                text = value,
                style = MaterialTheme.typography.bodyLarge,
                fontFamily = if (monospace) FontFamily.Monospace else FontFamily.Default,
            )
        }
        Row(verticalAlignment = Alignment.CenterVertically) {
            if (trailingActionLabel != null && onTrailingAction != null) {
                TextButton(onClick = onTrailingAction) { Text(trailingActionLabel) }
            }
            IconButton(onClick = onCopy) {
                Icon(
                    imageVector = NorythmIcons.Copy,
                    contentDescription = stringResource(R.string.copy),
                    modifier = Modifier.size(18.dp),
                )
            }
        }
    }
}

@Composable
private fun AccountEditPane(
    existing: MobileAccount?,
    categories: List<String>,
    onAddCategory: (String) -> Unit,
    onCancel: () -> Unit,
    onSaved: (String) -> Unit,
    onToast: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var platform by remember { mutableStateOf(existing?.platform.orEmpty()) }
    var email by remember { mutableStateOf(existing?.email.orEmpty()) }
    var password by remember { mutableStateOf(existing?.password.orEmpty()) }
    var showPassword by remember { mutableStateOf(false) }
    var section by remember { mutableStateOf(existing?.section.orEmpty()) }
    var newCategory by remember { mutableStateOf("") }
    var phone by remember { mutableStateOf(existing?.phone.orEmpty()) }
    var totpSecret by remember { mutableStateOf(existing?.totpSecret.orEmpty()) }
    var notes by remember { mutableStateOf(existing?.notes.orEmpty()) }
    var starred by remember { mutableStateOf(existing?.starred ?: false) }

    var showGenerator by remember { mutableStateOf(false) }
    var genLength by remember { mutableFloatStateOf(20f) }
    var genSymbols by remember { mutableStateOf(true) }
    var emailError by remember { mutableStateOf<String?>(null) }
    val invalidEmailMsg = stringResource(R.string.invalid_email)

    fun isValidEmailOrBlank(raw: String): Boolean {
        val trimmed = raw.trim()
        if (trimmed.isEmpty()) return true
        val at = trimmed.indexOf('@')
        if (at <= 0 || at != trimmed.lastIndexOf('@')) return false
        val domain = trimmed.substring(at + 1)
        val dot = domain.indexOf('.')
        return dot > 0 && dot < domain.length - 1 && !trimmed.any(Char::isWhitespace)
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Text(
            text = stringResource(if (existing == null) R.string.new_login else R.string.edit_login),
            style = MaterialTheme.typography.titleLarge,
            fontWeight = FontWeight.Bold,
        )

        OutlinedTextField(
            value = platform,
            onValueChange = { platform = it },
            label = { Text(stringResource(R.string.service)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        OutlinedTextField(
            value = email,
            onValueChange = {
                email = it
                emailError = if (isValidEmailOrBlank(it)) null else invalidEmailMsg
            },
            label = { Text(stringResource(R.string.email)) },
            isError = emailError != null,
            supportingText = emailError?.let { msg -> { Text(msg) } },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        OutlinedTextField(
            value = password,
            onValueChange = { password = it },
            label = { Text(stringResource(R.string.password)) },
            singleLine = true,
            visualTransformation = if (showPassword) VisualTransformation.None else PasswordVisualTransformation(),
            trailingIcon = {
                Row {
                    TextButton(onClick = { showGenerator = !showGenerator }) {
                        Text(stringResource(R.string.generate))
                    }
                    TextButton(onClick = { showPassword = !showPassword }) {
                        Text(stringResource(if (showPassword) R.string.hide else R.string.show))
                    }
                }
            },
            modifier = Modifier.fillMaxWidth(),
        )

        if (showGenerator) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .background(MaterialTheme.colorScheme.surfaceVariant)
                    .padding(12.dp),
                verticalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                Text("${stringResource(R.string.generate)} · ${genLength.toInt()}")
                Slider(
                    value = genLength,
                    onValueChange = { genLength = it },
                    valueRange = 12f..64f,
                )
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Row(verticalAlignment = Alignment.CenterVertically) {
                        Checkbox(checked = genSymbols, onCheckedChange = { genSymbols = it })
                        Text("Symbols")
                    }
                    Button(onClick = {
                        scope.launch {
                            runCatching { VaultRepository.generatePassword(genLength.toInt().toUInt(), genSymbols) }
                                .onSuccess { password = it; showPassword = true }
                        }
                    }) { Text(stringResource(R.string.generate)) }
                }
            }
        }

        Text(
            text = stringResource(R.string.category),
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Row(
            modifier = Modifier
                .fillMaxWidth()
                .horizontalScroll(rememberScrollState()),
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            FilterChip(
                selected = section.isBlank(),
                onClick = { section = "" },
                label = { Text(stringResource(R.string.uncategorized)) },
            )
            categories.forEach { cat ->
                FilterChip(
                    selected = section.equals(cat, ignoreCase = true),
                    onClick = { section = cat },
                    label = { Text(cat) },
                )
            }
        }
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
            verticalAlignment = Alignment.CenterVertically,
        ) {
            OutlinedTextField(
                value = newCategory,
                onValueChange = { newCategory = it },
                placeholder = { Text("+ " + stringResource(R.string.category)) },
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            OutlinedButton(onClick = {
                val trimmed = newCategory.trim()
                if (trimmed.isNotEmpty()) {
                    onAddCategory(trimmed)
                    section = trimmed
                    newCategory = ""
                }
            }) { Text(stringResource(R.string.save)) }
        }

        OutlinedTextField(
            value = totpSecret,
            onValueChange = { totpSecret = it },
            label = { Text(stringResource(R.string.totp_secret)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        OutlinedTextField(
            value = phone,
            onValueChange = { phone = it.filter { ch -> ch.isDigit() || ch == '+' || ch == ' ' } },
            label = { Text(stringResource(R.string.phone)) },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )

        OutlinedTextField(
            value = notes,
            onValueChange = { notes = it },
            label = { Text(stringResource(R.string.notes)) },
            minLines = 3,
            modifier = Modifier.fillMaxWidth(),
        )

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(stringResource(R.string.favorite))
            Switch(checked = starred, onCheckedChange = { starred = it })
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            OutlinedButton(
                onClick = onCancel,
                modifier = Modifier.weight(1f),
            ) { Text(stringResource(R.string.cancel)) }

            Button(
                onClick = {
                    val trimmedPlatform = platform.trim()
                    if (trimmedPlatform.isEmpty()) {
                        onToast("Service name required")
                        return@Button
                    }
                    if (!isValidEmailOrBlank(email)) {
                        emailError = invalidEmailMsg
                        return@Button
                    }
                    scope.launch {
                        runCatching {
                            VaultRepository.upsertAccount(
                                originalPlatform = existing?.platform,
                                input = MobileAccountInput(
                                    platform = trimmedPlatform,
                                    email = email.trim(),
                                    password = password,
                                    phone = phone.trim(),
                                    notes = notes,
                                    section = section.trim(),
                                    totpSecret = totpSecret.trim(),
                                    starred = starred,
                                ),
                            )
                        }.onSuccess { onSaved(trimmedPlatform) }
                            .onFailure { onToast(it.message ?: "Save failed") }
                    }
                },
                modifier = Modifier.weight(1f),
            ) { Text(stringResource(R.string.save)) }
        }
    }
}

@Composable
private fun CategoryManagerDialog(
    categories: List<String>,
    onAdd: (String) -> Unit,
    onDelete: (String) -> Unit,
    onDismiss: () -> Unit,
) {
    var draft by remember { mutableStateOf("") }
    AlertDialog(
        onDismissRequest = onDismiss,
        title = { Text(stringResource(R.string.category)) },
        text = {
            Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                Row(
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    OutlinedTextField(
                        value = draft,
                        onValueChange = { draft = it },
                        singleLine = true,
                        modifier = Modifier.weight(1f),
                    )
                    Button(onClick = {
                        if (draft.isNotBlank()) {
                            onAdd(draft.trim())
                            draft = ""
                        }
                    }) { Text("+") }
                }
                categories.forEach { cat ->
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(cat)
                        IconButton(onClick = { onDelete(cat) }) {
                            Icon(NorythmIcons.Trash, contentDescription = null, modifier = Modifier.size(18.dp))
                        }
                    }
                }
            }
        },
        confirmButton = {
            TextButton(onClick = onDismiss) { Text(stringResource(R.string.save)) }
        },
    )
}

internal fun resolveDisplayName(context: android.content.Context, uri: Uri): String? {
    return context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)?.use { c ->
        if (c.moveToFirst()) c.getString(0) else null
    }
}
