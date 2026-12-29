package com.norythm.passwd.ui.screens

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.provider.Settings
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import com.norythm.passwd.AppThemeMode
import com.norythm.passwd.R
import com.norythm.passwd.UnlockFailedException
import com.norythm.passwd.VaultRepository
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileActiveDeviceSlot

@Composable
fun SettingsScreen(
    canUseBiometrics: Boolean,
    onBiometricConfirm: (onSuccess: () -> Unit, onError: (String) -> Unit) -> Unit,
    onLanguageChange: (String) -> Unit,
    onLockoutClose: () -> Unit,
    onToast: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    val themeMode by VaultRepository.themeMode.collectAsState()
    val langCode by VaultRepository.langCode.collectAsState()
    val autoLockSecs by VaultRepository.autoLockSecs.collectAsState()
    val biometricEnabled by VaultRepository.biometricEnabled.collectAsState()
    val flagSecure by VaultRepository.flagSecureEnabled.collectAsState()
    val licenseStatus by VaultRepository.licenseStatus.collectAsState()

    // Biometric enrollment confirmation dialog
    var showBiometricEnrollDialog by remember { mutableStateOf(false) }
    var biometricEnrollPw by remember { mutableStateOf("") }

    // Change Master Password state
    var currentPw by remember { mutableStateOf("") }
    var newPw by remember { mutableStateOf("") }
    var confirmNewPw by remember { mutableStateOf("") }
    var changingPw by remember { mutableStateOf(false) }

    // Pro activation state (zero crypto jargon)
    var licenseInput by remember { mutableStateOf("") }
    var activating by remember { mutableStateOf(false) }
    var pendingSwapKey by remember { mutableStateOf<String?>(null) }
    var swapSlots by remember { mutableStateOf<List<MobileActiveDeviceSlot>>(emptyList()) }
    var swapMaxDevices by remember { mutableStateOf(3u) }
    var swapsRemaining by remember { mutableStateOf(0u) }

    val pwMin8Str = stringResource(R.string.password_min_8)
    val pwMismatchStr = stringResource(R.string.password_mismatch)
    val attemptsFmt = stringResource(R.string.incorrect_password_attempts)

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
    ) {
        // Appearance: Language & Theme
        Text(
            text = stringResource(R.string.language),
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(
                selected = langCode == "en",
                onClick = { onLanguageChange("en") },
                label = { Text("English") },
            )
            FilterChip(
                selected = langCode == "ar",
                onClick = { onLanguageChange("ar") },
                label = { Text("العربية") },
            )
        }

        Text(
            text = stringResource(R.string.theme),
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            FilterChip(
                selected = themeMode == AppThemeMode.DARK,
                onClick = { VaultRepository.setThemeMode(AppThemeMode.DARK) },
                label = { Text(stringResource(R.string.theme_dark)) },
            )
            FilterChip(
                selected = themeMode == AppThemeMode.LIGHT,
                onClick = { VaultRepository.setThemeMode(AppThemeMode.LIGHT) },
                label = { Text(stringResource(R.string.theme_light)) },
            )
            FilterChip(
                selected = themeMode == AppThemeMode.MONOCHROME,
                onClick = { VaultRepository.setThemeMode(AppThemeMode.MONOCHROME) },
                label = { Text(stringResource(R.string.theme_mono)) },
            )
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        // Security: Biometrics, Auto-Lock, FLAG_SECURE, Autofill shortcut
        if (canUseBiometrics) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(stringResource(R.string.biometric_unlock))
                Switch(
                    checked = biometricEnabled,
                    onCheckedChange = { wantEnable ->
                        if (!wantEnable) {
                            VaultRepository.clearBiometricSecret()
                            onToast("Biometric unlock disabled")
                        } else {
                            onBiometricConfirm(
                                {
                                    if (VaultRepository.hasBiometricSecret()) {
                                        onToast("Biometric unlock enabled")
                                    } else {
                                        showBiometricEnrollDialog = true
                                    }
                                },
                                { err -> onToast(err) },
                            )
                        }
                    },
                )
            }
        }

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text("Block Screenshots (FLAG_SECURE)")
            Switch(
                checked = flagSecure,
                onCheckedChange = { VaultRepository.setFlagSecure(it) },
            )
        }

        Text(
            text = stringResource(R.string.auto_lock),
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
            listOf(15L to "15s", 60L to "1m", 300L to "5m", 900L to "15m", 0L to "Off").forEach { (secs, label) ->
                FilterChip(
                    selected = autoLockSecs == secs,
                    onClick = { VaultRepository.setAutoLockSecs(secs) },
                    label = { Text(label) },
                )
            }
        }

        OutlinedButton(
            onClick = {
                val intent = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                    Intent(Settings.ACTION_REQUEST_SET_AUTOFILL_SERVICE).apply {
                        data = Uri.parse("package:${context.packageName}")
                    }
                } else {
                    Intent(Settings.ACTION_SETTINGS)
                }
                runCatching { context.startActivity(intent) }
                    .onFailure { onToast(it.message ?: "Unable to open autofill settings") }
            },
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text(stringResource(R.string.autofill_settings))
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        // Change Master Password (3-attempt lockout)
        Text(
            text = stringResource(R.string.change_master_password),
            style = MaterialTheme.typography.titleSmall,
            fontWeight = FontWeight.SemiBold,
        )
        OutlinedTextField(
            value = currentPw,
            onValueChange = { currentPw = it },
            label = { Text(stringResource(R.string.current_password)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = newPw,
            onValueChange = { newPw = it },
            label = { Text(stringResource(R.string.new_password)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        OutlinedTextField(
            value = confirmNewPw,
            onValueChange = { confirmNewPw = it },
            label = { Text(stringResource(R.string.confirm_password)) },
            singleLine = true,
            visualTransformation = PasswordVisualTransformation(),
            modifier = Modifier.fillMaxWidth(),
        )
        Button(
            onClick = {
                when {
                    newPw.length < 8 -> onToast(pwMin8Str)
                    newPw != confirmNewPw -> onToast(pwMismatchStr)
                    else -> {
                        changingPw = true
                        val cur = currentPw
                        val nxt = newPw
                        scope.launch {
                            val res = VaultRepository.changeMasterPassword(cur, nxt)
                            currentPw = ""
                            newPw = ""
                            confirmNewPw = ""
                            changingPw = false
                            res.onSuccess { onToast("Master password updated") }
                                .onFailure { err ->
                                    if (err is UnlockFailedException) {
                                        if (err.remainingAttempts <= 0) {
                                            onLockoutClose()
                                        } else {
                                            onToast(attemptsFmt.format(err.remainingAttempts))
                                        }
                                    } else {
                                        onToast(err.message ?: "Update failed")
                                    }
                                }
                        }
                    }
                }
            },
            enabled = !changingPw && currentPw.isNotEmpty() && newPw.isNotEmpty(),
            modifier = Modifier.fillMaxWidth(),
        ) {
            if (changingPw) {
                CircularProgressIndicator(modifier = Modifier.size(16.dp), strokeWidth = 2.dp)
            } else {
                Text(stringResource(R.string.update_password))
            }
        }

        HorizontalDivider(color = MaterialTheme.colorScheme.outline)

        // Pro License Card (device-bound 3-device + Swap Picker, zero crypto jargon)
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
            verticalAlignment = Alignment.CenterVertically,
        ) {
            Text(
                text = stringResource(R.string.pro_title),
                style = MaterialTheme.typography.titleMedium,
                fontWeight = FontWeight.Bold,
            )
            Text(
                text = stringResource(if (licenseStatus.state == "active") R.string.pro_active else R.string.pro_free),
                style = MaterialTheme.typography.labelMedium,
                color = if (licenseStatus.state == "active") {
                    MaterialTheme.colorScheme.secondary
                } else {
                    MaterialTheme.colorScheme.onSurfaceVariant
                },
                fontWeight = FontWeight.SemiBold,
            )
        }

        if (licenseStatus.state == "active") {
            licenseStatus.subject?.let { sub ->
                Text("${stringResource(R.string.licensed_to)}: $sub", style = MaterialTheme.typography.bodyMedium)
            }
            licenseStatus.plan?.let { p ->
                Text("${stringResource(R.string.plan)}: $p", style = MaterialTheme.typography.bodyMedium)
            }
            Text(
                text = "${stringResource(R.string.this_device)}: ${licenseStatus.deviceName ?: VaultRepository.androidDeviceName()}",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            OutlinedButton(
                onClick = {
                    activating = true
                    scope.launch {
                        VaultRepository.deactivateThisDevice()
                            .onSuccess { onToast("Device deactivated") }
                            .onFailure { onToast(it.message ?: "Deactivated locally") }
                        activating = false
                    }
                },
                enabled = !activating,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.deactivate_device))
            }
        } else if (pendingSwapKey != null && swapSlots.isNotEmpty()) {
            Text(
                text = "${stringResource(R.string.slots_full_title)} (${swapSlots.size}/$swapMaxDevices)",
                style = MaterialTheme.typography.titleSmall,
                color = MaterialTheme.colorScheme.error,
                fontWeight = FontWeight.SemiBold,
            )
            Text(
                text = "${stringResource(R.string.slots_full_hint)} · ${stringResource(R.string.swaps_remaining)}: $swapsRemaining",
                style = MaterialTheme.typography.bodySmall,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
            )
            swapSlots.forEach { slot ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .padding(vertical = 6.dp),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(slot.deviceName, fontWeight = FontWeight.Medium)
                        Text(
                            text = slot.activatedAt.take(10),
                            style = MaterialTheme.typography.bodySmall,
                            color = MaterialTheme.colorScheme.onSurfaceVariant,
                        )
                    }
                    Button(
                        onClick = {
                            val key = pendingSwapKey ?: return@Button
                            activating = true
                            scope.launch {
                                VaultRepository.activateLicense(key, replaceDeviceId = slot.deviceHash)
                                    .onSuccess { res ->
                                        if (res.status == "activated") {
                                            pendingSwapKey = null
                                            swapSlots = emptyList()
                                            licenseInput = ""
                                            onToast("Pro activated on this device")
                                        }
                                    }
                                    .onFailure { onToast(it.message ?: "Swap failed") }
                                activating = false
                            }
                        },
                        enabled = !activating,
                    ) {
                        Text(stringResource(R.string.replace_and_activate))
                    }
                }
                HorizontalDivider(color = MaterialTheme.colorScheme.outline, thickness = 0.5.dp)
            }
            TextButton(onClick = {
                pendingSwapKey = null
                swapSlots = emptyList()
            }) { Text(stringResource(R.string.cancel)) }
        } else {
            OutlinedTextField(
                value = licenseInput,
                onValueChange = { licenseInput = it },
                placeholder = { Text(stringResource(R.string.license_key_hint)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Button(
                onClick = {
                    val key = licenseInput.trim()
                    if (key.isEmpty()) return@Button
                    activating = true
                    scope.launch {
                        VaultRepository.activateLicense(key)
                            .onSuccess { res ->
                                when (res.status) {
                                    "activated" -> {
                                        licenseInput = ""
                                        onToast("Pro activated")
                                    }
                                    "slots_full" -> {
                                        pendingSwapKey = key
                                        swapSlots = res.activeDevices
                                        swapMaxDevices = res.maxDevices
                                        swapsRemaining = res.swapsRemaining
                                    }
                                    else -> onToast("Activation error")
                                }
                            }
                            .onFailure { onToast(it.message ?: "Activation failed") }
                        activating = false
                    }
                },
                enabled = !activating && licenseInput.isNotBlank(),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(if (activating) R.string.activating else R.string.activate_pro))
            }
        }
    }

    if (showBiometricEnrollDialog) {
        AlertDialog(
            onDismissRequest = {
                biometricEnrollPw = ""
                showBiometricEnrollDialog = false
            },
            title = { Text(stringResource(R.string.biometric_unlock)) },
            text = {
                OutlinedTextField(
                    value = biometricEnrollPw,
                    onValueChange = { biometricEnrollPw = it },
                    label = { Text(stringResource(R.string.master_password)) },
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    modifier = Modifier.fillMaxWidth(),
                )
            },
            confirmButton = {
                Button(onClick = {
                    val candidate = biometricEnrollPw
                    if (candidate.isEmpty()) return@Button
                    scope.launch {
                        val res = VaultRepository.unlockVault(candidate)
                        biometricEnrollPw = ""
                        res.onSuccess {
                            VaultRepository.setBiometricSecret(candidate)
                            showBiometricEnrollDialog = false
                            onToast("Biometric unlock enabled")
                        }.onFailure { err ->
                            if (err is UnlockFailedException && err.remainingAttempts <= 0) {
                                showBiometricEnrollDialog = false
                                onLockoutClose()
                            } else {
                                onToast(err.message ?: "Invalid password")
                            }
                        }
                    }
                }) { Text(stringResource(R.string.save)) }
            },
            dismissButton = {
                TextButton(onClick = {
                    biometricEnrollPw = ""
                    showBiometricEnrollDialog = false
                }) { Text(stringResource(R.string.cancel)) }
            },
        )
    }
}
