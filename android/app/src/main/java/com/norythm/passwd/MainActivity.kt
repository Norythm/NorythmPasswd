package com.norythm.passwd

import android.os.Bundle
import android.view.WindowManager
import androidx.activity.compose.setContent
import androidx.appcompat.app.AppCompatActivity
import androidx.appcompat.app.AppCompatDelegate
import androidx.biometric.BiometricManager
import androidx.biometric.BiometricPrompt
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.Scaffold
import androidx.compose.material3.SnackbarHost
import androidx.compose.material3.SnackbarHostState
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.res.stringResource
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.core.os.LocaleListCompat
import androidx.lifecycle.Lifecycle
import androidx.lifecycle.LifecycleEventObserver
import androidx.lifecycle.compose.LocalLifecycleOwner
import com.norythm.passwd.ui.icons.NorythmIcons
import com.norythm.passwd.ui.screens.AuditScreen
import com.norythm.passwd.ui.screens.GmailSyncScreen
import com.norythm.passwd.ui.screens.LoginsScreen
import com.norythm.passwd.ui.screens.SettingsScreen
import com.norythm.passwd.ui.screens.TotpBackupCodesScreen
import com.norythm.passwd.ui.screens.UnlockScreen
import com.norythm.passwd.ui.screens.WalletsSafeScreen
import com.norythm.passwd.ui.theme.NorythmTheme
import kotlinx.coroutines.launch

enum class MainTab(val titleRes: Int, val icon: ImageVector) {
    LOGINS(R.string.tab_logins, NorythmIcons.Key),
    TOTP(R.string.tab_2fa, NorythmIcons.ClockOtp),
    SYNC(R.string.tab_sync, NorythmIcons.CloudUpload),
    AUDIT(R.string.tab_audit, NorythmIcons.ShieldCheck),
    MORE(R.string.tab_vault_more, NorythmIcons.Wallet),
    SETTINGS(R.string.tab_settings, NorythmIcons.Sliders),
}

class MainActivity : AppCompatActivity() {

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        VaultRepository.init(applicationContext)
        applyLocale(VaultRepository.langCode.value)
        applyFlagSecure(VaultRepository.flagSecureEnabled.value)

        setContent {
            val themeMode by VaultRepository.themeMode.collectAsState()
            val isUnlocked by VaultRepository.isUnlocked.collectAsState()
            val flagSecure by VaultRepository.flagSecureEnabled.collectAsState()
            val lifecycleOwner = LocalLifecycleOwner.current

            LaunchedEffect(flagSecure) {
                applyFlagSecure(flagSecure)
            }

            DisposableEffect(lifecycleOwner) {
                val observer = LifecycleEventObserver { _, event ->
                    when (event) {
                        Lifecycle.Event.ON_STOP -> VaultRepository.onAppBackgrounded()
                        Lifecycle.Event.ON_START -> VaultRepository.onAppForegrounded()
                        else -> Unit
                    }
                }
                lifecycleOwner.lifecycle.addObserver(observer)
                onDispose { lifecycleOwner.lifecycle.removeObserver(observer) }
            }

            NorythmTheme(mode = themeMode) {
                Surface(
                    modifier = Modifier.fillMaxSize(),
                    color = MaterialTheme.colorScheme.background,
                ) {
                    if (!isUnlocked) {
                        UnlockScreen(
                            onBiometricRequest = { onSuccess, onError ->
                                triggerBiometricPrompt(onSuccess, onError)
                            },
                            canUseBiometrics = canUseBiometrics(),
                            onLockoutClose = { finishAffinity() },
                            onLanguageToggle = { nextLang ->
                                VaultRepository.setLangCode(nextLang)
                                applyLocale(nextLang)
                            },
                        )
                    } else {
                        MainAppShell(
                            canUseBiometrics = canUseBiometrics(),
                            onBiometricConfirm = { onSuccess, onError ->
                                triggerBiometricPrompt(onSuccess, onError)
                            },
                            onLanguageChange = { code ->
                                VaultRepository.setLangCode(code)
                                applyLocale(code)
                            },
                            onLockoutClose = { finishAffinity() },
                        )
                    }
                }
            }
        }
    }

    private fun applyFlagSecure(enabled: Boolean) {
        if (enabled) {
            window.setFlags(
                WindowManager.LayoutParams.FLAG_SECURE,
                WindowManager.LayoutParams.FLAG_SECURE,
            )
        } else {
            window.clearFlags(WindowManager.LayoutParams.FLAG_SECURE)
        }
    }

    private fun applyLocale(code: String) {
        val locales = LocaleListCompat.forLanguageTags(code)
        if (AppCompatDelegate.getApplicationLocales() != locales) {
            AppCompatDelegate.setApplicationLocales(locales)
        }
    }

    private fun canUseBiometrics(): Boolean {
        val bm = BiometricManager.from(this)
        val res = bm.canAuthenticate(
            BiometricManager.Authenticators.BIOMETRIC_STRONG or
                BiometricManager.Authenticators.BIOMETRIC_WEAK
        )
        return res == BiometricManager.BIOMETRIC_SUCCESS
    }

    private fun triggerBiometricPrompt(
        onSuccess: () -> Unit,
        onError: (String) -> Unit,
    ) {
        val executor = ContextCompat.getMainExecutor(this)
        val prompt = BiometricPrompt(
            this,
            executor,
            object : BiometricPrompt.AuthenticationCallback() {
                override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
                    onSuccess()
                }

                override fun onAuthenticationError(errorCode: Int, errString: CharSequence) {
                    if (errorCode != BiometricPrompt.ERROR_USER_CANCELED &&
                        errorCode != BiometricPrompt.ERROR_NEGATIVE_BUTTON
                    ) {
                        onError(errString.toString())
                    }
                }
            },
        )
        val info = BiometricPrompt.PromptInfo.Builder()
            .setTitle(getString(R.string.app_name))
            .setSubtitle(getString(R.string.unlock_biometric))
            .setNegativeButtonText(getString(R.string.cancel))
            .build()
        prompt.authenticate(info)
    }
}

