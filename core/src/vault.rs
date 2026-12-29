use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rand::{rngs::OsRng, RngCore};
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::crypto::{self, Argon2Params, MasterKey, KEY_LEN, SALT_LEN};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct VaultEntry {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub phone: String,
    #[serde(default)]
    pub notes: String,
    #[serde(default)]
    pub section: String,
    #[serde(default)]
    pub color: String,
    #[serde(rename = "customFields", default)]
    pub custom_fields: Vec<CustomField>,
    #[serde(rename = "totpSecret", default)]
    pub totp_secret: String,
    #[serde(default)]
    pub starred: bool,
    #[serde(rename = "lastModified", default)]
    pub last_modified: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct CustomField {
    #[serde(default)]
    pub key: String,
    #[serde(default)]
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct WalletField {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub value: String,
    #[serde(rename = "isSecret", default)]
    pub is_secret: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct Wallet {
    #[serde(default)]
    pub id: String,
    #[serde(rename = "type", default)]
    pub wallet_type: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub fields: Vec<WalletField>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct SafeFileMeta {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub original_name: String,
    #[serde(default)]
    pub size_bytes: u64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub added_at: String,
    #[serde(default)]
    pub notes: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SectionConfig {
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub order: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SectionSettings {
    #[serde(default)]
    pub theme: Option<serde_json::Value>,
    #[serde(rename = "customFont", default)]
    pub custom_font: Option<String>,
    #[serde(rename = "autoLockTime", default)]
    pub auto_lock_time: Option<u64>,
    #[serde(flatten)]
    pub sections: HashMap<String, SectionConfig>,
}

impl Zeroize for SectionSettings {
    fn zeroize(&mut self) {
        if let Some(mut font) = self.custom_font.take() {
            font.zeroize();
        }
        self.sections.clear();
    }
}

impl Drop for SectionSettings {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for SectionSettings {}

fn map_or_legacy_array<'de, D, V>(d: D) -> Result<HashMap<String, V>, D::Error>
where
    D: Deserializer<'de>,
    V: DeserializeOwned,
{
    let v = serde_json::Value::deserialize(d)?;
    match v {
        serde_json::Value::Object(m) => m
            .into_iter()
            .map(|(k, v)| serde_json::from_value(v).map(|val| (k, val)).map_err(serde::de::Error::custom))
            .collect(),
        serde_json::Value::Array(_) | serde_json::Value::Null => Ok(HashMap::new()),
        other => Err(serde::de::Error::custom(format!(
            "expected map, array, or null, got {other}"
        ))),
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct VaultPayload {
    #[serde(deserialize_with = "map_or_legacy_array", default)]
    pub vault: HashMap<String, VaultEntry>,
    #[serde(default)]
    pub backups: HashMap<String, Vec<String>>,
    #[serde(rename = "sectionSettings", default)]
    pub section_settings: SectionSettings,
    #[serde(default)]
    pub wallets: Vec<Wallet>,
    #[serde(default)]
    pub safe_files: Vec<SafeFileMeta>,
}

impl VaultPayload {
    pub fn add_wallet(&mut self, mut wallet: Wallet) -> String {
        if wallet.id.trim().is_empty() {
            let mut rnd = [0u8; 8];
            OsRng.fill_bytes(&mut rnd);
            wallet.id = format!("WALLET_{}", hex::encode_upper(rnd));
        }
        let id = wallet.id.clone();
        if let Some(existing) = self.wallets.iter_mut().find(|w| w.id == id) {
            *existing = wallet;
        } else {
            self.wallets.push(wallet);
        }
        id
    }

    pub fn get_wallet(&self, id_or_name: &str) -> Option<&Wallet> {
        let q = id_or_name.trim();
        self.wallets
            .iter()
            .find(|w| w.id == q)
            .or_else(|| {
                self.wallets
                    .iter()
                    .find(|w| w.id.eq_ignore_ascii_case(q) || w.name.eq_ignore_ascii_case(q))
            })
    }

    pub fn remove_wallet(&mut self, id_or_name: &str) -> Option<Wallet> {
        let q = id_or_name.trim();
        let idx = self
            .wallets
            .iter()
            .position(|w| w.id == q)
            .or_else(|| {
                self.wallets
                    .iter()
                    .position(|w| w.id.eq_ignore_ascii_case(q) || w.name.eq_ignore_ascii_case(q))
            })?;
        Some(self.wallets.remove(idx))
    }
}

impl Zeroize for VaultPayload {
    fn zeroize(&mut self) {
        for (_, mut entry) in self.vault.drain() {
            entry.zeroize();
        }
        for (_, mut codes) in self.backups.drain() {
            for mut code in codes.drain(..) {
                code.zeroize();
            }
        }
        self.wallets.zeroize();
        self.safe_files.zeroize();
        self.section_settings.zeroize();
    }
}

impl Drop for VaultPayload {
    fn drop(&mut self) {
        self.zeroize();
    }
}

impl ZeroizeOnDrop for VaultPayload {}

#[derive(Debug)]
pub enum VaultError {
    Io(std::io::Error),
    Crypto(crypto::CryptoError),
    Json(serde_json::Error),
    WeakPassword(String),
    Safe(String),
    AlreadyExists(PathBuf),
}

impl std::fmt::Display for VaultError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "vault I/O error: {e}"),
            Self::Crypto(e) => write!(f, "vault crypto error: {e}"),
            Self::Json(e) => write!(f, "vault JSON error: {e}"),
            Self::WeakPassword(e) => write!(f, "weak password: {e}"),
            Self::Safe(e) => write!(f, "digital safe error: {e}"),
            Self::AlreadyExists(p) => write!(f, "vault already exists at {}", p.display()),
        }
    }
}

impl std::error::Error for VaultError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Crypto(e) => Some(e),
            Self::Json(e) => Some(e),
            Self::WeakPassword(_) | Self::Safe(_) | Self::AlreadyExists(_) => None,
        }
    }
}

impl From<std::io::Error> for VaultError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<crypto::CryptoError> for VaultError {
    fn from(e: crypto::CryptoError) -> Self {
        Self::Crypto(e)
    }
}

impl From<serde_json::Error> for VaultError {
    fn from(e: serde_json::Error) -> Self {
        Self::Json(e)
    }
}

#[derive(Debug)]
pub struct LoadedVault {
    pub payload: VaultPayload,
    pub key: MasterKey,
    pub salt: [u8; SALT_LEN],
    pub params: Argon2Params,
    pub upgraded: bool,
}

fn parse_vault_payload(plain: &[u8]) -> Result<VaultPayload, VaultError> {
    if serde_json::from_slice::<Vec<serde_json::Value>>(plain).is_ok() {
        return Ok(VaultPayload::default());
    }
    Ok(serde_json::from_slice(plain)?)
}

pub async fn load_vault(path: &Path, key: &[u8]) -> Result<VaultPayload, VaultError> {
    debug_assert_eq!(key.len(), KEY_LEN);
    let raw = tokio::fs::read(path).await?;
    let plain = if crypto::is_v3_vault(&raw) {
        crypto::decrypt_vault_v3_with_key(&raw, key)?.0
    } else {
        crypto::decrypt_vault_data(key, &raw)?
    };
    parse_vault_payload(&plain)
}

pub async fn load_vault_with_password(
    path: &Path,
    password: &str,
    legacy_salt: Option<&[u8]>,
) -> Result<LoadedVault, VaultError> {
    let raw = tokio::fs::read(path).await?;
    if crypto::is_v3_vault(&raw) {
        let (plain, key, salt, params) = crypto::decrypt_vault_v3(&raw, password.as_bytes())?;
        let payload = parse_vault_payload(&plain)?;
        return Ok(LoadedVault {
            payload,
            key,
            salt,
            params,
            upgraded: false,
        });
    }

    let ext_salt = legacy_salt.unwrap_or(&[]);
    let (plain, v2_key, _) = crypto::decrypt_vault_dual_kdf(password.as_bytes(), ext_salt, &raw)?;
    let payload = parse_vault_payload(&plain)?;
    let params = Argon2Params::default();

    let (salt, key) = if ext_salt.len() == SALT_LEN {
        let mut s = [0u8; SALT_LEN];
        s.copy_from_slice(ext_salt);
        (s, v2_key)
    } else {
        let s = crypto::generate_salt();
        let k = crypto::derive_key_argon2id_with_params(password.as_bytes(), &s, params)?;
        (s, k)
    };

    Ok(LoadedVault {
        payload,
        key,
        salt,
        params,
        upgraded: true,
    })
}

pub async fn save_vault(
    path: &Path,
    key: &[u8],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
    payload: &VaultPayload,
) -> Result<(), VaultError> {
    use tokio::io::AsyncWriteExt;

    debug_assert_eq!(key.len(), KEY_LEN);
    let json = serde_json::to_vec(payload)?;
    let enc = crypto::encrypt_vault_v3_with_key(&json, key, salt, params)?;
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    let tmp_path = match path.file_name() {
        Some(name) => {
            let mut tmp_name = name.to_os_string();
            tmp_name.push(".tmp");
            path.with_file_name(tmp_name)
        }
        None => path.with_extension("tmp"),
    };

    let mut file = tokio::fs::File::create(&tmp_path).await?;
    file.write_all(&enc).await?;
    file.sync_all().await?;
    drop(file);

    tokio::fs::rename(&tmp_path, path).await?;
    Ok(())
}

/// Create a brand-new NPV3 vault at `path`. Refuses to overwrite if a file already exists.
pub async fn create_new_vault(path: &Path, password: &str) -> Result<LoadedVault, VaultError> {
    if tokio::fs::try_exists(path).await? {
        return Err(VaultError::AlreadyExists(path.to_path_buf()));
    }
    if password.is_empty() {
        return Err(VaultError::WeakPassword(
            "master password cannot be empty".to_string(),
        ));
    }

    let salt = crypto::generate_salt();
    let params = Argon2Params::default();
    let key = crypto::derive_key_argon2id_with_params(password.as_bytes(), &salt, params)?;
    let payload = VaultPayload::default();
    save_vault(path, key.as_ref(), salt, params, &payload).await?;

    Ok(LoadedVault {
        payload,
        key,
        salt,
        params,
        upgraded: false,
    })
}

pub type PasswordChangeResult = (
    VaultPayload,
    Zeroizing<[u8; KEY_LEN]>,
    [u8; SALT_LEN],
    Argon2Params,
);

/// Rotate the master password for an existing vault:
/// 1. Validates `new_password` (>= 8 chars).
/// 2. Verifies `current_password` by decrypting `vault_path`.
/// 3. Derives a brand-new NPV3 Argon2id key with a fresh 16-byte `OsRng` salt.
/// 4. Re-encrypts every file in `payload.safe_files` to `.tmp` (verifying SHA-256) and
///    aborts + cleans up `.tmp` files before modifying any live `.npsafe` or `vault.enc` on error.
/// 5. Atomically renames all `.npsafe` files, then atomically saves `vault.enc` in NPV3.
pub async fn change_master_password(
    vault_path: &Path,
    current_password: &str,
    new_password: &str,
    legacy_salt: Option<&[u8]>,
) -> Result<PasswordChangeResult, VaultError> {
    use tokio::io::AsyncWriteExt;

    if new_password.is_empty() || new_password.chars().count() < 8 {
        return Err(VaultError::WeakPassword(
            "new master password must be at least 8 characters".to_string(),
        ));
    }

    let loaded = load_vault_with_password(vault_path, current_password, legacy_salt).await?;

    let new_salt = crypto::generate_salt();
    let new_params = Argon2Params::default();
    let new_key =
        crypto::derive_key_argon2id_with_params(new_password.as_bytes(), &new_salt, new_params)?;

    let vault_dir = vault_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    // Stage all safe file re-encryptions to .tmp first; roll back on any failure.
    let mut staged_renames: Vec<(PathBuf, PathBuf)> =
        Vec::with_capacity(loaded.payload.safe_files.len());

    let stage_result: Result<(), VaultError> = async {
        for meta in &loaded.payload.safe_files {
            let dest_path = crate::safe::safe_file_path(vault_dir, &meta.id)
                .map_err(|e| VaultError::Safe(e.to_string()))?;
            let plaintext = crate::safe::read_safe_file(vault_dir, meta, &loaded.key)
                .await
                .map_err(|e| VaultError::Safe(e.to_string()))?;

            let encrypted = crypto::encrypt_vault_v3_with_key(
                plaintext.as_slice(),
                new_key.as_ref(),
                new_salt,
                new_params,
            )?;

            let tmp_path = match dest_path.file_name() {
                Some(name) => {
                    let mut tmp_name = name.to_os_string();
                    tmp_name.push(".tmp");
                    dest_path.with_file_name(tmp_name)
                }
                None => dest_path.with_extension("tmp"),
            };

            let mut file = tokio::fs::File::create(&tmp_path).await?;
            file.write_all(&encrypted).await?;
            file.sync_all().await?;
            drop(file);

            staged_renames.push((tmp_path, dest_path));
        }
        Ok(())
    }
    .await;

    if let Err(err) = stage_result {
        for (tmp_path, _) in staged_renames {
            let _ = tokio::fs::remove_file(&tmp_path).await;
        }
        return Err(err);
    }

    for (tmp_path, dest_path) in staged_renames {
        tokio::fs::rename(&tmp_path, &dest_path).await?;
    }

    save_vault(
        vault_path,
        new_key.as_ref(),
        new_salt,
        new_params,
        &loaded.payload,
    )
    .await?;

    Ok((loaded.payload, new_key, new_salt, new_params))
}

pub fn user_data_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(base) = directories::BaseDirs::new().map(|b| b.config_dir().to_path_buf()) {
        for name in [
            "norythmpasswd",
            "NorythmPasswd",
            "masterpasswd",
            "MasterPasswd",
            "master-vault",
            "Master Vault",
            "mastervault",
        ] {
            out.push(base.join(name));
        }
    }
    out
}

fn settings_vault_path() -> Option<PathBuf> {
    for dir in user_data_dirs() {
        let p = dir.join("settings.json");
        if let Ok(s) = std::fs::read_to_string(&p) {
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) {
                if let Some(vp) = v.get("vaultPath").and_then(|x| x.as_str()) {
                    if !vp.is_empty() {
                        let pb = PathBuf::from(vp);
                        if pb.exists() {
                            return Some(pb);
                        }
                    }
                }
            }
        }
    }
    None
}

