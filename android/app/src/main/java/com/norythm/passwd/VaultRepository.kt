package com.norythm.passwd

import android.annotation.SuppressLint
import android.content.ClipData
import android.content.ClipDescription
import android.content.ClipboardManager
import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import android.os.PersistableBundle
import android.os.SystemClock
import android.provider.Settings
import androidx.security.crypto.EncryptedSharedPreferences
import androidx.security.crypto.MasterKey
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import uniffi.masterpasswd_mobile.MobileAccount
import uniffi.masterpasswd_mobile.MobileAccountInput
import uniffi.masterpasswd_mobile.MobileAccountSummary
import uniffi.masterpasswd_mobile.MobileActivationResult
import uniffi.masterpasswd_mobile.MobileAuditReport
import uniffi.masterpasswd_mobile.MobileAutofillMatch
import uniffi.masterpasswd_mobile.MobileBreachedEntry
import uniffi.masterpasswd_mobile.MobileEmailBackupInfo
import uniffi.masterpasswd_mobile.MobileEmailSyncConfig
import uniffi.masterpasswd_mobile.MobileExtractedBackupCodes
import uniffi.masterpasswd_mobile.MobileLicenseStatus
import uniffi.masterpasswd_mobile.MobileMergeStats
import uniffi.masterpasswd_mobile.MobileSafeFileMeta
import uniffi.masterpasswd_mobile.MobileTotpCode
import uniffi.masterpasswd_mobile.MobileTotpEntry
import uniffi.masterpasswd_mobile.MobileVault
import uniffi.masterpasswd_mobile.MobileWallet
import java.io.File
import java.security.MessageDigest

enum class AppThemeMode(val id: String) {
    DARK("dark"),
    LIGHT("light"),
    MONOCHROME("monochrome");

    companion object {
        fun fromId(id: String?): AppThemeMode =
            entries.firstOrNull { it.id == id } ?: DARK
    }
}

object VaultRepository {
    private const val PREFS_NAME = "norythm_prefs"
    private const val SECURE_PREFS_NAME = "norythm_keystore_secure"
    private const val KEY_BIOMETRIC_ENABLED = "biometric_enabled"
    private const val KEY_WRAPPED_MASTER_PW = "wrapped_master_pw"
    private const val KEY_LICENSE_TOKEN = "license_token"
    private const val KEY_LICENSE_REF = "license_ref"
    private const val KEY_THEME = "theme_mode"
    private const val KEY_LANG = "lang_code"
    private const val KEY_AUTO_LOCK_SECS = "auto_lock_secs"
    private const val KEY_FLAG_SECURE = "flag_secure_enabled"
    private const val KEY_CUSTOM_CATEGORIES = "custom_categories"
    const val MAX_PASSWORD_ATTEMPTS = 3
    private const val CLIPBOARD_CLEAR_DELAY_MS = 20_000L

