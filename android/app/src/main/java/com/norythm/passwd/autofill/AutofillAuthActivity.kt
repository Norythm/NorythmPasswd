package com.norythm.passwd.autofill

import android.app.Activity
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.service.autofill.Dataset
import android.view.WindowManager
import android.view.autofill.AutofillId
import android.view.autofill.AutofillManager
import android.view.autofill.AutofillValue
import androidx.activity.compose.setContent
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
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
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.fragment.app.FragmentActivity
import com.norythm.passwd.R
import com.norythm.passwd.UnlockFailedException
import com.norythm.passwd.VaultRepository
import com.norythm.passwd.ui.theme.NorythmTheme
import kotlinx.coroutines.launch
import uniffi.masterpasswd_mobile.MobileAccountSummary
import uniffi.masterpasswd_mobile.MobileAutofillMatch

class AutofillAuthActivity : FragmentActivity() {

    companion object {
        const val EXTRA_MODE = "mode"
        const val EXTRA_WEB_DOMAIN = "web_domain"
        const val EXTRA_PACKAGE = "android_package"
        const val EXTRA_PLATFORM = "platform"
        const val EXTRA_USERNAME_IDS = "username_ids"
        const val EXTRA_PASSWORD_IDS = "password_ids"
        const val EXTRA_OTP_IDS = "otp_ids"

        const val MODE_UNLOCK = "unlock"
        const val MODE_SEARCH = "search"
        const val MODE_USE_BACKUP_CODE = "use_backup_code"
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (VaultRepository.flagSecureEnabled.value) {
            window.setFlags(
                WindowManager.LayoutParams.FLAG_SECURE,
                WindowManager.LayoutParams.FLAG_SECURE,
            )
        }

        val mode = intent.getStringExtra(EXTRA_MODE) ?: MODE_UNLOCK
        val parsed = ParsedAutofillFields(
            webDomain = intent.getStringExtra(EXTRA_WEB_DOMAIN),
            androidPackage = intent.getStringExtra(EXTRA_PACKAGE),
            usernameIds = readParcelableIds(EXTRA_USERNAME_IDS),
            passwordIds = readParcelableIds(EXTRA_PASSWORD_IDS),
            otpIds = readParcelableIds(EXTRA_OTP_IDS),
        )

        // Immediate backup-code consumption when user tapped "Use Backup Code" dataset
        if (mode == MODE_USE_BACKUP_CODE && VaultRepository.isVaultUnlockedSync()) {
            val platform = intent.getStringExtra(EXTRA_PLATFORM)
            val code = platform?.let { VaultRepository.useBackupCodeSync(it, 0u) }
            if (!code.isNullOrBlank() && parsed.otpIds.isNotEmpty()) {
                val pres = NorythmAutofillService.makePresentation(this, platform, code)
                val ds = Dataset.Builder()
                for (otpId in parsed.otpIds) {
                    ds.setValue(otpId, AutofillValue.forText(code), pres)
                }
                finishWithResult(ds.build())
                return
            }
            setResult(Activity.RESULT_CANCELED)
            finish()
            return
        }

        setContent {
            val themeMode by VaultRepository.themeMode.collectAsState()
            val unlocked by VaultRepository.isUnlocked.collectAsState()

            NorythmTheme(mode = themeMode) {
                if (!unlocked) {
                    AutofillUnlockScreen(
                        canBiometric = VaultRepository.biometricEnabled.value && canUseBiometric(),
                        onPromptBiometric = { triggerBiometricPrompt(parsed, mode) },
                        onUnlocked = {
                            if (mode == MODE_UNLOCK) {
                                val resp = NorythmAutofillService.buildUnlockedFillResponse(
                                    this,
                                    1,
                                    parsed,
                                )
                                finishWithResult(resp)
                            }
                        },
                        onLockoutExit = {
                            setResult(Activity.RESULT_CANCELED)
                            finishAffinity()
                        },
                    )
                } else {
                    AutofillSearchPickerScreen(
                        parsed = parsed,
                        onSelectMatch = { match ->
                            match.totpCode?.takeIf { it.isNotBlank() }?.let { code ->
                                VaultRepository.copySensitive("2FA", code)
                            }
                            val ds = NorythmAutofillService.buildLoginDataset(this, parsed, match)
                            finishWithResult(ds)
                        },
                        onCancel = {
                            setResult(Activity.RESULT_CANCELED)
                            finish()
                        },
                    )
                }
            }
        }
    }