pub fn default_save_dir() -> PathBuf {
    if let Some(p) =
        directories::ProjectDirs::from("com", "norythm", "norythmpasswd")
            .map(|p| p.config_dir().to_path_buf())
    {
        if !p.exists() {
            if let Some(mp) = directories::ProjectDirs::from("com", "norythm", "masterpasswd")
                .map(|p| p.config_dir().to_path_buf())
            {
                if mp.exists() {
                    return mp;
                }
            }
        }
        return p;
    }
    directories::BaseDirs::new()
        .map(|b| {
            let np = b.config_dir().to_path_buf().join("norythmpasswd");
            let mp = b.config_dir().to_path_buf().join("masterpasswd");
            if mp.exists() && !np.exists() {
                mp
            } else {
                np
            }
        })
        .unwrap_or_else(|| PathBuf::from("norythmpasswd"))
}

pub fn legacy_vault_dirs() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let native = default_save_dir();
    if native.exists() {
        out.push(native);
    }
    if let Some(p) = settings_vault_path() {
        if !out.contains(&p) {
            out.push(p);
        }
    }
    if let Some(base) = directories::BaseDirs::new() {
        for name in ["norythmpasswd", "masterpasswd"] {
            let data_dir = base.data_local_dir().join(name);
            if data_dir.exists() && !out.contains(&data_dir) {
                out.push(data_dir);
            }
        }
        let hv = base.home_dir().join("Vaults");
        if hv.exists() && !out.contains(&hv) {
            out.push(hv);
        }
    }
    for ud in user_data_dirs() {
        let v = ud.join("Vaults");
        if v.exists() {
            out.push(v);
        }
    }
    out
}