    private lateinit var appContext: Context
    private lateinit var prefs: SharedPreferences
    private var securePrefs: SharedPreferences? = null
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)

    private val mobileVault: MobileVault by lazy { MobileVault() }

    private val _isUnlocked = MutableStateFlow(false)
    val isUnlocked: StateFlow<Boolean> = _isUnlocked.asStateFlow()

    private val _failedAttempts = MutableStateFlow(0)
    val failedAttempts: StateFlow<Int> = _failedAttempts.asStateFlow()

    private val _themeMode = MutableStateFlow(AppThemeMode.DARK)
    val themeMode: StateFlow<AppThemeMode> = _themeMode.asStateFlow()

    private val _langCode = MutableStateFlow("en")
    val langCode: StateFlow<String> = _langCode.asStateFlow()

    private val _autoLockSecs = MutableStateFlow(300L)
    val autoLockSecs: StateFlow<Long> = _autoLockSecs.asStateFlow()

    private val _biometricEnabled = MutableStateFlow(false)
    val biometricEnabled: StateFlow<Boolean> = _biometricEnabled.asStateFlow()

    private val _flagSecureEnabled = MutableStateFlow(true)
    val flagSecureEnabled: StateFlow<Boolean> = _flagSecureEnabled.asStateFlow()

    private val _licenseStatus = MutableStateFlow(
        MobileLicenseStatus(
            state = "unlicensed",
            tier = "free",
            plan = null,
            subject = null,
            expiresAt = null,
            deviceName = null,
            reason = null,
        )
    )
    val licenseStatus: StateFlow<MobileLicenseStatus> = _licenseStatus.asStateFlow()

    private var backgroundedAtMs: Long = 0L

    fun init(context: Context) {
        if (::appContext.isInitialized) return
        appContext = context.applicationContext
        prefs = appContext.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        securePrefs = runCatching {
            val masterKey = MasterKey.Builder(appContext)
                .setKeyScheme(MasterKey.KeyScheme.AES256_GCM)
                .build()
            EncryptedSharedPreferences.create(
                appContext,
                SECURE_PREFS_NAME,
                masterKey,
                EncryptedSharedPreferences.PrefKeyEncryptionScheme.AES256_SIV,
                EncryptedSharedPreferences.PrefValueEncryptionScheme.AES256_GCM,
            )
        }.getOrNull()

        _themeMode.value = AppThemeMode.fromId(prefs.getString(KEY_THEME, AppThemeMode.DARK.id))
        _langCode.value = prefs.getString(KEY_LANG, "en") ?: "en"
        _autoLockSecs.value = prefs.getLong(KEY_AUTO_LOCK_SECS, 300L)
        _biometricEnabled.value = prefs.getBoolean(KEY_BIOMETRIC_ENABLED, false) && hasBiometricSecret()
        _flagSecureEnabled.value = prefs.getBoolean(KEY_FLAG_SECURE, true)

        refreshOfflineLicenseStatus()
    }

    fun vaultFile(): File = File(appContext.filesDir, "vault.enc")
    fun vaultExists(): Boolean = vaultFile().exists()

    @SuppressLint("HardwareIds")
    fun rawAndroidDeviceId(): String {
        val id = Settings.Secure.getString(appContext.contentResolver, Settings.Secure.ANDROID_ID)
        return id?.takeIf { it.isNotBlank() } ?: "${Build.MANUFACTURER}-${Build.MODEL}"
    }

    fun androidDeviceName(): String {
        val brand = Build.MANUFACTURER.replaceFirstChar { it.uppercase() }
        val model = Build.MODEL
        return if (model.startsWith(brand, ignoreCase = true)) {
            "$model (Android)"
        } else {
            "$brand $model (Android)"
        }
    }

    fun hasBiometricSecret(): Boolean =
        !securePrefs?.getString(KEY_WRAPPED_MASTER_PW, null).isNullOrEmpty()

    fun setBiometricSecret(password: String) {
        securePrefs?.edit()?.putString(KEY_WRAPPED_MASTER_PW, password)?.apply()
        prefs.edit().putBoolean(KEY_BIOMETRIC_ENABLED, true).apply()
        _biometricEnabled.value = true
    }

    fun clearBiometricSecret() {
        securePrefs?.edit()?.remove(KEY_WRAPPED_MASTER_PW)?.apply()
        prefs.edit().putBoolean(KEY_BIOMETRIC_ENABLED, false).apply()
        _biometricEnabled.value = false
    }

    fun setThemeMode(mode: AppThemeMode) {
        _themeMode.value = mode
        prefs.edit().putString(KEY_THEME, mode.id).apply()
    }

    fun setLangCode(code: String) {
        _langCode.value = code
        prefs.edit().putString(KEY_LANG, code).apply()
    }

    fun setAutoLockSecs(secs: Long) {
        _autoLockSecs.value = secs
        prefs.edit().putLong(KEY_AUTO_LOCK_SECS, secs).apply()
    }

    fun setFlagSecure(enabled: Boolean) {
        _flagSecureEnabled.value = enabled
        prefs.edit().putBoolean(KEY_FLAG_SECURE, enabled).apply()
    }

    fun getCustomCategories(): List<String> =
        prefs.getStringSet(KEY_CUSTOM_CATEGORIES, emptySet())
            ?.filter { it.isNotBlank() }
            ?.sortedBy { it.lowercase() }
            ?: emptyList()

    fun addCustomCategory(name: String) {
        val trimmed = name.trim()
        if (trimmed.isEmpty()) return
        val next = getCustomCategories().toMutableSet()
        if (next.none { it.equals(trimmed, ignoreCase = true) }) {
            next.add(trimmed)
            prefs.edit().putStringSet(KEY_CUSTOM_CATEGORIES, next).apply()
        }
    }

    fun deleteCustomCategory(name: String) {
        val next = getCustomCategories().filterNot { it.equals(name.trim(), ignoreCase = true) }.toSet()
        prefs.edit().putStringSet(KEY_CUSTOM_CATEGORIES, next).apply()
    }

    fun onAppBackgrounded() {
        backgroundedAtMs = SystemClock.elapsedRealtime()
        if (_autoLockSecs.value == 0L) return
        if (_autoLockSecs.value <= 15L) {
            lockVault()
        }
    }

    fun onAppForegrounded() {
        val secs = _autoLockSecs.value
        if (secs > 0L && backgroundedAtMs > 0L && _isUnlocked.value) {
            val elapsedSecs = (SystemClock.elapsedRealtime() - backgroundedAtMs) / 1000L
            if (elapsedSecs >= secs) {
                lockVault()
            }
        }
        backgroundedAtMs = 0L
    }

    suspend fun createVault(password: String): Result<Unit> = withContext(Dispatchers.IO) {
        if (vaultExists()) {
            return@withContext Result.failure(IllegalStateException("Vault already exists"))
        }
        runCatching {
            mobileVault.createVault(vaultFile().absolutePath, password)
            _failedAttempts.value = 0
            _isUnlocked.value = true
        }
    }

    suspend fun unlockVault(password: String): Result<Int> = withContext(Dispatchers.IO) {
        try {
            mobileVault.unlockVault(vaultFile().absolutePath, password)
            _failedAttempts.value = 0
            _isUnlocked.value = true
            if (_biometricEnabled.value) {
                setBiometricSecret(password)
            }
            Result.success(0)
        } catch (e: Exception) {
            val next = _failedAttempts.value + 1
            _failedAttempts.value = next
            val remaining = (MAX_PASSWORD_ATTEMPTS - next).coerceAtLeast(0)
            if (remaining == 0) {
                lockVault()
            }
            Result.failure(UnlockFailedException(remaining, e.message ?: "Invalid password"))
        }
    }

    suspend fun unlockWithBiometricKeystore(): Result<Unit> = withContext(Dispatchers.IO) {
        val stored = securePrefs?.getString(KEY_WRAPPED_MASTER_PW, null)
            ?: return@withContext Result.failure(IllegalStateException("Biometric unlock not configured"))
        runCatching {
            mobileVault.unlockVault(vaultFile().absolutePath, stored)
            _failedAttempts.value = 0
            _isUnlocked.value = true
        }
    }

    suspend fun restoreFromGmailOnNewPhone(
        cfg: MobileEmailSyncConfig,
        appPassword: String,
        uid: UInt,
        backupPassword: String,
        newMasterPassword: String,
    ): Result<MobileMergeStats> = withContext(Dispatchers.IO) {
        runCatching {
            if (!vaultExists()) {
                mobileVault.createVault(vaultFile().absolutePath, newMasterPassword)
            } else if (!mobileVault.isUnlocked()) {
                mobileVault.unlockVault(vaultFile().absolutePath, newMasterPassword)
            }
            val stats = mobileVault.gmailPullAndMerge(
                cfg = cfg,
                appPassword = appPassword,
                uid = uid,
                backupPassword = backupPassword.ifBlank { newMasterPassword },
                overwrite = true,
            )
            _failedAttempts.value = 0
            _isUnlocked.value = true
            stats
        }
    }

    fun lockVault() {
        runCatching { mobileVault.lockVault() }
        _isUnlocked.value = false
    }

    fun isVaultUnlockedSync(): Boolean = runCatching { mobileVault.isUnlocked() }.getOrDefault(false)

    suspend fun changeMasterPassword(current: String, newPw: String): Result<Unit> =
        withContext(Dispatchers.IO) {
            try {
                mobileVault.changeMasterPassword(current, newPw)
                _failedAttempts.value = 0
                if (_biometricEnabled.value) {
                    setBiometricSecret(newPw)
                }
                Result.success(Unit)
            } catch (e: Exception) {
                val next = _failedAttempts.value + 1
                _failedAttempts.value = next
                val remaining = (MAX_PASSWORD_ATTEMPTS - next).coerceAtLeast(0)
                if (remaining == 0) {
                    lockVault()
                }
                Result.failure(UnlockFailedException(remaining, e.message ?: "Incorrect password"))
            }
        }

    // ------------------------------------------------------------------
    // Sensitive Clipboard (API 33+ EXTRA_IS_SENSITIVE + 20s SHA-256 Auto-Clear)
    // ------------------------------------------------------------------

    fun copySensitive(label: String, secret: String): Boolean {
        if (secret.isEmpty()) return false
        val cm = appContext.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager
            ?: return false
        val clip = ClipData.newPlainText(label, secret)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            clip.description.extras = PersistableBundle().apply {
                putBoolean(ClipDescription.EXTRA_IS_SENSITIVE, true)
            }
        }
        cm.setPrimaryClip(clip)
        val expectedHash = sha256Hex(secret)
        scope.launch {
            delay(CLIPBOARD_CLEAR_DELAY_MS)
            withContext(Dispatchers.Main) {
                val current = cm.primaryClip?.getItemAt(0)?.coerceToText(appContext)?.toString()
                if (current != null && sha256Hex(current) == expectedHash) {
                    if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                        cm.clearPrimaryClip()
                    } else {
                        cm.setPrimaryClip(ClipData.newPlainText("", ""))
                    }
                }
            }
        }
        return true
    }

    private fun sha256Hex(input: String): String {
        val digest = MessageDigest.getInstance("SHA-256").digest(input.toByteArray(Charsets.UTF_8))
        return digest.joinToString("") { "%02x".format(it) }
    }

    // ------------------------------------------------------------------
    // Vault Operations (delegating directly to Rust MobileVault)
    // ------------------------------------------------------------------

    suspend fun listAccounts(query: String? = null, section: String? = null): List<MobileAccountSummary> =
        withContext(Dispatchers.IO) { mobileVault.listAccounts(query, section) }

    suspend fun getAccount(platform: String): MobileAccount =
        withContext(Dispatchers.IO) { mobileVault.getAccount(platform) }

    suspend fun upsertAccount(originalPlatform: String?, input: MobileAccountInput) =
        withContext(Dispatchers.IO) { mobileVault.upsertAccount(originalPlatform, input) }

    suspend fun deleteAccount(platform: String): Boolean =
        withContext(Dispatchers.IO) { mobileVault.deleteAccount(platform) }

    fun autofillMatchesSync(webDomain: String?, androidPackage: String?): List<MobileAutofillMatch> =
        if (!isVaultUnlockedSync()) emptyList()
        else runCatching { mobileVault.autofillMatches(webDomain, androidPackage) }.getOrDefault(emptyList())

    suspend fun listLiveTotps(): List<MobileTotpEntry> =
        withContext(Dispatchers.IO) { mobileVault.listLiveTotps() }

    suspend fun getLiveTotp(platform: String): MobileTotpCode =
        withContext(Dispatchers.IO) { mobileVault.getLiveTotp(platform) }

    fun getBackupCodesSync(platform: String): List<String> =
        if (!isVaultUnlockedSync()) emptyList()
        else runCatching { mobileVault.getBackupCodes(platform) }.getOrDefault(emptyList())

    suspend fun getBackupCodes(platform: String): List<String> =
        withContext(Dispatchers.IO) { mobileVault.getBackupCodes(platform) }

    suspend fun useBackupCode(platform: String, index: UInt): String =
        withContext(Dispatchers.IO) { mobileVault.useBackupCode(platform, index) }

    fun useBackupCodeSync(platform: String, index: UInt): String? =
        runCatching { mobileVault.useBackupCode(platform, index) }.getOrNull()

    suspend fun addBackupCodes(platform: String, codes: List<String>): UInt =
        withContext(Dispatchers.IO) { mobileVault.addBackupCodes(platform, codes) }

    suspend fun parseBackupCodesFile(filename: String, content: String): MobileExtractedBackupCodes =
        withContext(Dispatchers.IO) { mobileVault.parseBackupCodesFile(filename, content) }

    suspend fun runLocalAudit(): MobileAuditReport =
        withContext(Dispatchers.IO) { mobileVault.runLocalAudit() }

    suspend fun runHibpAudit(): List<MobileBreachedEntry> =
        withContext(Dispatchers.IO) { mobileVault.runHibpAudit() }

    suspend fun generatePassword(length: UInt, symbols: Boolean): String =
        withContext(Dispatchers.IO) { mobileVault.generatePassword(length, symbols) }

    suspend fun gmailPushBackup(
        cfg: MobileEmailSyncConfig,
        appPassword: String,
        backupPassword: String?,
    ): MobileEmailBackupInfo = withContext(Dispatchers.IO) {
        mobileVault.gmailPushBackup(cfg, appPassword, backupPassword?.ifBlank { null })
    }

    suspend fun gmailListBackups(
        cfg: MobileEmailSyncConfig,
        appPassword: String,
    ): List<MobileEmailBackupInfo> = withContext(Dispatchers.IO) {
        mobileVault.gmailListBackups(cfg, appPassword)
    }

    suspend fun gmailPullAndMerge(
        cfg: MobileEmailSyncConfig,
        appPassword: String,
        uid: UInt,
        backupPassword: String?,
        overwrite: Boolean,
    ): MobileMergeStats = withContext(Dispatchers.IO) {
        mobileVault.gmailPullAndMerge(cfg, appPassword, uid, backupPassword?.ifBlank { null }, overwrite)
    }

    suspend fun listWallets(): List<MobileWallet> =
        withContext(Dispatchers.IO) { mobileVault.listWallets() }

    suspend fun upsertWallet(wallet: MobileWallet): String =
        withContext(Dispatchers.IO) { mobileVault.upsertWallet(wallet) }

    suspend fun deleteWallet(id: String): Boolean =
        withContext(Dispatchers.IO) { mobileVault.deleteWallet(id) }

    suspend fun listSafeFiles(): List<MobileSafeFileMeta> =
        withContext(Dispatchers.IO) { mobileVault.listSafeFiles() }

    suspend fun addSafeFile(sourcePath: String, notes: String): MobileSafeFileMeta =
        withContext(Dispatchers.IO) { mobileVault.addSafeFile(sourcePath, notes) }

    suspend fun exportSafeFile(id: String, destPath: String): String =
        withContext(Dispatchers.IO) { mobileVault.exportSafeFile(id, destPath) }

    suspend fun deleteSafeFile(id: String): Boolean =
        withContext(Dispatchers.IO) { mobileVault.deleteSafeFile(id) }

    // ------------------------------------------------------------------
    // Device-Bound Pro Licensing (Offline Verification + 3-Device Swap)
    // ------------------------------------------------------------------

    fun refreshOfflineLicenseStatus() {
        val tok = securePrefs?.getString(KEY_LICENSE_TOKEN, null)
            ?: prefs.getString(KEY_LICENSE_TOKEN, null)
        if (tok.isNullOrBlank()) {
            _licenseStatus.value = MobileLicenseStatus(
                state = "unlicensed",
                tier = "free",
                plan = null,
                subject = null,
                expiresAt = null,
                deviceName = null,
                reason = null,
            )
            return
        }
        _licenseStatus.value = mobileVault.verifyLicenseForDevice(tok, rawAndroidDeviceId())
    }

    fun isProActive(): Boolean {
        val s = _licenseStatus.value
        return s.state == "active" && s.tier == "pro"
    }

    suspend fun activateLicense(
        key: String,
        replaceDeviceId: String? = null,
    ): Result<MobileActivationResult> = withContext(Dispatchers.IO) {
        val trimmed = key.trim()
        if (trimmed.contains(".")) {
            val status = mobileVault.verifyLicenseForDevice(trimmed, rawAndroidDeviceId())
            return@withContext if (status.state == "active") {
                saveLicenseToken(trimmed, null)
                _licenseStatus.value = status
                Result.success(
                    MobileActivationResult(
                        status = "activated",
                        token = trimmed,
                        license = status,
                        activeDevices = emptyList(),
                        maxDevices = 3u,
                        swapsRemaining = 0u,
                        cooldownDays = 0u,
                    )
                )
            } else {
                _licenseStatus.value = status
                Result.failure(IllegalArgumentException(status.reason ?: "Invalid license key"))
            }
        }

        runCatching {
            val res = mobileVault.activateLicenseOnline(
                key = trimmed,
                rawDeviceId = rawAndroidDeviceId(),
                deviceName = androidDeviceName(),
                replaceDeviceId = replaceDeviceId,
            )
            if (res.status == "activated" && !res.token.isNullOrBlank()) {
                saveLicenseToken(res.token!!, trimmed)
                res.license?.let { _licenseStatus.value = it } ?: refreshOfflineLicenseStatus()
            }
            res
        }
    }

    suspend fun deactivateThisDevice(): Result<Unit> = withContext(Dispatchers.IO) {
        val refKey = securePrefs?.getString(KEY_LICENSE_REF, null)
            ?: prefs.getString(KEY_LICENSE_REF, null)
        val networkResult = if (!refKey.isNullOrBlank()) {
            runCatching { mobileVault.deactivateLicenseOnline(refKey, rawAndroidDeviceId()) }
        } else {
            Result.success(Unit)
        }
        clearLicenseToken()
        refreshOfflineLicenseStatus()
        networkResult
    }

    private fun saveLicenseToken(token: String, keyRef: String?) {
        val target = securePrefs ?: prefs
        target.edit().apply {
            putString(KEY_LICENSE_TOKEN, token)
            if (!keyRef.isNullOrBlank()) putString(KEY_LICENSE_REF, keyRef)
            apply()
        }
    }

    private fun clearLicenseToken() {
        securePrefs?.edit()?.remove(KEY_LICENSE_TOKEN)?.remove(KEY_LICENSE_REF)?.apply()
        prefs.edit().remove(KEY_LICENSE_TOKEN).remove(KEY_LICENSE_REF).apply()
    }
}

class UnlockFailedException(
    val remainingAttempts: Int,
    override val message: String,
) : Exception(message)