    @Suppress("DEPRECATION")
    private fun readParcelableIds(extraKey: String): List<AutofillId> {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableArrayListExtra(extraKey, AutofillId::class.java).orEmpty()
        } else {
            intent.getParcelableArrayListExtra<AutofillId>(extraKey).orEmpty()
        }
    }

    private fun canUseBiometric(): Boolean {
        val mgr = BiometricManager.from(this)
        return mgr.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) ==
            BiometricManager.BIOMETRIC_SUCCESS
    }

    private fun triggerBiometricPrompt(parsed: ParsedAutofillFields, mode: String) {
        val executor = ContextCompat.getMainExecutor(this)
        val prompt = BiometricPrompt(
            this,
            executor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    kotlinx.coroutines.MainScope().launch {
                        val res = VaultRepository.unlockWithBiometricKeystore()
                        if (res.isSuccess && mode == MODE_UNLOCK) {
                            val resp = NorythmAutofillService.buildUnlockedFillResponse(
                                this@AutofillAuthActivity,
                                1,
                                parsed,
                            )
                            finishWithResult(resp)
                        }
                    }
                }
            },
        )
        val info = BiometricPrompt.PromptInfo.Builder()
            .setTitle(getString(R.string.autofill_unlock_title))
            .setNegativeButtonText(getString(R.string.cancel))
            .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
            .build()
        prompt.authenticate(info)
    }

    private fun finishWithResult(parcelable: android.os.Parcelable) {
        val reply = Intent().putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT, parcelable)
        setResult(Activity.RESULT_OK, reply)
        finish()
    }
}

@Composable
private fun AutofillUnlockScreen(
    canBiometric: Boolean,
    onPromptBiometric: () -> Unit,
    onUnlocked: () -> Unit,
    onLockoutExit: () -> Unit,
) {
    var password by remember { mutableStateOf("") }
    var error by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()
    val attemptsFmt = stringResource(R.string.incorrect_password_attempts)

    LaunchedEffect(canBiometric) {
        if (canBiometric) onPromptBiometric()
    }

    Scaffold { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(24.dp),
            verticalArrangement = Arrangement.Center,
        ) {
            Text(
                text = stringResource(R.string.autofill_unlock_title),
                style = MaterialTheme.typography.headlineSmall,
            )
            Spacer(Modifier.height(16.dp))
            OutlinedTextField(
                value = password,
                onValueChange = { password = it; error = null },
                label = { Text(stringResource(R.string.master_password)) },
                visualTransformation = PasswordVisualTransformation(),
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            if (error != null) {
                Spacer(Modifier.height(8.dp))
                Text(error!!, color = MaterialTheme.colorScheme.error, style = MaterialTheme.typography.bodySmall)
            }
            Spacer(Modifier.height(16.dp))
            Button(
                onClick = {
                    if (busy || password.isEmpty()) return@Button
                    busy = true
                    scope.launch {
                        val res = VaultRepository.unlockVault(password)
                        password = ""
                        busy = false
                        res.onSuccess { onUnlocked() }.onFailure { err ->
                            if (err is UnlockFailedException) {
                                if (err.remainingAttempts <= 0) {
                                    onLockoutExit()
                                } else {
                                    error = String.format(attemptsFmt, err.remainingAttempts)
                                }
                            } else {
                                error = err.message
                            }
                        }
                    }
                },
                enabled = !busy,
                modifier = Modifier.fillMaxWidth(),
            ) {
                Text(stringResource(R.string.unlock))
            }
            if (canBiometric) {
                Spacer(Modifier.height(8.dp))
                OutlinedButton(
                    onClick = onPromptBiometric,
                    modifier = Modifier.fillMaxWidth(),
                ) {
                    Text(stringResource(R.string.unlock_biometric))
                }
            }
        }
    }
}

@Composable
private fun AutofillSearchPickerScreen(
    parsed: ParsedAutofillFields,
    onSelectMatch: (MobileAutofillMatch) -> Unit,
    onCancel: () -> Unit,
) {
    var query by remember { mutableStateOf(parsed.webDomain ?: "") }
    var accounts by remember { mutableStateOf<List<MobileAccountSummary>>(emptyList()) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(query) {
        accounts = runCatching { VaultRepository.listAccounts(query.ifBlank { null }, null) }
            .getOrDefault(emptyList())
    }

    Scaffold { padding ->
        Column(
            modifier = Modifier
                .fillMaxSize()
                .padding(padding)
                .padding(16.dp),
        ) {
            Row(
                modifier = Modifier.fillMaxWidth(),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.SpaceBetween,
            ) {
                Text(stringResource(R.string.autofill_search_more), style = MaterialTheme.typography.titleMedium)
                OutlinedButton(onClick = onCancel) {
                    Text(stringResource(R.string.cancel))
                }
            }
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = query,
                onValueChange = { query = it },
                placeholder = { Text(stringResource(R.string.search_placeholder)) },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(accounts, key = { it.platform }) { item ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                scope.launch {
                                    val full = runCatching { VaultRepository.getAccount(item.platform) }.getOrNull()
                                    if (full != null) {
                                        val live = runCatching { VaultRepository.getLiveTotp(item.platform) }.getOrNull()
                                        onSelectMatch(
                                            MobileAutofillMatch(
                                                platform = full.platform,
                                                email = full.email,
                                                password = full.password,
                                                totpCode = live?.code,
                                                totpRemainingSecs = live?.remainingSecs,
                                                backupCodesCount = full.backupCodes.size.toUInt(),
                                                score = 100u,
                                            )
                                        )
                                    }
                                }
                            }
                            .padding(vertical = 12.dp, horizontal = 4.dp),
                    ) {
                        Text(item.platform, style = MaterialTheme.typography.bodyLarge)
                        if (item.email.isNotBlank()) {
                            Text(
                                item.email,
                                style = MaterialTheme.typography.bodySmall,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                        }
                    }
                    HorizontalDivider()
                }
            }
        }
    }
}
