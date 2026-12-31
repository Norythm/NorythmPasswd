use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use masterpasswd_core::audit::{self, Utc};
use masterpasswd_core::autofill;
use masterpasswd_core::backup::{self, BackupScope};
use masterpasswd_core::backup_codes;
use masterpasswd_core::crypto::{Argon2Params, KEY_LEN, SALT_LEN};
use masterpasswd_core::email_sync;
use masterpasswd_core::license::{
    self, ActivationResult, LicenseError, LicensePlan, LicenseStatus, LicenseTier,
};
use masterpasswd_core::passgen::{self, PasswordOptions};
use masterpasswd_core::safe;
use masterpasswd_core::state::AppState;
use masterpasswd_core::totp;
use masterpasswd_core::vault::{
    self, EmailSyncConfig, VaultPayload, Wallet, WalletField,
};
use zeroize::{Zeroize, Zeroizing};

uniffi::setup_scaffolding!();

#[derive(Debug, uniffi::Error)]
pub enum MobileError {
    Locked,
    InvalidInput { message: String },
    NotFound { message: String },
    Crypto { message: String },
    Io { message: String },
    Network { message: String },
    Internal { message: String },
}

impl fmt::Display for MobileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Locked => write!(f, "vault is locked"),
            Self::InvalidInput { message } => write!(f, "invalid input: {message}"),
            Self::NotFound { message } => write!(f, "not found: {message}"),
            Self::Crypto { message } => write!(f, "crypto error: {message}"),
            Self::Io { message } => write!(f, "I/O error: {message}"),
            Self::Network { message } => write!(f, "network error: {message}"),
            Self::Internal { message } => write!(f, "internal error: {message}"),
        }
    }
}

