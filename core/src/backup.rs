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
                    if let Some(codes) = payload.backups.get(platform) {
                        scoped.backups.insert(platform.clone(), codes.clone());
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
            let codes: HashMap<String, Vec<String>> = payload
                .backups
                .iter()
                .filter(|(_, list)| !list.is_empty())
                .map(|(platform, list)| (platform.clone(), list.clone()))
                .collect();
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
    use tokio::io::AsyncWriteExt;

    let json = Zeroizing::new(serde_json::to_vec(envelope)?);
    let enc = crypto::encrypt_vault_v3_with_key(&json, key, salt, params)?;

    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    let tmp_path = match dest_path.file_name() {
        Some(name) => {
            let mut tmp_name = name.to_os_string();
            tmp_name.push(".tmp");
            dest_path.with_file_name(tmp_name)
        }
        None => dest_path.with_extension("tmp"),
    };

    let mut file = tokio::fs::File::create(&tmp_path).await?;
    file.write_all(&enc).await?;
    file.sync_all().await?;
    drop(file);

    tokio::fs::rename(&tmp_path, dest_path).await?;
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
    for entry in payload.vault.values() {
        sections.insert(canonical_section(&entry.section).to_string());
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
    decode_backup_envelope(&plain)
}

pub fn restore_encrypted_backup_bytes_with_key(
    raw: &[u8],
    key: &[u8; KEY_LEN],
) -> Result<BackupEnvelope, VaultError> {
    let (plain, _salt, _params) = crypto::decrypt_vault_v3_with_key(raw, key)?;
    decode_backup_envelope(&plain)
}

fn decode_backup_envelope(plain: &[u8]) -> Result<BackupEnvelope, VaultError> {
    let plain = Zeroizing::new(plain.to_vec());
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
                match vault.backups.entry(platform) {
                    Entry::Occupied(mut e) => {
                        if overwrite_existing {
                            e.insert(codes);
                            stats.backup_codes_updated += 1;
                        } else {
                            stats.backup_codes_skipped += 1;
                        }
                    }
                    Entry::Vacant(e) => {
                        e.insert(codes);
                        stats.backup_codes_added += 1;
                    }
                }
            }
        }
    }

    stats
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
        match vault.backups.entry(platform) {
            Entry::Occupied(mut e) => {
                if overwrite_existing {
                    e.insert(codes);
                    stats.backup_codes_updated += 1;
                } else {
                    stats.backup_codes_skipped += 1;
                }
            }
            Entry::Vacant(e) => {
                e.insert(codes);
                stats.backup_codes_added += 1;
            }
        }
    }

    for (sec_name, cfg) in src.section_settings.sections.drain() {
        if overwrite_existing || !vault.section_settings.sections.contains_key(&sec_name) {
            vault.section_settings.sections.insert(sec_name, cfg);
        }
    }

    if include_globals {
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
}
