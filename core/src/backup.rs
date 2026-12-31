use std::collections::hash_map::Entry;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::crypto::{self, Argon2Params, CryptoError, KEY_LEN, SALT_LEN};
use crate::vault::{VaultEntry, VaultError, VaultPayload};

pub const BACKUP_ENVELOPE_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "name", rename_all = "snake_case")]
pub enum BackupScope {
    FullVault,
    Section(String),
    TotpSecrets,
    BackupCodes,
}

impl std::fmt::Display for BackupScope {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FullVault => write!(f, "full_vault"),
            Self::Section(name) => write!(f, "section:{name}"),
            Self::TotpSecrets => write!(f, "totp_secrets"),
            Self::BackupCodes => write!(f, "backup_codes"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum BackupData {
    FullVault(VaultPayload),
    Section(VaultPayload),
    TotpSecrets(HashMap<String, String>),
    BackupCodes(HashMap<String, Vec<String>>),
}

impl Zeroize for BackupData {
    fn zeroize(&mut self) {
        match self {
            Self::FullVault(v) | Self::Section(v) => v.zeroize(),
            Self::TotpSecrets(map) => {
                for (_, mut secret) in map.drain() {
                    secret.zeroize();
                }
            }
            Self::BackupCodes(map) => {
                for (_, mut codes) in map.drain() {
                    for mut code in codes.drain(..) {
                        code.zeroize();
                    }
                }
            }
        }
    }
}

impl Drop for BackupData {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for BackupData {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackupEnvelope {
    pub version: u32,
    pub scope: BackupScope,
    pub created_at: String,
    pub data: BackupData,
}

impl Zeroize for BackupEnvelope {
    fn zeroize(&mut self) {
        self.data.zeroize();
    }
}

impl Drop for BackupEnvelope {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for BackupEnvelope {}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MergeStats {
    pub entries_added: usize,
    pub entries_updated: usize,
    pub entries_skipped: usize,
    pub totp_updated: usize,
    pub totp_skipped: usize,
    pub backup_codes_added: usize,
    pub backup_codes_updated: usize,
    pub backup_codes_skipped: usize,
    pub wallets_added: usize,
    pub wallets_updated: usize,
    pub wallets_skipped: usize,
}

pub fn sanitize_section_name(section: &str) -> String {
    let mut out = String::with_capacity(section.len());
    let mut prev_underscore = false;

    for ch in section.trim().chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' {
            out.push(ch.to_ascii_lowercase());
            prev_underscore = false;
        } else if !prev_underscore {
            out.push('_');
            prev_underscore = true;
        }
    }

    let trimmed = out.trim_matches(['_', '-']);
    if trimmed.is_empty() {
        "uncategorized".to_string()
    } else {
        trimmed.to_string()
    }
}

fn canonical_section(section: &str) -> &str {
    let trimmed = section.trim();
    if trimmed.is_empty() {
        "Uncategorized"
    } else {
        trimmed
    }
}

fn build_envelope(payload: &VaultPayload, scope: BackupScope) -> BackupEnvelope {
    let data = match &scope {
        BackupScope::FullVault => BackupData::FullVault(payload.clone()),
        BackupScope::Section(target) => {
            let target_norm = canonical_section(target);
            let mut scoped = VaultPayload::default();

            for (platform, entry) in &payload.vault {
                if canonical_section(&entry.section).eq_ignore_ascii_case(target_norm) {
                    scoped.vault.insert(platform.clone(), entry.clone());
                    let codes = payload.get_backup_codes_for(platform);
                    if !codes.is_empty() {
                        scoped.backups.insert(platform.clone(), codes);
                    }
                }
            }

            for (sec_name, cfg) in &payload.section_settings.sections {
                if canonical_section(sec_name).eq_ignore_ascii_case(target_norm) {
                    scoped
                        .section_settings
                        .sections
                        .insert(sec_name.clone(), cfg.clone());
                }
            }

            BackupData::Section(scoped)
        }
        BackupScope::TotpSecrets => {
            let secrets: HashMap<String, String> = payload
                .vault
                .iter()
                .filter(|(_, entry)| !entry.totp_secret.trim().is_empty())
                .map(|(platform, entry)| (platform.clone(), entry.totp_secret.clone()))
                .collect();
            BackupData::TotpSecrets(secrets)
        }
        BackupScope::BackupCodes => {
            let mut codes: HashMap<String, Vec<String>> = HashMap::new();
            for (group_key, list, matched_login) in payload.all_backup_code_groups() {
                if list.is_empty() {
                    continue;
                }
                let out_key = matched_login.unwrap_or(group_key);
                let bucket = codes.entry(out_key).or_default();
                for c in list {
                    if !bucket.iter().any(|existing| existing == &c) {
                        bucket.push(c);
                    }
                }
            }
            BackupData::BackupCodes(codes)
        }
    };

    BackupEnvelope {
        version: BACKUP_ENVELOPE_VERSION,
        scope,
        created_at: Utc::now().to_rfc3339(),
        data,
    }
}

async fn write_encrypted_envelope(
    dest_path: &Path,
    envelope: &BackupEnvelope,
    key: &[u8; KEY_LEN],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
) -> Result<(), VaultError> {
    let json = Zeroizing::new(serde_json::to_vec(envelope)?);
    let enc = crypto::encrypt_vault_v3_with_key(&json, key, salt, params)?;
    crate::vault::write_file_atomic_private(dest_path, &enc, false).await?;
    Ok(())
}

fn scope_destination_path(target_dir: &Path, scope: &BackupScope) -> PathBuf {
    match scope {
        BackupScope::FullVault => target_dir.join("full").join("vault_latest.npbak"),
        BackupScope::Section(name) => target_dir
            .join("sections")
            .join(format!("{}.npbak", sanitize_section_name(name))),
        BackupScope::TotpSecrets => target_dir.join("2fa").join("totp_secrets.npbak"),
        BackupScope::BackupCodes => target_dir.join("2fa").join("backup_codes.npbak"),
    }
}

pub async fn export_encrypted_backup(
    target_dir: &Path,
    payload: &VaultPayload,
    scope: BackupScope,
    key: &[u8; KEY_LEN],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
) -> Result<PathBuf, VaultError> {
    let dest_path = scope_destination_path(target_dir, &scope);
    let envelope = build_envelope(payload, scope);
    write_encrypted_envelope(&dest_path, &envelope, key, salt, params).await?;
    Ok(dest_path)
}

pub async fn export_all_granular_backups(
    target_dir: &Path,
    payload: &VaultPayload,
    key: &[u8; KEY_LEN],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
) -> Result<Vec<PathBuf>, VaultError> {
    let mut written = Vec::new();

    written.push(
        export_encrypted_backup(target_dir, payload, BackupScope::FullVault, key, salt, params)
            .await?,
    );

    let mut sections: BTreeSet<String> = BTreeSet::new();
    let mut seen_lower: HashSet<String> = HashSet::new();
    for entry in payload.vault.values() {
        let canon = canonical_section(&entry.section);
        if seen_lower.insert(canon.to_ascii_lowercase()) {
            sections.insert(canon.to_string());
        }
    }

    let mut used_stems: HashSet<String> = HashSet::new();
    for section in sections {
        let base_stem = sanitize_section_name(&section);
        let mut stem = base_stem.clone();
        let mut suffix = 2usize;
        while !used_stems.insert(stem.clone()) {
            stem = format!("{base_stem}_{suffix}");
            suffix += 1;
        }
        let dest_path = target_dir.join("sections").join(format!("{stem}.npbak"));
        let envelope = build_envelope(payload, BackupScope::Section(section));
        write_encrypted_envelope(&dest_path, &envelope, key, salt, params).await?;
        written.push(dest_path);
    }

    written.push(
        export_encrypted_backup(
            target_dir,
            payload,
            BackupScope::TotpSecrets,
            key,
            salt,
            params,
        )
        .await?,
    );

    written.push(
        export_encrypted_backup(
            target_dir,
            payload,
            BackupScope::BackupCodes,
            key,
            salt,
            params,
        )
        .await?,
    );

    Ok(written)
}

pub async fn export_encrypted_backup_with_password(
    target_dir: &Path,
    payload: &VaultPayload,
    scope: BackupScope,
    backup_password: &str,
) -> Result<PathBuf, VaultError> {
    if backup_password.is_empty() {
        return Err(VaultError::WeakPassword(
            "backup password cannot be empty".to_string(),
        ));
    }
    let salt = crypto::generate_salt();
    let params = Argon2Params::default();
    let key = crypto::derive_key_argon2id_with_params(backup_password.as_bytes(), &salt, params)?;
    export_encrypted_backup(target_dir, payload, scope, &key, salt, params).await
}

pub async fn export_all_granular_backups_with_password(
    target_dir: &Path,
    payload: &VaultPayload,
    backup_password: &str,
) -> Result<Vec<PathBuf>, VaultError> {
    if backup_password.is_empty() {
        return Err(VaultError::WeakPassword(
            "backup password cannot be empty".to_string(),
        ));
    }
    let salt = crypto::generate_salt();
    let params = Argon2Params::default();
    let key = crypto::derive_key_argon2id_with_params(backup_password.as_bytes(), &salt, params)?;
    export_all_granular_backups(target_dir, payload, &key, salt, params).await
}

pub fn encode_encrypted_backup(
    payload: &VaultPayload,
    scope: BackupScope,
    key: &[u8; KEY_LEN],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
) -> Result<Vec<u8>, VaultError> {
    let envelope = build_envelope(payload, scope);
    let json = Zeroizing::new(serde_json::to_vec(&envelope)?);
    Ok(crypto::encrypt_vault_v3_with_key(&json, key, salt, params)?)
}

pub fn encode_encrypted_backup_with_password(
    payload: &VaultPayload,
    scope: BackupScope,
    backup_password: &str,
) -> Result<Vec<u8>, VaultError> {
    if backup_password.is_empty() {
        return Err(VaultError::WeakPassword(
            "backup password cannot be empty".to_string(),
        ));
    }
    let salt = crypto::generate_salt();
    let params = Argon2Params::default();
    let key = crypto::derive_key_argon2id_with_params(backup_password.as_bytes(), &salt, params)?;
    encode_encrypted_backup(payload, scope, &key, salt, params)
}

pub fn restore_encrypted_backup_bytes(
    raw: &[u8],
    password: &str,
) -> Result<BackupEnvelope, VaultError> {
    let (plain, _key, _salt, _params) = crypto::decrypt_vault_v3(raw, password.as_bytes())?;
    decode_backup_envelope(plain)
}

pub fn restore_encrypted_backup_bytes_with_key(
    raw: &[u8],
    key: &[u8; KEY_LEN],
) -> Result<BackupEnvelope, VaultError> {
    let (plain, _salt, _params) = crypto::decrypt_vault_v3_with_key(raw, key)?;
    decode_backup_envelope(plain)
}

fn decode_backup_envelope(plain: Zeroizing<Vec<u8>>) -> Result<BackupEnvelope, VaultError> {
    let envelope: BackupEnvelope = serde_json::from_slice(&plain)?;
    if envelope.version != BACKUP_ENVELOPE_VERSION {
        return Err(VaultError::Crypto(CryptoError::InvalidHeader(format!(
            "unsupported backup envelope version: {}",
            envelope.version
        ))));
    }
    Ok(envelope)
}

pub async fn restore_encrypted_backup(
    file_path: &Path,
    password: &str,
) -> Result<BackupEnvelope, VaultError> {
    let raw = tokio::fs::read(file_path).await?;
    restore_encrypted_backup_bytes(&raw, password)
}

pub fn merge_backup_into_vault(
    vault: &mut VaultPayload,
    mut envelope: BackupEnvelope,
    overwrite_existing: bool,
) -> MergeStats {
    let mut stats = MergeStats::default();

    match &mut envelope.data {
        BackupData::FullVault(src) => {
            merge_vault_subset(vault, src, overwrite_existing, true, &mut stats);
        }
        BackupData::Section(src) => {
            merge_vault_subset(vault, src, overwrite_existing, false, &mut stats);
        }
        BackupData::TotpSecrets(secrets) => {
            for (platform, secret) in secrets.drain() {
                if let Some(existing) = vault.vault.get_mut(&platform) {
                    if existing.totp_secret.trim().is_empty() || overwrite_existing {
                        existing.totp_secret = secret;
                        stats.totp_updated += 1;
                    } else {
                        stats.totp_skipped += 1;
                    }
                } else {
                    let mut entry = VaultEntry::default();
                    entry.totp_secret = secret;
                    vault.vault.insert(platform, entry);
                    stats.entries_added += 1;
                    stats.totp_updated += 1;
                }
            }
        }
        BackupData::BackupCodes(codes_map) => {
            for (platform, codes) in codes_map.drain() {
                merge_backup_codes_bucket(vault, platform, codes, overwrite_existing, &mut stats);
            }
        }
    }

    stats
}

fn merge_backup_codes_bucket(
    vault: &mut VaultPayload,
    platform: String,
    codes: Vec<String>,
    overwrite_existing: bool,
    stats: &mut MergeStats,
) {
    if let Some(existing_key) = vault.find_backup_codes_key(&platform) {
        if overwrite_existing {
            vault.backups.insert(existing_key, codes);
            stats.backup_codes_updated += 1;
        } else {
            stats.backup_codes_skipped += 1;
        }
    } else {
        vault.backups.insert(platform, codes);
        stats.backup_codes_added += 1;
    }
}

fn merge_vault_subset(
    vault: &mut VaultPayload,
    src: &mut VaultPayload,
    overwrite_existing: bool,
    include_globals: bool,
    stats: &mut MergeStats,
) {
    for (platform, entry) in src.vault.drain() {
        match vault.vault.entry(platform) {
            Entry::Occupied(mut e) => {
                if overwrite_existing {
                    e.insert(entry);
                    stats.entries_updated += 1;
                } else {
                    stats.entries_skipped += 1;
                }
            }
            Entry::Vacant(e) => {
                e.insert(entry);
                stats.entries_added += 1;
            }
        }
    }

    for (platform, codes) in src.backups.drain() {
        merge_backup_codes_bucket(vault, platform, codes, overwrite_existing, stats);
    }

    for (sec_name, cfg) in src.section_settings.sections.drain() {
        if overwrite_existing || !vault.section_settings.sections.contains_key(&sec_name) {
            vault.section_settings.sections.insert(sec_name, cfg);
        }
    }

    if include_globals {
        for cat in src.categories.drain(..) {
            vault.add_category(&cat);
        }

        if src.email_sync.is_some() && (overwrite_existing || vault.email_sync.is_none()) {
            vault.email_sync = src.email_sync.take();
        }

        for sf in src.safe_files.drain(..) {
            if let Some(existing) = vault.safe_files.iter_mut().find(|f| f.id == sf.id) {
                if overwrite_existing {
                    *existing = sf;
                }
            } else {
                vault.safe_files.push(sf);
            }
        }
        if src.section_settings.theme.is_some()
            && (overwrite_existing || vault.section_settings.theme.is_none())
        {
            vault.section_settings.theme = src.section_settings.theme.take();
        }
        if src.section_settings.custom_font.is_some()
            && (overwrite_existing || vault.section_settings.custom_font.is_none())
        {
            vault.section_settings.custom_font = src.section_settings.custom_font.take();
        }
        if src.section_settings.auto_lock_time.is_some()
            && (overwrite_existing || vault.section_settings.auto_lock_time.is_none())
        {
            vault.section_settings.auto_lock_time = src.section_settings.auto_lock_time.take();
        }

        for wallet in src.wallets.drain(..) {
            if let Some(existing) = vault.wallets.iter_mut().find(|w| w.id == wallet.id) {
                if overwrite_existing {
                    *existing = wallet;
                    stats.wallets_updated += 1;
                } else {
                    stats.wallets_skipped += 1;
                }
            } else {
                vault.wallets.push(wallet);
                stats.wallets_added += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::{SectionConfig, Wallet};

    fn sample_payload() -> VaultPayload {
        let mut payload = VaultPayload::default();

        let mut gh = VaultEntry::default();
        gh.email = "dev@example.com".to_string();
        gh.password = "StrongDevPassword!1".to_string();
        gh.section = "Work / Dev".to_string();
        gh.totp_secret = "JBSWY3DPEHPK3PXP".to_string();
        payload.vault.insert("GitHub".to_string(), gh);

        let mut bank = VaultEntry::default();
        bank.email = "me@example.com".to_string();
        bank.password = "StrongBankPassword!2".to_string();
        bank.section = "Finance".to_string();
        bank.totp_secret = "GEZDGNBVGY3TQOJQ".to_string();
        payload.vault.insert("Bank".to_string(), bank);

        let mut misc = VaultEntry::default();
        misc.email = "misc@example.com".to_string();
        misc.password = "StrongMiscPassword!3".to_string();
        payload.vault.insert("MiscSite".to_string(), misc);

        payload.backups.insert(
            "GitHub".to_string(),
            vec!["1111-2222".to_string(), "3333-4444".to_string()],
        );
        payload
            .backups
            .insert("Bank".to_string(), vec!["9999-8888".to_string()]);

        payload.section_settings.sections.insert(
            "Finance".to_string(),
            SectionConfig {
                color: "#00ff00".to_string(),
                starred: true,
                pinned: false,
                order: Some(1),
            },
        );

        let mut wallet = Wallet::default();
        wallet.id = "W1".to_string();
        wallet.wallet_type = "CRYPTO".to_string();
        wallet.name = "Ledger".to_string();
        payload.wallets.push(wallet);

        payload
    }

    #[test]
    fn sanitizes_section_names_safely() {
        assert_eq!(sanitize_section_name("Work / Dev"), "work_dev");
        assert_eq!(sanitize_section_name("../etc/passwd"), "etc_passwd");
        assert_eq!(sanitize_section_name("   "), "uncategorized");
        assert_eq!(sanitize_section_name("My-Section_01"), "my-section_01");
    }

    #[tokio::test]
    async fn export_all_granular_backups_and_restore_roundtrip() {
        let dir = std::env::temp_dir().join(format!("mp-backup-test-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;

        let password = "backup-master-password";
        let salt = crypto::generate_salt();
        let params = Argon2Params {
            m_cost: 8192,
            t_cost: 1,
            p_cost: 1,
        };
        let key = crypto::derive_key_argon2id_with_params(password.as_bytes(), &salt, params)
            .expect("derive");
        let payload = sample_payload();

        let files = export_all_granular_backups(&dir, &payload, &key, salt, params)
            .await
            .expect("export all");

        // full + 3 sections (Finance, Uncategorized, Work / Dev) + totp + codes = 6 files
        assert_eq!(files.len(), 6);
        assert!(dir.join("full/vault_latest.npbak").exists());
        assert!(dir.join("sections/finance.npbak").exists());
        assert!(dir.join("sections/work_dev.npbak").exists());
        assert!(dir.join("sections/uncategorized.npbak").exists());
        assert!(dir.join("2fa/totp_secrets.npbak").exists());
        assert!(dir.join("2fa/backup_codes.npbak").exists());

        // Verify NPV3 format on disk and confirm no plaintext secrets leak into .npbak bytes
        let raw_full = tokio::fs::read(dir.join("full/vault_latest.npbak"))
            .await
            .expect("read");
        assert!(crypto::is_v3_vault(&raw_full));

        let raw_totp = tokio::fs::read(dir.join("2fa/totp_secrets.npbak"))
            .await
            .expect("read totp");
        let raw_codes = tokio::fs::read(dir.join("2fa/backup_codes.npbak"))
            .await
            .expect("read codes");
        for (label, raw) in [
            ("full", &raw_full),
            ("totp", &raw_totp),
            ("codes", &raw_codes),
        ] {
            assert!(crypto::is_v3_vault(raw), "{label} must be NPV3");
            for secret in [
                b"StrongDevPassword!1".as_slice(),
                b"StrongBankPassword!2".as_slice(),
                b"JBSWY3DPEHPK3PXP".as_slice(),
                b"1111-2222".as_slice(),
            ] {
                assert!(
                    !raw.windows(secret.len()).any(|w| w == secret),
                    "{label} backup leaked plaintext secret"
                );
            }
        }

        // Restore section snapshot
        let env_fin = restore_encrypted_backup(&dir.join("sections/finance.npbak"), password)
            .await
            .expect("restore finance");
        assert_eq!(env_fin.version, BACKUP_ENVELOPE_VERSION);
        assert_eq!(env_fin.scope, BackupScope::Section("Finance".to_string()));
        match &env_fin.data {
            BackupData::Section(v) => {
                assert_eq!(v.vault.len(), 1);
                assert!(v.vault.contains_key("Bank"));
                assert!(v.backups.contains_key("Bank"));
                assert!(!v.backups.contains_key("GitHub"));
            }
            other => panic!("unexpected data variant: {other:?}"),
        }

        // Wrong password fails
        assert!(
            restore_encrypted_backup(&dir.join("2fa/totp_secrets.npbak"), "wrong-pw")
                .await
                .is_err()
        );

        // Merge non-overwriting vs overwriting
        let mut target = VaultPayload::default();
        let mut old_bank = VaultEntry::default();
        old_bank.email = "old@example.com".to_string();
        old_bank.password = "OldPassword".to_string();
        target.vault.insert("Bank".to_string(), old_bank);

        let stats_skip = merge_backup_into_vault(&mut target, env_fin.clone(), false);
        assert_eq!(stats_skip.entries_skipped, 1);
        assert_eq!(stats_skip.backup_codes_added, 1);
        assert_eq!(target.vault["Bank"].password, "OldPassword");

        let stats_over = merge_backup_into_vault(&mut target, env_fin, true);
        assert_eq!(stats_over.entries_updated, 1);
        assert_eq!(stats_over.backup_codes_updated, 1);
        assert_eq!(target.vault["Bank"].password, "StrongBankPassword!2");

        // Restore & merge TOTP secrets into empty vault
        let env_totp = restore_encrypted_backup(&dir.join("2fa/totp_secrets.npbak"), password)
            .await
            .expect("restore totp");
        let mut totp_target = VaultPayload::default();
        totp_target
            .vault
            .insert("GitHub".to_string(), VaultEntry::default());
        let totp_stats = merge_backup_into_vault(&mut totp_target, env_totp, false);
        assert_eq!(totp_stats.totp_updated, 2);
        assert_eq!(totp_stats.entries_added, 1); // Bank created, GitHub updated
        assert_eq!(totp_target.vault["GitHub"].totp_secret, "JBSWY3DPEHPK3PXP");
        assert_eq!(totp_target.vault["Bank"].totp_secret, "GEZDGNBVGY3TQOJQ");

        // Restore & merge backup codes
        let env_codes = restore_encrypted_backup(&dir.join("2fa/backup_codes.npbak"), password)
            .await
            .expect("restore codes");
        let mut codes_target = VaultPayload::default();
        let codes_stats = merge_backup_into_vault(&mut codes_target, env_codes, false);
        assert_eq!(codes_stats.backup_codes_added, 2);
        assert_eq!(codes_target.backups["GitHub"].len(), 2);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn export_with_separate_backup_password_roundtrip() {
        let dir = std::env::temp_dir().join(format!("mp-backup-sep-pw-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;

        let payload = sample_payload();
        let vault_pw = "vault-master-password";
        let custom_pw = "separate-backup-passphrase";

        let path = export_encrypted_backup_with_password(
            &dir,
            &payload,
            BackupScope::FullVault,
            custom_pw,
        )
        .await
        .expect("export with separate password");
        assert!(path.exists());

        // Vault password must NOT decrypt backup encrypted with separate password
        assert!(restore_encrypted_backup(&path, vault_pw).await.is_err());

        // Separate backup password decrypts cleanly
        let env = restore_encrypted_backup(&path, custom_pw)
            .await
            .expect("restore with separate password");
        assert_eq!(env.scope, BackupScope::FullVault);

        let all_dir = dir.join("granular");
        let files = export_all_granular_backups_with_password(&all_dir, &payload, custom_pw)
            .await
            .expect("granular with separate password");
        assert_eq!(files.len(), 6);
        let env_totp = restore_encrypted_backup(&all_dir.join("2fa/totp_secrets.npbak"), custom_pw)
            .await
            .expect("restore totp with separate password");
        assert_eq!(env_totp.scope, BackupScope::TotpSecrets);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn full_vault_restore_preserves_categories_email_sync_safe_files_and_fuzzy_codes() {
        use crate::vault::{EmailSyncConfig, SafeFileMeta};

        let mut src = VaultPayload::default();
        src.add_category("Cloud");
        src.add_category("Finance");

        let mut chess = VaultEntry::default();
        chess.section = "Gaming".to_string();
        chess.password = "chess-pw".to_string();
        chess.backup_codes = vec!["per-entry-code-1".to_string()];
        src.vault.insert("Chess.com".to_string(), chess);
        // Fuzzy-keyed top-level backup bucket ("Chess" for "Chess.com")
        src.backups
            .insert("Chess".to_string(), vec!["top-level-code-1".to_string()]);

        // Case-variant section names should deduplicate to 1 section file
        let mut g2 = VaultEntry::default();
        g2.section = "gaming".to_string();
        g2.password = "steam-pw".to_string();
        src.vault.insert("Steam".to_string(), g2);

        src.email_sync = Some(EmailSyncConfig {
            host: "imap.gmail.com".to_string(),
            port: 993,
            email: "me@gmail.com".to_string(),
            mailbox: "NorythmPasswd".to_string(),
            app_password: None,
        });
        src.safe_files.push(SafeFileMeta {
            id: "deadbeef01".to_string(),
            original_name: "passport.pdf".to_string(),
            size_bytes: 1234,
            sha256: "a".repeat(64),
            added_at: "2026-12-29T00:00:00Z".to_string(),
            notes: "ID".to_string(),
        });

        // 1. Section export includes both fuzzy top-level + per-entry backup codes
        let sec_env = build_envelope(&src, BackupScope::Section("Gaming".to_string()));
        if let BackupData::Section(ref sec_payload) = sec_env.data {
            let codes = sec_payload.backups.get("Chess.com").expect("chess codes");
            assert!(codes.contains(&"top-level-code-1".to_string()));
            assert!(codes.contains(&"per-entry-code-1".to_string()));
        } else {
            panic!("expected Section data");
        }

        // 2. BackupCodes export captures per-entry + top-level codes
        let codes_env = build_envelope(&src, BackupScope::BackupCodes);
        if let BackupData::BackupCodes(ref map) = codes_env.data {
            let codes = map.get("Chess.com").expect("chess.com codes");
            assert!(codes.contains(&"top-level-code-1".to_string()));
            assert!(codes.contains(&"per-entry-code-1".to_string()));
        } else {
            panic!("expected BackupCodes data");
        }

        // 3. FullVault restore preserves categories, email_sync, safe_files, and doesn't split fuzzy keys
        let mut dest = VaultPayload::default();
        dest.backups
            .insert("Chess.com".to_string(), vec!["old-code".to_string()]);
        let full_env = build_envelope(&src, BackupScope::FullVault);
        merge_backup_into_vault(&mut dest, full_env, true);

        assert!(dest.categories.iter().any(|c| c == "Cloud"));
        assert!(dest.categories.iter().any(|c| c == "Finance"));
        assert_eq!(
            dest.email_sync.as_ref().map(|e| e.email.as_str()),
            Some("me@gmail.com")
        );
        assert_eq!(dest.safe_files.len(), 1);
        assert_eq!(dest.safe_files[0].id, "deadbeef01");
        assert_eq!(dest.backups.len(), 1, "fuzzy backup keys must not split into duplicate buckets");

        // 4. Case-insensitive section deduplication produces 1 Gaming file, not 2
        let dir = std::env::temp_dir().join(format!(
            "mp-backup-dedup-sec-{}-{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        let files = export_all_granular_backups_with_password(&dir, &src, "backup-pass-123")
            .await
            .expect("granular export");
        // full + 1 deduplicated section (Gaming) + totp + backup_codes = 4 files
        assert_eq!(files.len(), 4);
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