@OptIn(ExperimentalMaterial3Api::class)
@Composable
private fun MainAppShell(
    canUseBiometrics: Boolean,
    onBiometricConfirm: (onSuccess: () -> Unit, onError: (String) -> Unit) -> Unit,
    onLanguageChange: (String) -> Unit,
    onLockoutClose: () -> Unit,
) {
    var activeTab by rememberSaveable { mutableStateOf(MainTab.LOGINS) }
    val snackbarHostState = remember { SnackbarHostState() }
    val scope = rememberCoroutineScope()

    val showToast: (String) -> Unit = remember(snackbarHostState, scope) {
        { msg ->
            scope.launch {
                snackbarHostState.currentSnackbarData?.dismiss()
                snackbarHostState.showSnackbar(msg)
            }
        }
    }

    Scaffold(
        snackbarHost = { SnackbarHost(snackbarHostState) },
        topBar = {
            TopAppBar(
                title = {
                    Text(
                        text = stringResource(activeTab.titleRes),
                        style = MaterialTheme.typography.titleMedium,
                        fontWeight = FontWeight.SemiBold,
                    )
                },
                actions = {
                    IconButton(onClick = { VaultRepository.lockVault() }) {
                        Icon(
                            imageVector = NorythmIcons.Lock,
                            contentDescription = stringResource(R.string.lock_vault),
                            modifier = Modifier.size(20.dp),
                        )
                    }
                },
                colors = TopAppBarDefaults.topAppBarColors(
                    containerColor = MaterialTheme.colorScheme.background,
                ),
            )
        },
        bottomBar = {
            NavigationBar(
                containerColor = MaterialTheme.colorScheme.surface,
                tonalElevation = 0.dp,
            ) {
                MainTab.entries.forEach { tab ->
                    NavigationBarItem(
                        selected = activeTab == tab,
                        onClick = { activeTab = tab },
                        icon = {
                            Icon(
                                imageVector = tab.icon,
                                contentDescription = stringResource(tab.titleRes),
                                modifier = Modifier.size(20.dp),
                            )
                        },
                        label = {
                            Text(
                                text = stringResource(tab.titleRes),
                                maxLines = 1,
                                style = MaterialTheme.typography.labelSmall,
                            )
                        },
                    )
                }
            }
        },
    ) { innerPadding ->
        Box(
            modifier = Modifier
                .fillMaxSize()
                .padding(innerPadding),
        ) {
            when (activeTab) {
                MainTab.LOGINS -> LoginsScreen(
                    snackbarHostState = snackbarHostState,
                    onToast = showToast,
                )
                MainTab.TOTP -> TotpBackupCodesScreen(
                    snackbarHostState = snackbarHostState,
                    onToast = showToast,
                )
                MainTab.SYNC -> GmailSyncScreen(onToast = showToast)
                MainTab.AUDIT -> AuditScreen(onToast = showToast)
                MainTab.MORE -> WalletsSafeScreen(onToast = showToast)
                MainTab.SETTINGS -> SettingsScreen(
                    canUseBiometrics = canUseBiometrics,
                    onBiometricConfirm = onBiometricConfirm,
                    onLanguageChange = onLanguageChange,
                    onLockoutClose = onLockoutClose,
                    onToast = showToast,
                )
            }
        }
    }
}