impl std::error::Error for MobileError {}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAccountSummary {
    pub platform: String,
    pub email: String,
    pub section: String,
    pub starred: bool,
    pub has_totp: bool,
    pub backup_codes_count: u32,
    pub last_modified: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAccount {
    pub platform: String,
    pub email: String,
    pub password: String,
    pub phone: String,
    pub notes: String,
    pub section: String,
    pub totp_secret: String,
    pub starred: bool,
    pub last_modified: String,
    pub backup_codes: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAccountInput {
    pub platform: String,
    pub email: String,
    pub password: String,
    pub phone: String,
    pub notes: String,
    pub section: String,
    pub totp_secret: String,
    pub starred: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAutofillMatch {
    pub platform: String,
    pub email: String,
    pub password: String,
    pub totp_code: Option<String>,
    pub totp_remaining_secs: Option<u64>,
    pub backup_codes_count: u32,
    pub score: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileTotpCode {
    pub code: String,
    pub remaining_secs: u64,
    pub period: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileTotpEntry {
    pub platform: String,
    pub email: String,
    pub code: String,
    pub remaining_secs: u64,
    pub period: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileExtractedBackupCodes {
    pub detected_service: Option<String>,
    pub detected_email: Option<String>,
    pub matched_account: Option<String>,
    pub codes: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileWeakEntry {
    pub platform: String,
    pub entropy_bits: f64,
    pub tier: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileStaleEntry {
    pub platform: String,
    pub last_modified: String,
    pub age_days: i64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileAuditReport {
    pub score: u8,
    pub total_entries: u32,
    pub weak_entries: Vec<MobileWeakEntry>,
    pub reused_groups: Vec<Vec<String>>,
    pub stale_entries: Vec<MobileStaleEntry>,
    pub missing_totp: Vec<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileBreachedEntry {
    pub platform: String,
    pub breach_count: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileMergeStats {
    pub entries_added: u32,
    pub entries_updated: u32,
    pub entries_skipped: u32,
    pub totp_updated: u32,
    pub totp_skipped: u32,
    pub backup_codes_added: u32,
    pub backup_codes_updated: u32,
    pub backup_codes_skipped: u32,
    pub wallets_added: u32,
    pub wallets_updated: u32,
    pub wallets_skipped: u32,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileEmailSyncConfig {
    pub host: String,
    pub port: u16,
    pub email: String,
    pub mailbox: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileEmailBackupInfo {
    pub uid: u32,
    pub subject: String,
    pub date: String,
    pub filename: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileWalletField {
    pub name: String,
    pub value: String,
    pub is_secret: bool,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileWallet {
    pub id: String,
    pub wallet_type: String,
    pub name: String,
    pub color: String,
    pub fields: Vec<MobileWalletField>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileSafeFileMeta {
    pub id: String,
    pub original_name: String,
    pub size_bytes: u64,
    pub sha256: String,
    pub added_at: String,
    pub notes: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileLicenseStatus {
    pub state: String,
    pub tier: String,
    pub plan: Option<String>,
    pub subject: Option<String>,
    pub expires_at: Option<String>,
    pub device_name: Option<String>,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileActiveDeviceSlot {
    pub device_hash: String,
    pub device_name: String,
    pub activated_at: String,
}

#[derive(Debug, Clone, uniffi::Record)]
pub struct MobileActivationResult {
    pub status: String,
    pub token: Option<String>,
    pub license: Option<MobileLicenseStatus>,
    pub active_devices: Vec<MobileActiveDeviceSlot>,
    pub max_devices: u32,
    pub swaps_remaining: u32,
    pub cooldown_days: u32,
}

#[derive(uniffi::Object)]
pub struct MobileVault {
    state: Mutex<AppState>,
    vault_path: Mutex<Option<PathBuf>>,
    runtime: tokio::runtime::Runtime,
}

type UnlockedSnapshot = (
    VaultPayload,
    Zeroizing<[u8; KEY_LEN]>,
    [u8; SALT_LEN],
    Argon2Params,
    PathBuf,
);

impl MobileVault {
    fn snapshot_unlocked(&self) -> Result<UnlockedSnapshot, MobileError> {
        let state = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if !state.is_unlocked() {
            return Err(MobileError::Locked);
        }
        let payload = state.snapshot().ok_or(MobileError::Locked)?;
        let key = state
            .master_key
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or(MobileError::Locked)?;
        let salt = state.salt().ok_or(MobileError::Locked)?;
        let params = state.argon2_params().unwrap_or_default();
        let path = self
            .vault_path
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .ok_or(MobileError::Locked)?;
        Ok((payload, key, salt, params, path))
    }

    fn persist_unlocked(&self, payload: VaultPayload) -> Result<(), MobileError> {
        let (_, key, salt, params, path) = self.snapshot_unlocked()?;
        self.runtime
            .block_on(vault::save_vault(
                &path,
                key.as_ref(),
                salt,
                params,
                &payload,
            ))
            .map_err(|e| MobileError::Io {
                message: e.to_string(),
            })?;
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.set_vault(payload);
        Ok(())
    }

    fn vault_dir_from_path(path: &Path) -> PathBuf {
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }
}

fn to_core_email_cfg(cfg: MobileEmailSyncConfig) -> EmailSyncConfig {
    EmailSyncConfig {
        host: if cfg.host.trim().is_empty() {
            "imap.gmail.com".to_string()
        } else {
            cfg.host.trim().to_string()
        },
        port: if cfg.port == 0 { 993 } else { cfg.port },
        email: cfg.email.trim().to_string(),
        mailbox: if cfg.mailbox.trim().is_empty() {
            "NorythmPasswd".to_string()
        } else {
            cfg.mailbox.trim().to_string()
        },
        app_password: None,
    }
}

fn map_merge_stats(stats: backup::MergeStats) -> MobileMergeStats {
    MobileMergeStats {
        entries_added: stats.entries_added as u32,
        entries_updated: stats.entries_updated as u32,
        entries_skipped: stats.entries_skipped as u32,
        totp_updated: stats.totp_updated as u32,
        totp_skipped: stats.totp_skipped as u32,
        backup_codes_added: stats.backup_codes_added as u32,
        backup_codes_updated: stats.backup_codes_updated as u32,
        backup_codes_skipped: stats.backup_codes_skipped as u32,
        wallets_added: stats.wallets_added as u32,
        wallets_updated: stats.wallets_updated as u32,
        wallets_skipped: stats.wallets_skipped as u32,
    }
}

fn map_email_info(info: email_sync::EmailBackupInfo) -> MobileEmailBackupInfo {
    MobileEmailBackupInfo {
        uid: info.uid,
        subject: info.subject,
        date: info.date,
        filename: info.filename,
        size_bytes: info.size_bytes as u64,
    }
}

#[uniffi::export]
impl MobileVault {
    #[uniffi::constructor]
    pub fn new() -> Result<Self, MobileError> {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .map_err(|e| MobileError::Internal {
                message: format!("failed to create tokio runtime: {e}"),
            })?;
        Ok(Self {
            state: Mutex::new(AppState::new()),
            vault_path: Mutex::new(None),
            runtime,
        })
    }

    // ------------------------------------------------------------------
    // Lifecycle
    // ------------------------------------------------------------------

    pub fn create_vault(&self, path: String, mut password: String) -> Result<(), MobileError> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            password.zeroize();
            return Err(MobileError::InvalidInput {
                message: "vault path is required".to_string(),
            });
        }
        if password.is_empty() {
            return Err(MobileError::InvalidInput {
                message: "master password is required".to_string(),
            });
        }

        let pb = PathBuf::from(trimmed);
        let res = self
            .runtime
            .block_on(vault::create_new_vault(&pb, &password));
        password.zeroize();

        let loaded = res.map_err(|e| match e {
            vault::VaultError::AlreadyExists(_) | vault::VaultError::WeakPassword(_) => {
                MobileError::InvalidInput {
                    message: e.to_string(),
                }
            }
            vault::VaultError::Crypto(_) => MobileError::Crypto {
                message: e.to_string(),
            },
            other => MobileError::Io {
                message: other.to_string(),
            },
        })?;

        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.unlock_with_kdf(loaded.key, loaded.salt, loaded.params);
        state.set_vault(loaded.payload);
        *state.vault_dir.write().unwrap_or_else(|e| e.into_inner()) =
            Some(Self::vault_dir_from_path(&pb));
        *self.vault_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(pb);
        Ok(())
    }

    pub fn unlock_vault(&self, path: String, mut password: String) -> Result<(), MobileError> {
        let trimmed = path.trim();
        if trimmed.is_empty() {
            password.zeroize();
            return Err(MobileError::InvalidInput {
                message: "vault path is required".to_string(),
            });
        }
        let pb = PathBuf::from(trimmed);
        let legacy_salt = pb
            .parent()
            .map(|p| p.join("vault.salt"))
            .and_then(|sp| std::fs::read(sp).ok());

        let res = self.runtime.block_on(vault::load_vault_with_password(
            &pb,
            &password,
            legacy_salt.as_deref(),
        ));
        password.zeroize();

        let mut loaded = res.map_err(|e| match e {
            vault::VaultError::Crypto(_) => MobileError::Crypto {
                message: e.to_string(),
            },
            other => MobileError::Io {
                message: other.to_string(),
            },
        })?;

        if loaded.upgraded {
            let _ = self.runtime.block_on(vault::save_vault(
                &pb,
                loaded.key.as_ref(),
                loaded.salt,
                loaded.params,
                &loaded.payload,
            ));
            loaded.upgraded = false;
        }

        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.unlock_with_kdf(loaded.key, loaded.salt, loaded.params);
        state.set_vault(loaded.payload);
        *state.vault_dir.write().unwrap_or_else(|e| e.into_inner()) =
            Some(Self::vault_dir_from_path(&pb));
        *self.vault_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(pb);
        Ok(())
    }

    pub fn lock_vault(&self) {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.lock();
        *state.vault_dir.write().unwrap_or_else(|e| e.into_inner()) = None;
        *self.vault_path.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn is_unlocked(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.is_unlocked()
    }

    pub fn change_master_password(
        &self,
        mut current: String,
        mut new_pw: String,
    ) -> Result<(), MobileError> {
        let (_, _, _, _, path) = self.snapshot_unlocked()?;
        let legacy_salt = path
            .parent()
            .map(|p| p.join("vault.salt"))
            .and_then(|sp| std::fs::read(sp).ok());

        let res = self.runtime.block_on(vault::change_master_password(
            &path,
            &current,
            &new_pw,
            legacy_salt.as_deref(),
        ));
        current.zeroize();
        new_pw.zeroize();

        let (payload, new_key, new_salt, new_params) = res.map_err(|e| match e {
            vault::VaultError::WeakPassword(_) => MobileError::InvalidInput {
                message: e.to_string(),
            },
            vault::VaultError::Crypto(_) => MobileError::Crypto {
                message: e.to_string(),
            },
            other => MobileError::Io {
                message: other.to_string(),
            },
        })?;

        let state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.unlock_with_kdf(new_key, new_salt, new_params);
        state.set_vault(payload);
        Ok(())
    }

    // ------------------------------------------------------------------
    // Logins & Autofill
    // ------------------------------------------------------------------

    pub fn list_accounts(
        &self,
        query: Option<String>,
        section: Option<String>,
    ) -> Result<Vec<MobileAccountSummary>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let q = query.unwrap_or_default().trim().to_lowercase();
        let sec_filter = section
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());

        let mut list: Vec<MobileAccountSummary> = payload
            .vault
            .iter()
            .filter(|(name, entry)| {
                let entry_sec = if entry.section.trim().is_empty() {
                    "Uncategorized"
                } else {
                    entry.section.trim()
                };
                let ok_sec = sec_filter
                    .map(|s| s.eq_ignore_ascii_case(entry_sec))
                    .unwrap_or(true);
                let ok_q = q.is_empty()
                    || name.to_lowercase().contains(&q)
                    || entry.email.to_lowercase().contains(&q)
                    || entry_sec.to_lowercase().contains(&q);
                ok_sec && ok_q
            })
            .map(|(name, entry)| MobileAccountSummary {
                platform: name.clone(),
                email: entry.email.clone(),
                section: entry.section.clone(),
                starred: entry.starred,
                has_totp: !entry.totp_secret.trim().is_empty(),
                backup_codes_count: payload.get_backup_codes_for(name).len() as u32,
                last_modified: entry.last_modified.clone(),
            })
            .collect();

        list.sort_by(|a, b| {
            b.starred
                .cmp(&a.starred)
                .then_with(|| a.platform.to_lowercase().cmp(&b.platform.to_lowercase()))
        });
        Ok(list)
    }

    pub fn get_account(&self, platform: String) -> Result<MobileAccount, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let key = payload
            .find_vault_account_key(&platform)
            .ok_or_else(|| MobileError::NotFound {
                message: format!("account '{platform}' not found"),
            })?;
        let entry = payload
            .vault
            .get(&key)
            .ok_or_else(|| MobileError::NotFound {
                message: format!("account '{platform}' not found"),
            })?;
        Ok(MobileAccount {
            platform: key.clone(),
            email: entry.email.clone(),
            password: entry.password.clone(),
            phone: entry.phone.clone(),
            notes: entry.notes.clone(),
            section: entry.section.clone(),
            totp_secret: entry.totp_secret.clone(),
            starred: entry.starred,
            last_modified: entry.last_modified.clone(),
            backup_codes: payload.get_backup_codes_for(&key),
        })
    }

    pub fn upsert_account(
        &self,
        original_platform: Option<String>,
        account: MobileAccountInput,
    ) -> Result<(), MobileError> {
        let target_name = account.platform.trim().to_string();
        if target_name.is_empty() {
            return Err(MobileError::InvalidInput {
                message: "platform name cannot be empty".to_string(),
            });
        }
        let (mut payload, _, _, _, _) = self.snapshot_unlocked()?;

        let mut existing_entry = if let Some(ref orig) = original_platform {
            if orig != &target_name {
                payload.vault.remove(orig)
            } else {
                payload.vault.get(&target_name).cloned()
            }
        } else {
            payload.vault.get(&target_name).cloned()
        }
        .unwrap_or_default();

        existing_entry.email = account.email;
        existing_entry.password = account.password;
        existing_entry.phone = account.phone;
        existing_entry.notes = account.notes;
        existing_entry.section = account.section;
        existing_entry.totp_secret = account.totp_secret;
        existing_entry.starred = account.starred;
        existing_entry.last_modified = Utc::now().to_rfc3339();

        payload.vault.insert(target_name, existing_entry);
        self.persist_unlocked(payload)
    }

    pub fn delete_account(&self, platform: String) -> Result<bool, MobileError> {
        let (mut payload, _, _, _, _) = self.snapshot_unlocked()?;
        let removed = payload.vault.remove(&platform).is_some();
        if removed {
            self.persist_unlocked(payload)?;
        }
        Ok(removed)
    }

    pub fn autofill_matches(
        &self,
        web_domain: Option<String>,
        android_package: Option<String>,
    ) -> Result<Vec<MobileAutofillMatch>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let matches = autofill::match_accounts_for_autofill(
            &payload,
            web_domain.as_deref(),
            android_package.as_deref(),
        );
        Ok(matches
            .into_iter()
            .map(|m| MobileAutofillMatch {
                platform: m.platform,
                email: m.email,
                password: m.password,
                totp_code: m.totp_code,
                totp_remaining_secs: m.totp_remaining_secs,
                backup_codes_count: m.backup_codes_count as u32,
                score: m.score,
            })
            .collect())
    }

    // ------------------------------------------------------------------
    // 2FA & Backup Codes
    // ------------------------------------------------------------------

    pub fn list_live_totps(&self) -> Result<Vec<MobileTotpEntry>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let mut out: Vec<MobileTotpEntry> = Vec::new();
        for (platform, entry) in &payload.vault {
            if entry.totp_secret.trim().is_empty() {
                continue;
            }
            if let Ok(code) = totp::generate_totp(&entry.totp_secret) {
                out.push(MobileTotpEntry {
                    platform: platform.clone(),
                    email: entry.email.clone(),
                    code: code.code,
                    remaining_secs: code.remaining_secs,
                    period: code.period,
                });
            }
        }
        out.sort_by_key(|t| t.platform.to_lowercase());
        Ok(out)
    }

    pub fn get_live_totp(&self, platform: String) -> Result<MobileTotpCode, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let key = payload
            .find_vault_account_key(&platform)
            .ok_or_else(|| MobileError::NotFound {
                message: format!("account '{platform}' not found"),
            })?;
        let entry = payload
            .vault
            .get(&key)
            .ok_or_else(|| MobileError::NotFound {
                message: format!("account '{platform}' not found"),
            })?;
        let code = totp::generate_totp(&entry.totp_secret).map_err(|e| MobileError::InvalidInput {
            message: e.to_string(),
        })?;
        Ok(MobileTotpCode {
            code: code.code,
            remaining_secs: code.remaining_secs,
            period: code.period,
        })
    }

    pub fn get_backup_codes(&self, platform: String) -> Result<Vec<String>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        Ok(payload.get_backup_codes_for(&platform))
    }

    pub fn use_backup_code(&self, platform: String, index: u32) -> Result<String, MobileError> {
        let (mut payload, _, _, _, _) = self.snapshot_unlocked()?;
        let Some((_key, used_code)) = payload.take_backup_code_at(&platform, index as usize) else {
            return Err(MobileError::NotFound {
                message: format!("backup code at index {index} not found for '{platform}'"),
            });
        };
        self.persist_unlocked(payload)?;
        Ok(used_code)
    }

    pub fn add_backup_codes(
        &self,
        platform: String,
        codes: Vec<String>,
    ) -> Result<u32, MobileError> {
        let (mut payload, _, _, _, _) = self.snapshot_unlocked()?;
        let key = payload.add_backup_codes(&platform, &codes);
        let total = payload.get_backup_codes_for(&key).len() as u32;
        self.persist_unlocked(payload)?;
        Ok(total)
    }

    pub fn parse_backup_codes_file(
        &self,
        filename: String,
        content: String,
    ) -> Result<MobileExtractedBackupCodes, MobileError> {
        let existing: Vec<(String, String)> = match self.snapshot_unlocked() {
            Ok((payload, _, _, _, _)) => payload
                .vault
                .iter()
                .map(|(k, v)| (k.clone(), v.email.clone()))
                .collect(),
            Err(_) => Vec::new(),
        };
        let extracted = backup_codes::parse_backup_codes_file(&filename, &content, &existing);
        Ok(MobileExtractedBackupCodes {
            detected_service: extracted.detected_service,
            detected_email: extracted.detected_email,
            matched_account: extracted.matched_account,
            codes: extracted.codes,
        })
    }

    // ------------------------------------------------------------------
    // Audit & Password Generator
    // ------------------------------------------------------------------

    pub fn run_local_audit(&self) -> Result<MobileAuditReport, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let report = audit::audit_vault(&payload, Utc::now());
        Ok(MobileAuditReport {
            score: report.score,
            total_entries: report.total_entries as u32,
            weak_entries: report
                .weak_entries
                .into_iter()
                .map(|w| MobileWeakEntry {
                    platform: w.platform,
                    entropy_bits: w.entropy_bits,
                    tier: w.tier.to_string(),
                })
                .collect(),
            reused_groups: report
                .reused_groups
                .into_iter()
                .map(|g| g.platforms)
                .collect(),
            stale_entries: report
                .stale_entries
                .into_iter()
                .map(|s| MobileStaleEntry {
                    platform: s.platform,
                    last_modified: s.last_modified,
                    age_days: s.age_days,
                })
                .collect(),
            missing_totp: report.missing_totp,
        })
    }

    pub fn run_hibp_audit(&self) -> Result<Vec<MobileBreachedEntry>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        let results = self
            .runtime
            .block_on(audit::check_vault_hibp(&payload))
            .map_err(|e| MobileError::Network {
                message: e.to_string(),
            })?;
        Ok(results
            .into_iter()
            .map(|b| MobileBreachedEntry {
                platform: b.platform,
                breach_count: b.breach_count,
            })
            .collect())
    }

    pub fn generate_password(&self, length: u32, symbols: bool) -> Result<String, MobileError> {
        let opts = PasswordOptions {
            length: length as usize,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols,
            exclude_ambiguous: false,
        };
        passgen::generate_password(&opts).map_err(|e| MobileError::InvalidInput {
            message: e.to_string(),
        })
    }

    // ------------------------------------------------------------------
    // Backups & Gmail / IMAP Sync
    // ------------------------------------------------------------------

    pub fn export_npbak_bytes(
        &self,
        backup_password: Option<String>,
    ) -> Result<Vec<u8>, MobileError> {
        let (payload, key, salt, params, _) = self.snapshot_unlocked()?;
        let mut custom_pw = backup_password.unwrap_or_default();
        let res = if custom_pw.trim().is_empty() {
            backup::encode_encrypted_backup(&payload, BackupScope::FullVault, &key, salt, params)
        } else {
            backup::encode_encrypted_backup_with_password(
                &payload,
                BackupScope::FullVault,
                &custom_pw,
            )
        };
        custom_pw.zeroize();
        res.map_err(|e| MobileError::Crypto {
            message: e.to_string(),
        })
    }

    pub fn restore_npbak_bytes(
        &self,
        bytes: Vec<u8>,
        backup_password: Option<String>,
        overwrite: bool,
    ) -> Result<MobileMergeStats, MobileError> {
        let (mut payload, key, _, _, _) = self.snapshot_unlocked()?;
        let mut custom_pw = backup_password.unwrap_or_default();
        let env_res = if custom_pw.is_empty() {
            backup::restore_encrypted_backup_bytes_with_key(&bytes, &key)
        } else {
            backup::restore_encrypted_backup_bytes(&bytes, &custom_pw)
        };
        custom_pw.zeroize();
        let env = env_res.map_err(|e| MobileError::Crypto {
            message: e.to_string(),
        })?;
        let stats = backup::merge_backup_into_vault(&mut payload, env, overwrite);
        self.persist_unlocked(payload)?;
        Ok(map_merge_stats(stats))
    }

    pub fn gmail_push_backup(
        &self,
        cfg: MobileEmailSyncConfig,
        mut app_password: String,
        backup_password: Option<String>,
    ) -> Result<MobileEmailBackupInfo, MobileError> {
        let npbak = self.export_npbak_bytes(backup_password)?;
        let core_cfg = to_core_email_cfg(cfg);
        let filename = format!("vault_{}.npbak", Utc::now().format("%Y%m%d_%H%M%S"));
        let res = self.runtime.block_on(email_sync::push_backup_to_imap(
            &core_cfg,
            &app_password,
            &filename,
            &npbak,
        ));
        app_password.zeroize();
        res.map(map_email_info).map_err(|e| MobileError::Network {
            message: e.to_string(),
        })
    }

    pub fn gmail_list_backups(
        &self,
        cfg: MobileEmailSyncConfig,
        mut app_password: String,
    ) -> Result<Vec<MobileEmailBackupInfo>, MobileError> {
        let core_cfg = to_core_email_cfg(cfg);
        let res = self
            .runtime
            .block_on(email_sync::list_imap_backups(&core_cfg, &app_password));
        app_password.zeroize();
        res.map(|list| list.into_iter().map(map_email_info).collect())
            .map_err(|e| MobileError::Network {
                message: e.to_string(),
            })
    }

    pub fn gmail_pull_and_merge(
        &self,
        cfg: MobileEmailSyncConfig,
        mut app_password: String,
        uid: u32,
        backup_password: Option<String>,
        overwrite: bool,
    ) -> Result<MobileMergeStats, MobileError> {
        let core_cfg = to_core_email_cfg(cfg);
        let pulled = self
            .runtime
            .block_on(email_sync::pull_imap_backup(&core_cfg, &app_password, uid));
        app_password.zeroize();
        let (_filename, bytes) = pulled.map_err(|e| MobileError::Network {
            message: e.to_string(),
        })?;
        self.restore_npbak_bytes(bytes, backup_password, overwrite)
    }

    // ------------------------------------------------------------------
    // Wallets, Digital Safe & Offline License
    // ------------------------------------------------------------------

    pub fn list_wallets(&self) -> Result<Vec<MobileWallet>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        Ok(payload
            .wallets
            .iter()
            .map(|w| MobileWallet {
                id: w.id.clone(),
                wallet_type: w.wallet_type.clone(),
                name: w.name.clone(),
                color: w.color.clone(),
                fields: w
                    .fields
                    .iter()
                    .map(|f| MobileWalletField {
                        name: f.name.clone(),
                        value: f.value.clone(),
                        is_secret: f.is_secret,
                    })
                    .collect(),
            })
            .collect())
    }

    pub fn upsert_wallet(&self, wallet: MobileWallet) -> Result<String, MobileError> {
        let (mut payload, _, _, _, _) = self.snapshot_unlocked()?;
        let mut core_wallet = Wallet::default();
        core_wallet.id = wallet.id;
        core_wallet.wallet_type = wallet.wallet_type;
        core_wallet.name = wallet.name;
        core_wallet.color = wallet.color;
        core_wallet.fields = wallet
            .fields
            .into_iter()
            .map(|f| {
                let mut cf = WalletField::default();
                cf.name = f.name;
                cf.value = f.value;
                cf.is_secret = f.is_secret;
                cf
            })
            .collect();
        let id = payload.add_wallet(core_wallet);
        self.persist_unlocked(payload)?;
        Ok(id)
    }

    pub fn delete_wallet(&self, id: String) -> Result<bool, MobileError> {
        let (mut payload, _, _, _, _) = self.snapshot_unlocked()?;
        let removed = payload.remove_wallet(&id).is_some();
        if removed {
            self.persist_unlocked(payload)?;
        }
        Ok(removed)
    }

    pub fn list_safe_files(&self) -> Result<Vec<MobileSafeFileMeta>, MobileError> {
        let (payload, _, _, _, _) = self.snapshot_unlocked()?;
        Ok(payload
            .safe_files
            .iter()
            .map(|m| MobileSafeFileMeta {
                id: m.id.clone(),
                original_name: m.original_name.clone(),
                size_bytes: m.size_bytes,
                sha256: m.sha256.clone(),
                added_at: m.added_at.clone(),
                notes: m.notes.clone(),
            })
            .collect())
    }

    pub fn add_safe_file(
        &self,
        source_path: String,
        notes: String,
    ) -> Result<MobileSafeFileMeta, MobileError> {
        let (mut payload, key, salt, params, vault_path) = self.snapshot_unlocked()?;
        let vault_dir = Self::vault_dir_from_path(&vault_path);
        let meta = self
            .runtime
            .block_on(safe::add_safe_file(
                &vault_dir,
                Path::new(source_path.trim()),
                notes,
                &key,
                salt,
                params,
            ))
            .map_err(|e| MobileError::Io {
                message: e.to_string(),
            })?;
        let out = MobileSafeFileMeta {
            id: meta.id.clone(),
            original_name: meta.original_name.clone(),
            size_bytes: meta.size_bytes,
            sha256: meta.sha256.clone(),
            added_at: meta.added_at.clone(),
            notes: meta.notes.clone(),
        };
        payload.safe_files.push(meta);
        self.persist_unlocked(payload)?;
        Ok(out)
    }

    pub fn export_safe_file(&self, id: String, dest_path: String) -> Result<String, MobileError> {
        let (payload, key, _, _, vault_path) = self.snapshot_unlocked()?;
        let meta = payload
            .safe_files
            .iter()
            .find(|m| m.id == id)
            .cloned()
            .ok_or_else(|| MobileError::NotFound {
                message: format!("safe file '{id}' not found"),
            })?;
        let vault_dir = Self::vault_dir_from_path(&vault_path);
        let exported = self
            .runtime
            .block_on(safe::export_safe_file(
                &vault_dir,
                &meta,
                Path::new(dest_path.trim()),
                &key,
            ))
            .map_err(|e| MobileError::Io {
                message: e.to_string(),
            })?;
        Ok(exported.to_string_lossy().to_string())
    }

    pub fn delete_safe_file(&self, id: String) -> Result<bool, MobileError> {
        let (mut payload, _, _, _, vault_path) = self.snapshot_unlocked()?;
        let before = payload.safe_files.len();
        payload.safe_files.retain(|m| m.id != id);
        if payload.safe_files.len() == before {
            return Ok(false);
        }
        let vault_dir = Self::vault_dir_from_path(&vault_path);
        let _ = self
            .runtime
            .block_on(safe::delete_safe_file(&vault_dir, &id));
        self.persist_unlocked(payload)?;
        Ok(true)
    }

    pub fn verify_license(&self, token: String) -> MobileLicenseStatus {
        map_license_status(license::verify_production_license(&token, Utc::now()))
    }

    pub fn verify_license_for_device(
        &self,
        token: String,
        raw_device_id: String,
    ) -> MobileLicenseStatus {
        let device_hash = license::hash_external_device_id(&raw_device_id);
        match license::verify_license_for_device(&token, &device_hash) {
            Ok(status) => map_license_status(status),
            Err(LicenseError::DeviceMismatch) => MobileLicenseStatus {
                state: "device_mismatch".to_string(),
                tier: "free".to_string(),
                plan: None,
                subject: None,
                expires_at: None,
                device_name: None,
                reason: Some(LicenseError::DeviceMismatch.to_string()),
            },
            Err(e) => MobileLicenseStatus {
                state: "invalid".to_string(),
                tier: "free".to_string(),
                plan: None,
                subject: None,
                expires_at: None,
                device_name: None,
                reason: Some(e.to_string()),
            },
        }
    }

    pub fn activate_license_online(
        &self,
        key: String,
        raw_device_id: String,
        device_name: String,
        replace_device_id: Option<String>,
    ) -> Result<MobileActivationResult, MobileError> {
        let endpoint = license::resolved_activation_endpoint();
        let device_hash = license::hash_external_device_id(&raw_device_id);
        let res = self.runtime.block_on(license::activate_license_online(
            &endpoint,
            &key,
            &device_hash,
            &device_name,
            replace_device_id.as_deref(),
        ));
        match res {
            Ok(ActivationResult::Activated {
                token,
                claims,
                active_devices,
                max_devices,
            }) => Ok(MobileActivationResult {
                status: "activated".to_string(),
                token: Some(token),
                license: Some(map_license_status(LicenseStatus::Active(claims))),
                active_devices: active_devices
                    .into_iter()
                    .map(|d| MobileActiveDeviceSlot {
                        device_hash: d.device_hash,
                        device_name: d.device_name,
                        activated_at: d.activated_at,
                    })
                    .collect(),
                max_devices,
                swaps_remaining: 0,
                cooldown_days: 0,
            }),
            Ok(ActivationResult::SlotsFull {
                active_devices,
                max_devices,
                swaps_remaining,
                cooldown_days,
            }) => Ok(MobileActivationResult {
                status: "slots_full".to_string(),
                token: None,
                license: None,
                active_devices: active_devices
                    .into_iter()
                    .map(|d| MobileActiveDeviceSlot {
                        device_hash: d.device_hash,
                        device_name: d.device_name,
                        activated_at: d.activated_at,
                    })
                    .collect(),
                max_devices,
                swaps_remaining,
                cooldown_days,
            }),
            Err(LicenseError::InvalidKey(message)) => Err(MobileError::InvalidInput { message }),
            Err(e) => Err(MobileError::Network {
                message: e.to_string(),
            }),
        }
    }

    pub fn deactivate_license_online(
        &self,
        key: String,
        raw_device_id: String,
    ) -> Result<(), MobileError> {
        let endpoint = license::resolved_activation_endpoint();
        let device_hash = license::hash_external_device_id(&raw_device_id);
        self.runtime
            .block_on(license::deactivate_license_online(
                &endpoint,
                &key,
                &device_hash,
            ))
            .map_err(|e| match e {
                LicenseError::InvalidKey(message) => MobileError::InvalidInput { message },
                other => MobileError::Network {
                    message: other.to_string(),
                },
            })
    }
}

fn map_license_status(status: LicenseStatus) -> MobileLicenseStatus {
    match status {
        LicenseStatus::Active(c) => MobileLicenseStatus {
            state: "active".to_string(),
            tier: match c.tier {
                LicenseTier::Free => "free".to_string(),
                LicenseTier::Pro => "pro".to_string(),
            },
            plan: Some(match c.plan {
                LicensePlan::Monthly => "monthly".to_string(),
                LicensePlan::Yearly => "yearly".to_string(),
                LicensePlan::Lifetime => "lifetime".to_string(),
            }),
            subject: Some(c.sub),
            expires_at: c.expires_at.map(|d| d.to_rfc3339()),
            device_name: c.device_name,
            reason: None,
        },
        LicenseStatus::Expired(c) => MobileLicenseStatus {
            state: "expired".to_string(),
            tier: match c.tier {
                LicenseTier::Free => "free".to_string(),
                LicenseTier::Pro => "pro".to_string(),
            },
            plan: Some(match c.plan {
                LicensePlan::Monthly => "monthly".to_string(),
                LicensePlan::Yearly => "yearly".to_string(),
                LicensePlan::Lifetime => "lifetime".to_string(),
            }),
            subject: Some(c.sub),
            expires_at: c.expires_at.map(|d| d.to_rfc3339()),
            device_name: c.device_name,
            reason: None,
        },
        LicenseStatus::Unlicensed => MobileLicenseStatus {
            state: "unlicensed".to_string(),
            tier: "free".to_string(),
            plan: None,
            subject: None,
            expires_at: None,
            device_name: None,
            reason: None,
        },
        LicenseStatus::Invalid(msg) => MobileLicenseStatus {
            state: "invalid".to_string(),
            tier: "free".to_string(),
            plan: None,
            subject: None,
            expires_at: None,
            device_name: None,
            reason: Some(msg),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mobile_vault_end_to_end_lifecycle_autofill_totp_codes_and_npbak() {
        let dir = std::env::temp_dir().join(format!("mp-mobile-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let vault_path = dir.join("vault.enc");
        let path_str = vault_path.to_string_lossy().to_string();

        let mv = MobileVault::new().expect("new MobileVault");
        assert!(!mv.is_unlocked());
        assert!(matches!(mv.list_accounts(None, None), Err(MobileError::Locked)));

        // Create -> lock -> unlock
        mv.create_vault(path_str.clone(), "MobileMasterPw!1".to_string())
            .expect("create vault");
        assert!(mv.is_unlocked());
        mv.lock_vault();
        assert!(!mv.is_unlocked());
        mv.unlock_vault(path_str.clone(), "MobileMasterPw!1".to_string())
            .expect("unlock vault");
        assert!(mv.is_unlocked());

        // Upsert account with TOTP + backup codes
        mv.upsert_account(
            None,
            MobileAccountInput {
                platform: "Chess.com".to_string(),
                email: "player@chess.com".to_string(),
                password: "Strong!Chess#Pass99".to_string(),
                phone: String::new(),
                notes: "Main chess account".to_string(),
                section: "Games".to_string(),
                totp_secret: "JBSWY3DPEHPK3PXP".to_string(),
                starred: true,
            },
        )
        .expect("upsert");

        let total_codes = mv
            .add_backup_codes(
                "Chess".to_string(),
                vec!["1111-2222".to_string(), "3333-4444".to_string()],
            )
            .expect("add codes");
        assert_eq!(total_codes, 2);

        // Autofill matches both web domain and Android package
        let web_matches = mv
            .autofill_matches(Some("https://www.chess.com/login".to_string()), None)
            .expect("web autofill");
        assert_eq!(web_matches.len(), 1);
        assert_eq!(web_matches[0].platform, "Chess.com");
        assert!(web_matches[0].totp_code.is_some());
        assert_eq!(web_matches[0].backup_codes_count, 2);

        let pkg_matches = mv
            .autofill_matches(None, Some("com.chess".to_string()))
            .expect("pkg autofill");
        assert_eq!(pkg_matches.len(), 1);
        assert_eq!(pkg_matches[0].platform, "Chess.com");

        // Live TOTP
        let live = mv.get_live_totp("Chess.com".to_string()).expect("live totp");
        assert_eq!(live.code.len(), 6);
        assert!(live.remaining_secs <= 30);
        let all_totps = mv.list_live_totps().expect("list totps");
        assert_eq!(all_totps.len(), 1);

        // Use backup code persists removal
        let used = mv
            .use_backup_code("Chess.com".to_string(), 0)
            .expect("use backup code");
        assert_eq!(used, "1111-2222");
        assert_eq!(
            mv.get_backup_codes("Chess.com".to_string()).expect("codes"),
            vec!["3333-4444".to_string()]
        );

        // Export .npbak with separate backup password, delete account, restore & merge
        let npbak = mv
            .export_npbak_bytes(Some("BackupPass!77".to_string()))
            .expect("export npbak");
        assert!(mv.delete_account("Chess.com".to_string()).expect("delete"));
        assert!(mv.list_accounts(None, None).expect("empty").is_empty());

        let stats = mv
            .restore_npbak_bytes(npbak, Some("BackupPass!77".to_string()), true)
            .expect("restore npbak");
        assert_eq!(stats.entries_added, 1);
        let restored = mv.get_account("Chess.com".to_string()).expect("restored");
        assert_eq!(restored.password, "Strong!Chess#Pass99");

        // Audit + password generator
        let audit = mv.run_local_audit().expect("audit");
        assert_eq!(audit.total_entries, 1);
        let gen = mv.generate_password(24, true).expect("gen pw");
        assert_eq!(gen.len(), 24);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