pub fn find_vault_file() -> Option<PathBuf> {
    legacy_vault_dirs()
        .into_iter()
        .map(|d| d.join("vault.enc"))
        .find(|p| p.exists())
}

pub fn read_salt(vault_dir: &Path) -> Option<String> {
    let mut candidates = vec![vault_dir.join("security_cfg.json")];
    for ud in user_data_dirs() {
        candidates.push(ud.join(".sysconfig"));
        candidates.push(ud.join("security_cfg.json"));
    }
    for c in candidates {
        if let Ok(s) = std::fs::read_to_string(&c) {
            let parsed = crypto::decode_sys_config(&s)
                .or_else(|| serde_json::from_str(&s).ok());
            if let Some(v) = parsed {
                if let Some(salt) = v.get("salt").and_then(|x| x.as_str()) {
                    return Some(salt.to_string());
                }
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_payload() -> VaultPayload {
        let mut entry = VaultEntry::default();
        entry.email = "user@example.com".to_string();
        entry.password = "s3cret!".to_string();
        entry.notes = "notes here".to_string();
        entry.section = "Work".to_string();
        entry.starred = true;
        entry.last_modified = "2026-01-01T00:00:00Z".to_string();
        entry.custom_fields = vec![CustomField {
            key: "PIN".to_string(),
            value: "1234".to_string(),
        }];

        let mut vault = HashMap::new();
        vault.insert("GitHub".to_string(), entry);

        let mut backups = HashMap::new();
        backups.insert(
            "GitHub".to_string(),
            vec!["code-1".to_string(), "code-2".to_string()],
        );

        let mut wallet = Wallet::default();
        wallet.id = "WALLET_1".to_string();
        wallet.wallet_type = "CRYPTO".to_string();
        wallet.name = "Cold".to_string();
        wallet.fields = vec![WalletField {
            name: "Address".to_string(),
            value: "0xabc".to_string(),
            is_secret: false,
        }];

        let mut payload = VaultPayload::default();
        payload.vault = vault;
        payload.backups = backups;
        payload.wallets = vec![wallet];
        payload
    }

    #[test]
    fn serialize_encrypt_decrypt_deserialize_roundtrip() {
        let key = crypto::derive_key(b"test-master-password", b"test-salt").expect("derive");
        let payload = mock_payload();

        let json = serde_json::to_vec(&payload).expect("serialize");
        let enc = crypto::encrypt_vault_data(key.as_ref(), &json).expect("encrypt");
        let dec = crypto::decrypt_vault_data(key.as_ref(), &enc).expect("decrypt");
        let back: VaultPayload = serde_json::from_slice(&dec).expect("deserialize");

        assert_eq!(back, payload);
        assert_eq!(back.vault["GitHub"].password, "s3cret!");
        assert_eq!(back.vault["GitHub"].custom_fields[0].key, "PIN");
        assert_eq!(back.backups["GitHub"].len(), 2);
    }

    #[test]
    fn legacy_empty_array_vault_field_parses() {
        let v: VaultPayload =
            serde_json::from_str(r#"{"vault":[],"backups":{},"sectionSettings":{}}"#)
                .expect("legacy init payload");
        assert!(v.vault.is_empty());
    }

    #[test]
    fn sparse_entry_defaults() {
        let v: VaultPayload =
            serde_json::from_str(r#"{"vault":{"X":{"email":"","password":""}}}"#).expect("sparse");
        assert_eq!(v.vault["X"].phone, "");
        assert!(!v.vault["X"].starred);
    }

    #[tokio::test]
    async fn load_save_file_roundtrip() {
        let dir = std::env::temp_dir().join(format!("mp-test-v3-{}", std::process::id()));
        let path = dir.join("vault.enc");
        let salt = crypto::generate_salt();
        let params = Argon2Params::default();
        let key = crypto::derive_key_argon2id_with_params(b"file-password", &salt, params)
            .expect("derive");
        let payload = mock_payload();

        save_vault(&path, key.as_ref(), salt, params, &payload)
            .await
            .expect("save v3");

        // Self-contained V3: no external .salt file required
        let raw = tokio::fs::read(&path).await.expect("read raw");
        assert!(crypto::is_v3_vault(&raw));

        let loaded = load_vault(&path, key.as_ref()).await.expect("load by key");
        assert_eq!(loaded, payload);

        let loaded_auto = load_vault_with_password(&path, "file-password", None)
            .await
            .expect("load v3 with password");
        assert_eq!(loaded_auto.payload, payload);
        assert!(!loaded_auto.upgraded);
        assert_eq!(loaded_auto.salt, salt);
        assert_eq!(loaded_auto.params, params);

        tokio::fs::remove_dir_all(&dir).await.ok();
    }

    #[tokio::test]
    async fn legacy_v1_and_v2_files_upgrade_seamlessly_to_v3() {
        use aes_gcm::{
            aead::{Aead, KeyInit},
            AesGcm,
        };
        use typenum::U16;

        let dir = std::env::temp_dir().join(format!("mp-test-upgrade-{}", std::process::id()));
        tokio::fs::create_dir_all(&dir).await.expect("mkdir");
        let payload = mock_payload();
        let json = serde_json::to_vec(&payload).expect("serialize");
        let password = "upgrade-master-password";
        let ext_salt = *b"0123456789abcdef";

        // 1. Legacy V1 (PBKDF2 + unversioned 16B-IV AES-GCM)
        let v1_path = dir.join("v1_vault.enc");
        let pbkdf2_key = crypto::derive_key_pbkdf2(password.as_bytes(), &ext_salt);
        let iv = [0x42u8; crypto::IV_LEN];
        let cipher = AesGcm::<aes::Aes256, U16, U16>::new_from_slice(pbkdf2_key.as_ref()).unwrap();
        let ct_tag = cipher
            .encrypt(aes_gcm::Nonce::<U16>::from_slice(&iv), json.as_ref())
            .unwrap();
        let (ct, tag) = ct_tag.split_at(ct_tag.len() - crypto::TAG_LEN);
        let mut v1_bytes = Vec::new();
        v1_bytes.extend_from_slice(&iv);
        v1_bytes.extend_from_slice(tag);
        v1_bytes.extend_from_slice(ct);
        tokio::fs::write(&v1_path, &v1_bytes).await.expect("write v1");

        let loaded_v1 = load_vault_with_password(&v1_path, password, Some(&ext_salt))
            .await
            .expect("load v1");
        assert_eq!(loaded_v1.payload, payload);
        assert!(loaded_v1.upgraded);

        save_vault(
            &v1_path,
            loaded_v1.key.as_ref(),
            loaded_v1.salt,
            loaded_v1.params,
            &loaded_v1.payload,
        )
        .await
        .expect("re-save v1 as v3");
        let reloaded_v1 = load_vault_with_password(&v1_path, password, None)
            .await
            .expect("reload upgraded v1 as v3 without external salt");
        assert_eq!(reloaded_v1.payload, payload);
        assert!(!reloaded_v1.upgraded);

        // 2. Legacy V2 (0x02 header + Argon2id + 16B-IV AES-GCM)
        let v2_path = dir.join("v2_vault.enc");
        let v2_key = crypto::derive_key_argon2id(password.as_bytes(), &ext_salt).expect("v2 key");
        let v2_bytes = crypto::encrypt_vault_data(v2_key.as_ref(), &json).expect("v2 enc");
        assert_eq!(v2_bytes[0], crypto::VAULT_VERSION_V2);
        tokio::fs::write(&v2_path, &v2_bytes).await.expect("write v2");

        let loaded_v2 = load_vault_with_password(&v2_path, password, Some(&ext_salt))
            .await
            .expect("load v2");
        assert_eq!(loaded_v2.payload, payload);
        assert!(loaded_v2.upgraded);

        save_vault(
            &v2_path,
            loaded_v2.key.as_ref(),
            loaded_v2.salt,
            loaded_v2.params,
            &loaded_v2.payload,
        )
        .await
        .expect("re-save v2 as v3");
        let reloaded_v2 = load_vault_with_password(&v2_path, password, None)
            .await
            .expect("reload upgraded v2 as v3 without external salt");
        assert_eq!(reloaded_v2.payload, payload);
        assert!(!reloaded_v2.upgraded);

        tokio::fs::remove_dir_all(&dir).await.ok();
    }

    #[test]
    fn section_config_order_roundtrips() {
        let raw = r##"{"vault":{},"sectionSettings":{"Work":{"color":"#fff","starred":true,"order":2}}}"##;
        let parsed: VaultPayload = serde_json::from_str(raw).expect("parse section order");
        assert_eq!(parsed.section_settings.sections["Work"].order, Some(2));
        let serialized = serde_json::to_string(&parsed).expect("serialize");
        assert!(serialized.contains("\"order\":2"));
    }

    #[test]
    fn wallet_helpers_add_get_remove() {
        let mut payload = VaultPayload::default();

        let mut w = Wallet::default();
        w.wallet_type = "CRYPTO".to_string();
        w.name = "Hardware Cold".to_string();
        let assigned_id = payload.add_wallet(w);
        assert!(assigned_id.starts_with("WALLET_"));

        assert_eq!(
            payload.get_wallet(&assigned_id).map(|x| x.name.as_str()),
            Some("Hardware Cold")
        );
        assert_eq!(
            payload.get_wallet("hardware cold").map(|x| x.id.as_str()),
            Some(assigned_id.as_str())
        );

        let removed = payload.remove_wallet(&assigned_id).expect("remove wallet");
        assert_eq!(removed.name, "Hardware Cold");
        assert!(payload.get_wallet(&assigned_id).is_none());
    }

    #[tokio::test]
    async fn change_master_password_rejects_wrong_or_weak_and_rotates_vault_plus_safe() {
        let dir = std::env::temp_dir().join(format!("mp-passwd-test-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        tokio::fs::create_dir_all(&dir).await.expect("mkdir");

        let vault_path = dir.join("vault.enc");
        let old_password = "OldMasterPassword!1";
        let new_password = "NewMasterPassword!2";

        // Initialize V3 vault + add a Digital Safe file
        let old_salt = crypto::generate_salt();
        let old_params = Argon2Params {
            m_cost: 8192,
            t_cost: 1,
            p_cost: 1,
        };
        let old_key =
            crypto::derive_key_argon2id_with_params(old_password.as_bytes(), &old_salt, old_params)
                .expect("derive old");

        let src_doc = dir.join("seed.txt");
        let doc_bytes = b"SECRET-RECOVERY-DOCUMENT-PAYLOAD";
        tokio::fs::write(&src_doc, doc_bytes)
            .await
            .expect("write doc");

        let safe_meta = crate::safe::add_safe_file(
            &dir,
            &src_doc,
            "Recovery".to_string(),
            &old_key,
            old_salt,
            old_params,
        )
        .await
        .expect("add safe");

        let mut payload = mock_payload();
        payload.safe_files.push(safe_meta.clone());
        save_vault(&vault_path, old_key.as_ref(), old_salt, old_params, &payload)
            .await
            .expect("save initial vault");

        // 1. Weak new password rejected before modifying anything
        assert!(matches!(
            change_master_password(&vault_path, old_password, "short", None).await,
            Err(VaultError::WeakPassword(_))
        ));

        // 2. Wrong current password fails and leaves vault + safe file intact
        assert!(change_master_password(&vault_path, "WrongCurrentPw", new_password, None)
            .await
            .is_err());
        let still_old = load_vault_with_password(&vault_path, old_password, None)
            .await
            .expect("old password still unlocks");
        assert_eq!(still_old.payload, payload);
        let safe_before = crate::safe::read_safe_file(&dir, &safe_meta, &old_key)
            .await
            .expect("old key still reads safe file");
        assert_eq!(safe_before.as_slice(), doc_bytes);

        // 3. Valid password change rotates vault.enc + safe file with fresh salt
        let (rotated_payload, new_key, new_salt, _new_params) =
            change_master_password(&vault_path, old_password, new_password, None)
                .await
                .expect("change password");
        assert_eq!(rotated_payload, payload);
        assert_ne!(new_salt, old_salt);
        assert_ne!(new_key.as_ref(), old_key.as_ref());

        // Old password now fails on vault.enc, old key fails on safe file
        assert!(load_vault_with_password(&vault_path, old_password, None)
            .await
            .is_err());
        assert!(crate::safe::read_safe_file(&dir, &safe_meta, &old_key)
            .await
            .is_err());

        // New password decrypts both vault.enc and safe file with verified SHA-256
        let reopened = load_vault_with_password(&vault_path, new_password, None)
            .await
            .expect("new password unlocks");
        assert_eq!(reopened.payload, payload);
        let safe_after = crate::safe::read_safe_file(&dir, &safe_meta, &reopened.key)
            .await
            .expect("new key reads safe file with matching SHA-256");
        assert_eq!(safe_after.as_slice(), doc_bytes);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn create_new_vault_refuses_to_overwrite_existing_file() {
        let dir = std::env::temp_dir().join(format!("mp-no-overwrite-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        tokio::fs::create_dir_all(&dir).await.expect("mkdir");

        let vault_path = dir.join("vault.enc");
        let original = b"EXISTING-VAULT-BYTES-DO-NOT-TOUCH";
        tokio::fs::write(&vault_path, original)
            .await
            .expect("seed existing file");

        let err = create_new_vault(&vault_path, "SomeMasterPassword!1")
            .await
            .expect_err("must refuse overwrite");
        assert!(matches!(err, VaultError::AlreadyExists(_)));
        assert_eq!(
            tokio::fs::read(&vault_path).await.expect("read"),
            original
        );

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
