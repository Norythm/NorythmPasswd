use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rand::{rngs::OsRng, RngCore};
use serde::{de::DeserializeOwned, Deserialize, Deserializer, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

use crate::crypto::{self, Argon2Params, MasterKey, KEY_LEN, SALT_LEN};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default, Zeroize, ZeroizeOnDrop)]
pub struct VaultEntry {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub username: String,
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
    #[serde(
        rename = "backupCodes",
        alias = "backup_codes",
        default,
        skip_serializing_if = "Vec::is_empty"
    )]
    pub backup_codes: Vec<String>,
    #[serde(default)]
    pub starred: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(rename = "lastModified", default)]
    pub last_modified: String,
}

impl VaultEntry {
    /// Human-visible display name for this login entry.
    /// Legacy vaults omit `name` and seamlessly fall back to their map key (`id`).
    pub fn display_name<'a>(&'a self, id: &'a str) -> &'a str {
        let trimmed = self.name.trim();
        if trimmed.is_empty() {
            id
        } else {
            trimmed
        }
    }
}

/// Deterministic natural ordering for login entries:
/// display name (natural case-insensitive) -> email -> category -> internal ID.
pub fn compare_login_entries(
    id_a: &str,
    a: &VaultEntry,
    id_b: &str,
    b: &VaultEntry,
) -> std::cmp::Ordering {
    natural_cmp_ignore_ascii_case(a.display_name(id_a), b.display_name(id_b))
        .then_with(|| a.email.to_lowercase().cmp(&b.email.to_lowercase()))
        .then_with(|| a.section.to_lowercase().cmp(&b.section.to_lowercase()))
        .then_with(|| id_a.cmp(id_b))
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

fn deserialize_string_or_null<'de, D>(d: D) -> Result<String, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

/// Normalize a user-provided `#RRGGBB` or `RRGGBB` hex color into `#RRGGBB` uppercase.
pub fn normalize_hex_color(raw: &str) -> Option<String> {
    let hex = raw.trim().trim_start_matches('#');
    if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    Some(format!("#{}", hex.to_ascii_uppercase()))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct SectionConfig {
    #[serde(default, deserialize_with = "deserialize_string_or_null")]
    pub color: String,
    #[serde(default)]
    pub starred: bool,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub order: Option<u32>,
}

impl SectionConfig {
    pub fn is_pinned(&self) -> bool {
        self.pinned || self.starred
    }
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
        self.theme = None;
        self.auto_lock_time = None;
        if let Some(mut font) = self.custom_font.take() {
            font.zeroize();
        }
        for (mut k, mut cfg) in self.sections.drain() {
            k.zeroize();
            cfg.color.zeroize();
            cfg.starred = false;
            cfg.pinned = false;
            cfg.order = None;
        }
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct EmailSyncConfig {
    #[serde(default = "default_imap_host")]
    pub host: String,
    #[serde(default = "default_imap_port")]
    pub port: u16,
    #[serde(default)]
    pub email: String,
    #[serde(default = "default_imap_mailbox")]
    pub mailbox: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_password: Option<String>,
}

fn default_imap_host() -> String {
    "imap.gmail.com".to_string()
}

fn default_imap_port() -> u16 {
    993
}

fn default_imap_mailbox() -> String {
    "NorythmPasswd".to_string()
}

impl Default for EmailSyncConfig {
    fn default() -> Self {
        Self {
            host: default_imap_host(),
            port: default_imap_port(),
            email: String::new(),
            mailbox: default_imap_mailbox(),
            app_password: None,
        }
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub email_sync: Option<EmailSyncConfig>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
}

impl VaultPayload {
    /// Return the human-visible display name for a login internal ID.
    pub fn login_display_name<'a>(&'a self, id: &'a str) -> &'a str {
        self.vault
            .get(id)
            .map(|e| e.display_name(id))
            .unwrap_or(id)
    }

    /// Generate a collision-free opaque internal ID (`LOGIN_<16HEX>`) for a login entry.
    pub fn generate_login_id(&self) -> String {
        loop {
            let mut rnd = [0u8; 8];
            OsRng.fill_bytes(&mut rnd);
            let candidate = format!("LOGIN_{}", hex::encode_upper(rnd));
            if !self.vault.contains_key(&candidate) {
                return candidate;
            }
        }
    }

    /// Insert a new login entry without restricting duplicate display names.
    /// Uses `display_name` as the internal ID only when unused; otherwise assigns a unique `LOGIN_<16HEX>` ID.
    pub fn insert_login(&mut self, display_name: &str, mut entry: VaultEntry) -> String {
        let trimmed = display_name.trim();
        entry.name = trimmed.to_string();
        let id = if !trimmed.is_empty()
            && !trimmed.starts_with("LOGIN_")
            && !self.vault.keys().any(|k| k.eq_ignore_ascii_case(trimmed))
        {
            trimmed.to_string()
        } else {
            self.generate_login_id()
        };
        self.vault.insert(id.clone(), entry);
        id
    }

    /// Create or update a login entry while keeping its internal ID stable across renames.
    /// Never rejects duplicate display names and never overwrites another entry.
    pub fn upsert_login(
        &mut self,
        existing_id: Option<&str>,
        display_name: &str,
        mut entry: VaultEntry,
    ) -> String {
        let trimmed = display_name.trim();
        if let Some(id) = existing_id.filter(|id| self.vault.contains_key(*id)) {
            entry.name = trimmed.to_string();
            self.vault.insert(id.to_string(), entry);
            id.to_string()
        } else {
            self.insert_login(trimmed, entry)
        }
    }

    /// Find matching login internal IDs by exact ID, exact/normalized display name, or substring.
    /// Exact internal ID returns immediately; duplicate display names all return sorted deterministically.
    pub fn find_matching_login_ids(&self, query: &str) -> Vec<String> {
        let q = query.trim();
        if q.is_empty() {
            return Vec::new();
        }
        if q.starts_with("LOGIN_") && self.vault.contains_key(q) {
            return vec![q.to_string()];
        }

        let norm = normalize_service_key(q);
        let lower = q.to_lowercase();

        let mut exact_matches: Vec<(&String, &VaultEntry)> = self
            .vault
            .iter()
            .filter(|(id, entry)| {
                let disp = entry.display_name(id);
                id.eq_ignore_ascii_case(q)
                    || disp.eq_ignore_ascii_case(q)
                    || (!norm.is_empty() && normalize_service_key(disp) == norm)
            })
            .collect();

        if !exact_matches.is_empty() {
            exact_matches.sort_by(|a, b| compare_login_entries(a.0, a.1, b.0, b.1));
            return exact_matches.into_iter().map(|(id, _)| id.clone()).collect();
        }

        let mut partial_matches: Vec<(&String, &VaultEntry)> = self
            .vault
            .iter()
            .filter(|(id, entry)| {
                let disp = entry.display_name(id);
                let disp_lower = disp.to_lowercase();
                id.to_lowercase().contains(&lower)
                    || disp_lower.contains(&lower)
                    || (!norm.is_empty() && normalize_service_key(disp).contains(&norm))
            })
            .collect();

        partial_matches.sort_by(|a, b| compare_login_entries(a.0, a.1, b.0, b.1));
        partial_matches
            .into_iter()
            .map(|(id, _)| id.clone())
            .collect()
    }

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

    /// Move/merge any top-level backup codes bucket when a login entry is renamed.
    pub fn rename_backup_codes_key(&mut self, old_service: &str, new_service: &str) {
        let old_trimmed = old_service.trim();
        let new_trimmed = new_service.trim();
        if old_trimmed.is_empty()
            || new_trimmed.is_empty()
            || old_trimmed.eq_ignore_ascii_case(new_trimmed)
        {
            return;
        }
        let existing_key = if self.backups.contains_key(old_trimmed) {
            Some(old_trimmed.to_string())
        } else {
            self.find_backup_codes_key(old_trimmed)
        };
        if let Some(old_key) = existing_key {
            if !old_key.eq_ignore_ascii_case(new_trimmed) {
                if let Some(codes) = self.backups.remove(&old_key) {
                    if !codes.is_empty() {
                        let dest = self.backups.entry(new_trimmed.to_string()).or_default();
                        for code in codes {
                            let t = code.trim();
                            if !t.is_empty() && !dest.iter().any(|c| c == t) {
                                dest.push(t.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    /// Resolve a platform name to an existing key in `self.backups`:
    /// 1. Exact match
    /// 2. Case-insensitive + trimmed match
    /// 3. Normalized domain/name match (strips common TLDs + spaces/punctuation)
    pub fn find_backup_codes_key(&self, platform: &str) -> Option<String> {
        find_matching_key(
            self.backups
                .iter()
                .map(|(k, v)| (k, usize::from(!v.is_empty()))),
            platform,
        )
    }

    /// Canonical key to store/edit backup codes for `platform` without creating duplicates.
    pub fn resolve_backup_codes_key(&self, platform: &str) -> String {
        self.find_backup_codes_key(platform)
            .unwrap_or_else(|| platform.trim().to_string())
    }

    /// Resolve a backup-group key or service name to an existing login key in `self.vault`.
    pub fn find_vault_account_key(&self, name: &str) -> Option<String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return None;
        }
        if self.vault.contains_key(trimmed) {
            return Some(trimmed.to_string());
        }
        if let Some(found) = find_matching_key(self.vault.keys().map(|k| (k, 1)), trimmed) {
            return Some(found);
        }
        let norm = normalize_service_key(trimmed);
        let mut by_display: Vec<(&String, &VaultEntry)> = self
            .vault
            .iter()
            .filter(|(id, entry)| {
                let disp = entry.display_name(id);
                disp.eq_ignore_ascii_case(trimmed)
                    || (!norm.is_empty() && normalize_service_key(disp) == norm)
            })
            .collect();
        by_display.sort_by(|a, b| compare_login_entries(a.0, a.1, b.0, b.1));
        by_display.first().map(|(id, _)| (*id).clone())
    }

    /// Return merged backup codes for `platform` from both `self.backups` (via resilient key
    /// resolution) and any per-account `VaultEntry::backup_codes`, deduplicated preserving order.
    pub fn get_backup_codes_for(&self, platform: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        if let Some(key) = self.find_backup_codes_key(platform) {
            if let Some(codes) = self.backups.get(&key) {
                for c in codes {
                    let t = c.trim();
                    if !t.is_empty() && !out.iter().any(|existing| existing == t) {
                        out.push(t.to_string());
                    }
                }
            }
        }
        let entry = self
            .vault
            .get(platform)
            .or_else(|| self.find_vault_account_key(platform).and_then(|k| self.vault.get(&k)));
        if let Some(entry) = entry {
            for c in &entry.backup_codes {
                let t = c.trim();
                if !t.is_empty() && !out.iter().any(|existing| existing == t) {
                    out.push(t.to_string());
                }
            }
        }
        out
    }

    /// Migrate any per-account `VaultEntry::backup_codes` for `platform` into `self.backups`
    /// under its resolved key so all reads and edits share one canonical bucket.
    pub fn consolidate_backup_codes(&mut self, platform: &str) -> String {
        let key = self.resolve_backup_codes_key(platform);
        let mut per_entry: Vec<String> = Vec::new();
        let vault_key = if self.vault.contains_key(platform) {
            Some(platform.to_string())
        } else {
            self.find_vault_account_key(platform)
        };
        if let Some(vk) = vault_key {
            if let Some(entry) = self.vault.get_mut(&vk) {
                if !entry.backup_codes.is_empty() {
                    per_entry.append(&mut entry.backup_codes);
                }
            }
        }
        if !per_entry.is_empty() {
            let list = self.backups.entry(key.clone()).or_default();
            for code in per_entry {
                let t = code.trim();
                if !t.is_empty() && !list.iter().any(|existing| existing == t) {
                    list.push(t.to_string());
                }
            }
        }
        key
    }

    /// Append unique backup codes under the resolved key for `platform`, consolidating any
    /// per-account codes first. Returns the resolved key used.
    pub fn add_backup_codes(&mut self, platform: &str, new_codes: &[String]) -> String {
        let key = self.consolidate_backup_codes(platform);
        let list = self.backups.entry(key.clone()).or_default();
        for code in new_codes {
            let t = code.trim();
            if !t.is_empty() && !list.iter().any(|existing| existing == t) {
                list.push(t.to_string());
            }
        }
        if list.is_empty() {
            self.backups.remove(&key);
        }
        key
    }

    /// Remove and return `(resolved_key, code)` at `index` for `platform`, consolidating any
    /// per-account codes first so index matches `get_backup_codes_for`.
    pub fn take_backup_code_at(&mut self, platform: &str, index: usize) -> Option<(String, String)> {
        let key = self.consolidate_backup_codes(platform);
        let removed = {
            let list = self.backups.get_mut(&key)?;
            if index >= list.len() {
                return None;
            }
            let code = list.remove(index);
            let now_empty = list.is_empty();
            (code, now_empty)
        };
        if removed.1 {
            self.backups.remove(&key);
        }
        Some((key, removed.0))
    }

    /// Restore a previously removed backup code at the front of `platform`'s resolved group.
    pub fn restore_backup_code(&mut self, platform: &str, code: String) -> String {
        let key = self.consolidate_backup_codes(platform);
        let trimmed = code.trim().to_string();
        if !trimmed.is_empty() {
            let list = self.backups.entry(key.clone()).or_default();
            if !list.iter().any(|existing| existing == &trimmed) {
                list.insert(0, trimmed);
            }
        }
        key
    }

    /// Attach or rename an existing backup-code group (`from_key`) to `target_login`,
    /// merging all codes without loss or duplicates. Returns the destination key.
    pub fn attach_backup_codes_group(&mut self, from_key: &str, target_login: &str) -> String {
        let mut moved = self.backups.remove(from_key).unwrap_or_default();
        if let Some(entry) = self.vault.get_mut(from_key) {
            if !entry.backup_codes.is_empty() {
                moved.append(&mut entry.backup_codes);
            }
        }
        let target_key = self.resolve_backup_codes_key(target_login);
        let key = self.consolidate_backup_codes(&target_key);
        let list = self.backups.entry(key.clone()).or_default();
        for code in moved {
            let t = code.trim();
            if !t.is_empty() && !list.iter().any(|existing| existing == t) {
                list.push(t.to_string());
            }
        }
        if list.is_empty() {
            self.backups.remove(&key);
        }
        key
    }

    /// Return every non-empty backup-code group in the vault (including unmatched top-level
    /// keys and any per-account `VaultEntry::backup_codes` not already in `self.backups`),
    /// sorted case-insensitively as `(group_key, codes, matched_login_key)`.
    pub fn all_backup_code_groups(&self) -> Vec<(String, Vec<String>, Option<String>)> {
        let mut groups: Vec<(String, Vec<String>, Option<String>)> = Vec::new();
        let mut covered_logins: std::collections::HashSet<String> = std::collections::HashSet::new();

        let mut backup_keys: Vec<&String> = self.backups.keys().collect();
        backup_keys.sort_by_key(|k| k.to_lowercase());

        for key in backup_keys {
            let Some(codes) = self.backups.get(key) else {
                continue;
            };
            let mut merged: Vec<String> = Vec::new();
            for c in codes {
                let t = c.trim();
                if !t.is_empty() && !merged.iter().any(|e| e == t) {
                    merged.push(t.to_string());
                }
            }
            let matched = self.find_vault_account_key(key);
            if let Some(ref login_key) = matched {
                covered_logins.insert(login_key.clone());
                if let Some(entry) = self.vault.get(login_key) {
                    for c in &entry.backup_codes {
                        let t = c.trim();
                        if !t.is_empty() && !merged.iter().any(|e| e == t) {
                            merged.push(t.to_string());
                        }
                    }
                }
            }
            if !merged.is_empty() {
                groups.push((key.clone(), merged, matched));
            }
        }

        for (login_key, entry) in &self.vault {
            if covered_logins.contains(login_key) || entry.backup_codes.is_empty() {
                continue;
            }
            let mut deduped: Vec<String> = Vec::new();
            for c in &entry.backup_codes {
                let t = c.trim();
                if !t.is_empty() && !deduped.iter().any(|e| e == t) {
                    deduped.push(t.to_string());
                }
            }
            if !deduped.is_empty() {
                groups.push((login_key.clone(), deduped, Some(login_key.clone())));
            }
        }

        groups.sort_by_key(|a| a.0.to_lowercase());
        groups
    }

    /// Return all unique category names (persisted `self.categories` merged with existing
    /// account `entry.section` values), deduplicated case-insensitively with pinned/favorited
    /// categories first, then naturally/alphanumerically (`0-9`, `A-Z`, case-insensitive).
    pub fn all_categories(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for cat in &self.categories {
            let trimmed = cat.trim();
            if !trimmed.is_empty() && !out.iter().any(|c| c.eq_ignore_ascii_case(trimmed)) {
                out.push(trimmed.to_string());
            }
        }
        for entry in self.vault.values() {
            let trimmed = entry.section.trim();
            if !trimmed.is_empty() && !out.iter().any(|c| c.eq_ignore_ascii_case(trimmed)) {
                out.push(trimmed.to_string());
            }
        }
        out.sort_by(|a, b| {
            let ap = self.is_category_pinned(a);
            let bp = self.is_category_pinned(b);
            bp.cmp(&ap)
                .then_with(|| natural_cmp_ignore_ascii_case(a, b))
        });
        out
    }

    pub fn is_category_pinned(&self, name: &str) -> bool {
        let target = name.trim();
        self.section_settings
            .sections
            .iter()
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(target))
            .map(|(_, cfg)| cfg.is_pinned())
            .unwrap_or(false)
    }

    pub fn category_color(&self, name: &str) -> Option<&str> {
        let target = name.trim();
        self.section_settings
            .sections
            .iter()
            .find(|(k, _)| k.trim().eq_ignore_ascii_case(target))
            .map(|(_, cfg)| cfg.color.trim())
            .filter(|c| !c.is_empty())
    }

    /// Toggle the `pinned` (and legacy `starred`) flag on a category, returning the new state.
    pub fn toggle_category_pinned(&mut self, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return false;
        }
        self.add_category(trimmed);
        let key = self
            .section_settings
            .sections
            .keys()
            .find(|k| k.trim().eq_ignore_ascii_case(trimmed))
            .cloned()
            .unwrap_or_else(|| trimmed.to_string());
        let cfg = self.section_settings.sections.entry(key).or_default();
        let next = !cfg.is_pinned();
        cfg.pinned = next;
        cfg.starred = next;
        next
    }

    /// Set a category's `#RRGGBB` accent color (empty string clears it).
    pub fn set_category_color(&mut self, name: &str, color_hex: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return false;
        }
        let raw_color = color_hex.trim();
        let normalized = if raw_color.is_empty() {
            String::new()
        } else if let Some(valid) = normalize_hex_color(raw_color) {
            valid
        } else {
            return false;
        };
        self.add_category(trimmed);
        let key = self
            .section_settings
            .sections
            .keys()
            .find(|k| k.trim().eq_ignore_ascii_case(trimmed))
            .cloned()
            .unwrap_or_else(|| trimmed.to_string());
        let cfg = self.section_settings.sections.entry(key).or_default();
        cfg.color = normalized;
        true
    }

    pub fn category_count(&self, name: &str) -> usize {
        let target = name.trim();
        if target.is_empty() {
            return 0;
        }
        self.vault
            .values()
            .filter(|e| e.section.trim().eq_ignore_ascii_case(target))
            .count()
    }

    pub fn favorites_count(&self) -> usize {
        self.vault.values().filter(|e| e.starred).count()
    }

    pub fn uncategorized_count(&self) -> usize {
        self.vault
            .values()
            .filter(|e| e.section.trim().is_empty())
            .count()
    }

    pub fn totp_count(&self) -> usize {
        self.vault
            .values()
            .filter(|e| !e.totp_secret.trim().is_empty())
            .count()
    }

    /// Delete multiple login entries in one atomic payload mutation. Returns count removed.
    pub fn bulk_delete_entries(&mut self, services: &[String]) -> usize {
        let mut removed = 0usize;
        for svc in services {
            if self.vault.remove(svc).is_some() {
                removed += 1;
            }
        }
        removed
    }

    /// Move multiple login entries to a category (empty string moves to Uncategorized).
    pub fn bulk_move_category(&mut self, services: &[String], category: &str, now_iso: &str) -> usize {
        let cat_trimmed = category.trim();
        if !cat_trimmed.is_empty() {
            self.add_category(cat_trimmed);
        }
        let mut updated = 0usize;
        for svc in services {
            if let Some(entry) = self.vault.get_mut(svc) {
                entry.section = cat_trimmed.to_string();
                entry.last_modified = now_iso.to_string();
                updated += 1;
            }
        }
        updated
    }

    /// Set starred/favorite flag on multiple login entries at once.
    pub fn bulk_set_starred(&mut self, services: &[String], starred: bool, now_iso: &str) -> usize {
        let mut updated = 0usize;
        for svc in services {
            if let Some(entry) = self.vault.get_mut(svc) {
                entry.starred = starred;
                entry.last_modified = now_iso.to_string();
                updated += 1;
            }
        }
        updated
    }

    /// Apply parsed `(service, email, password)` rows from Bulk Quick-Add, skipping empty service
    /// names or case-insensitive duplicates. Returns `(added, skipped)`.
    pub fn apply_bulk_quick_add(
        &mut self,
        rows: Vec<(String, String, String)>,
        default_section: &str,
        now_iso: &str,
    ) -> (usize, usize) {
        let sec = default_section.trim();
        if !sec.is_empty() {
            self.add_category(sec);
        }
        let mut added = 0usize;
        let mut skipped = 0usize;
        for (service, email, password) in rows {
            let svc = service.trim().to_string();
            if svc.is_empty() || self.vault.keys().any(|k| k.eq_ignore_ascii_case(&svc)) {
                skipped += 1;
                continue;
            }
            let mut entry = VaultEntry::default();
            entry.email = email.trim().to_string();
            entry.password = password;
            entry.section = sec.to_string();
            entry.last_modified = now_iso.to_string();
            self.vault.insert(svc, entry);
            added += 1;
        }
        (added, skipped)
    }

    /// Add a new custom category name (case-insensitive deduplication).
    pub fn add_category(&mut self, name: &str) -> bool {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return false;
        }
        if self
            .categories
            .iter()
            .any(|c| c.trim().eq_ignore_ascii_case(trimmed))
        {
            return false;
        }
        self.categories.push(trimmed.to_string());
        true
    }

    /// Rename an existing category across `self.categories` and all vault entries.
    pub fn rename_category(&mut self, old_name: &str, new_name: &str) -> bool {
        let old_t = old_name.trim();
        let new_t = new_name.trim();
        if old_t.is_empty() || new_t.is_empty() {
            return false;
        }
        let mut changed = false;
        for cat in &mut self.categories {
            if cat.trim().eq_ignore_ascii_case(old_t) {
                *cat = new_t.to_string();
                changed = true;
            }
        }
        for entry in self.vault.values_mut() {
            if entry.section.trim().eq_ignore_ascii_case(old_t) {
                entry.section = new_t.to_string();
                changed = true;
            }
        }
        // Keep section_settings.sections in sync
        let sec_key = self
            .section_settings
            .sections
            .keys()
            .find(|k| k.trim().eq_ignore_ascii_case(old_t))
            .cloned();
        if let Some(k) = sec_key {
            if let Some(cfg) = self.section_settings.sections.remove(&k) {
                self.section_settings
                    .sections
                    .entry(new_t.to_string())
                    .or_insert(cfg);
                changed = true;
            }
        }
        if changed {
            let mut dedup: Vec<String> = Vec::new();
            for cat in self.categories.drain(..) {
                let t = cat.trim();
                if !t.is_empty() && !dedup.iter().any(|c| c.eq_ignore_ascii_case(t)) {
                    dedup.push(t.to_string());
                }
            }
            if !dedup.iter().any(|c| c.eq_ignore_ascii_case(new_t)) {
                dedup.push(new_t.to_string());
            }
            self.categories = dedup;
        }
        changed
    }

    /// Delete a category and unassign any entries using it (moving them to Uncategorized).
    pub fn delete_category(&mut self, name: &str) -> bool {
        let target = name.trim();
        if target.is_empty() {
            return false;
        }
        let before = self.categories.len();
        self.categories
            .retain(|c| !c.trim().eq_ignore_ascii_case(target));
        let mut changed = self.categories.len() != before;
        let before_sec = self.section_settings.sections.len();
        self.section_settings
            .sections
            .retain(|k, _| !k.trim().eq_ignore_ascii_case(target));
        if self.section_settings.sections.len() != before_sec {
            changed = true;
        }
        for entry in self.vault.values_mut() {
            if entry.section.trim().eq_ignore_ascii_case(target) {
                entry.section.clear();
                changed = true;
            }
        }
        changed
    }
}

/// Natural/alphanumeric case-insensitive comparison (`0-9` before `A-Z`, numeric chunks
/// compared by value so `"2FA"` < `"10Apps"` and `"Cat 2"` < `"Cat 10"`).
pub fn natural_cmp_ignore_ascii_case(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let ab = a.as_bytes();
    let bb = b.as_bytes();
    let (mut i, mut j) = (0usize, 0usize);

    while i < ab.len() && j < bb.len() {
        let ca = ab[i];
        let cb = bb[j];
        if ca.is_ascii_digit() && cb.is_ascii_digit() {
            let a_start = i;
            while i < ab.len() && ab[i].is_ascii_digit() {
                i += 1;
            }
            let b_start = j;
            while j < bb.len() && bb[j].is_ascii_digit() {
                j += 1;
            }
            let a_slice = &ab[a_start..i];
            let b_slice = &bb[b_start..j];
            let a_trim = &a_slice[a_slice
                .iter()
                .position(|&d| d != b'0')
                .unwrap_or(a_slice.len())..];
            let b_trim = &b_slice[b_slice
                .iter()
                .position(|&d| d != b'0')
                .unwrap_or(b_slice.len())..];
            let ord = a_trim
                .len()
                .cmp(&b_trim.len())
                .then_with(|| a_trim.cmp(b_trim))
                .then_with(|| a_slice.len().cmp(&b_slice.len()));
            if ord != Ordering::Equal {
                return ord;
            }
        } else {
            let la = ca.to_ascii_lowercase();
            let lb = cb.to_ascii_lowercase();
            if la != lb {
                return la.cmp(&lb);
            }
            i += 1;
            j += 1;
        }
    }

    ab.len().cmp(&bb.len()).then_with(|| a.cmp(b))
}

/// Parse multi-line bulk quick-add input accepting either `service | email | password` or
/// `service, email, password` (and 2-column `service | password` fallback).
/// Blank lines and `#` comment lines are skipped.
pub fn parse_bulk_quick_add(raw: &str) -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let delim = if trimmed.contains('|') { '|' } else { ',' };
        let parts: Vec<&str> = trimmed.splitn(3, delim).map(|s| s.trim()).collect();
        match parts.as_slice() {
            [svc, email, pw] if !svc.is_empty() => {
                out.push(((*svc).to_string(), (*email).to_string(), (*pw).to_string()));
            }
            [svc, pw] if !svc.is_empty() => {
                out.push(((*svc).to_string(), String::new(), (*pw).to_string()));
            }
            _ => {}
        }
    }
    out
}

/// Strictly validate an email address (`local@domain.tld`). Accepts any valid domain including
/// temporary mail providers while rejecting malformed addresses without `@` or TLD.
pub fn is_valid_email(raw: &str) -> bool {
    let s = raw.trim();
    if s.is_empty() || s.chars().any(char::is_whitespace) {
        return false;
    }
    let Some((local, domain)) = s.split_once('@') else {
        return false;
    };
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || local.starts_with('.')
        || local.ends_with('.')
        || local.contains("..")
    {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    for label in &labels {
        if label.is_empty()
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
        {
            return false;
        }
    }
    let tld = labels.last().copied().unwrap_or("");
    tld.len() >= 2 && tld.chars().all(|c| c.is_ascii_alphabetic())
}

/// Normalize a service/domain name for resilient matching:
/// lowercases, strips URL prefixes (`http://`, `https://`, `www.`), strips common TLDs
/// (`.com`, `.net`, `.org`, `.io`, etc.), and strips spaces and punctuation.
pub fn normalize_service_key(name: &str) -> String {
    let mut s = name.trim().to_lowercase();
    for prefix in ["https://", "http://", "www."] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.to_string();
        }
    }
    if let Some((host, _)) = s.split_once('/') {
        if !host.is_empty() {
            s = host.to_string();
        }
    }
    const TLDS: &[&str] = &[
        ".com", ".net", ".org", ".io", ".co", ".app", ".gg", ".dev", ".ai", ".me", ".tv", ".xyz",
        ".uk", ".us", ".de", ".fr", ".au", ".ca", ".edu", ".gov", ".info", ".biz",
    ];
    loop {
        let mut stripped = false;
        for tld in TLDS {
            if let Some(prefix) = s.strip_suffix(tld) {
                if prefix.chars().any(|c| c.is_alphanumeric()) {
                    s = prefix.to_string();
                    stripped = true;
                    break;
                }
            }
        }
        if !stripped {
            break;
        }
    }
    s.chars().filter(|c| c.is_alphanumeric()).collect()
}

fn find_matching_key<'a, I>(keys: I, query: &str) -> Option<String>
where
    I: Iterator<Item = (&'a String, usize)>,
{
    let items: Vec<(&'a String, usize)> = keys.collect();

    // 1. Exact match
    if let Some((k, _)) = items.iter().find(|(k, _)| k.as_str() == query) {
        return Some((*k).clone());
    }

    // 2. Case-insensitive + trimmed match (deterministic: prefer higher priority, then lex order)
    let trimmed = query.trim();
    if !trimmed.is_empty() {
        let mut ci_matches: Vec<(&'a String, usize)> = items
            .iter()
            .copied()
            .filter(|(k, _)| k.trim().eq_ignore_ascii_case(trimmed))
            .collect();
        if !ci_matches.is_empty() {
            ci_matches.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            return Some(ci_matches[0].0.clone());
        }
    }

    // 3. Normalized domain/name match (strips common TLDs + spaces/punctuation)
    let target_norm = normalize_service_key(query);
    if !target_norm.is_empty() {
        let mut norm_matches: Vec<(&'a String, usize)> = items
            .iter()
            .copied()
            .filter(|(k, _)| normalize_service_key(k) == target_norm)
            .collect();
        if !norm_matches.is_empty() {
            norm_matches.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
            return Some(norm_matches[0].0.clone());
        }
    }

    None
}

impl Zeroize for VaultPayload {
    fn zeroize(&mut self) {
        for (mut k, mut entry) in self.vault.drain() {
            k.zeroize();
            entry.zeroize();
        }
        for (mut k, mut codes) in self.backups.drain() {
            k.zeroize();
            for mut code in codes.drain(..) {
                code.zeroize();
            }
        }
        self.wallets.zeroize();
        self.safe_files.zeroize();
        self.section_settings.zeroize();
        if let Some(mut es) = self.email_sync.take() {
            es.zeroize();
        }
        for mut c in self.categories.drain(..) {
            c.zeroize();
        }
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

pub async fn ensure_private_dir(dir: &Path) -> std::io::Result<()> {
    if dir.as_os_str().is_empty() {
        return Ok(());
    }
    let mut builder = tokio::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        builder.mode(0o700);
    }
    builder.create(dir).await
}

pub fn ensure_private_dir_sync(dir: &Path) -> std::io::Result<()> {
    if dir.as_os_str().is_empty() {
        return Ok(());
    }
    let mut builder = std::fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

fn unique_sibling_path(dest: &Path, suffix: &str) -> PathBuf {
    use rand::{rngs::OsRng, RngCore};

    let mut rand_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut rand_bytes);
    let rand_hex = hex::encode(rand_bytes);
    match dest.file_name() {
        Some(name) => {
            let mut tmp_name = name.to_os_string();
            tmp_name.push(format!(".{rand_hex}.{suffix}"));
            dest.with_file_name(tmp_name)
        }
        None => dest.with_extension(format!("{rand_hex}.{suffix}")),
    }
}

async fn write_temp_file_exclusive(
    tmp_path: &Path,
    data: &[u8],
    executable: bool,
) -> std::io::Result<()> {
    use tokio::io::AsyncWriteExt;

    let mut opts = tokio::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        opts.mode(if executable { 0o700 } else { 0o600 });
    }
    #[cfg(not(unix))]
    let _ = executable;

    let mut file = opts.open(tmp_path).await?;
    let write_res: std::io::Result<()> = async {
        file.write_all(data).await?;
        file.sync_all().await?;
        Ok(())
    }
    .await;
    drop(file);

    if let Err(err) = write_res {
        let _ = tokio::fs::remove_file(tmp_path).await;
        return Err(err);
    }
    Ok(())
}

/// Atomically write `data` to `dest` via a randomized `O_EXCL` temp file with private owner-only
/// permissions (`0o600` or `0o700` on Unix) and `0o700` on newly created parent directories.
pub async fn write_file_atomic_private(
    dest: &Path,
    data: &[u8],
    executable: bool,
) -> std::io::Result<()> {
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            ensure_private_dir(parent).await?;
        }
    }

    let tmp_path = unique_sibling_path(dest, "tmp");
    write_temp_file_exclusive(&tmp_path, data, executable).await?;

    if let Err(err) = tokio::fs::rename(&tmp_path, dest).await {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err);
    }
    Ok(())
}

/// Synchronous version of `write_file_atomic_private` for config, license, and CLI export files.
pub fn write_file_atomic_private_sync(dest: &Path, data: &[u8]) -> std::io::Result<()> {
    use std::io::Write;

    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            ensure_private_dir_sync(parent)?;
        }
    }

    let tmp_path = unique_sibling_path(dest, "tmp");
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut file = opts.open(&tmp_path)?;
    let write_res: std::io::Result<()> = (|| {
        file.write_all(data)?;
        file.sync_all()?;
        Ok(())
    })();
    drop(file);

    if let Err(err) = write_res {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    if let Err(err) = std::fs::rename(&tmp_path, dest) {
        let _ = std::fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

pub async fn save_vault(
    path: &Path,
    key: &[u8],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
    payload: &VaultPayload,
) -> Result<(), VaultError> {
    debug_assert_eq!(key.len(), KEY_LEN);
    let json = Zeroizing::new(serde_json::to_vec(payload)?);
    let enc = crypto::encrypt_vault_v3_with_key(&json, key, salt, params)?;
    write_file_atomic_private(path, &enc, false).await?;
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

async fn commit_rotated_safe_files_and_vault<F, Fut>(
    staged_renames: Vec<(PathBuf, PathBuf)>,
    save_vault_fn: F,
) -> Result<(), VaultError>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), VaultError>>,
{
    let mut swapped: Vec<(PathBuf, PathBuf)> = Vec::with_capacity(staged_renames.len());
    let mut remaining = staged_renames.into_iter();

    while let Some((tmp_path, dest_path)) = remaining.next() {
        let bak_path = unique_sibling_path(&dest_path, "bak");
        let backup_res = tokio::fs::rename(&dest_path, &bak_path).await;
        if let Err(err) = backup_res {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            for (rem_tmp, _) in remaining {
                let _ = tokio::fs::remove_file(&rem_tmp).await;
            }
            for (orig_dest, orig_bak) in swapped.into_iter().rev() {
                let _ = tokio::fs::rename(&orig_bak, &orig_dest).await;
            }
            return Err(VaultError::Io(err));
        }

        if let Err(err) = tokio::fs::rename(&tmp_path, &dest_path).await {
            let _ = tokio::fs::rename(&bak_path, &dest_path).await;
            let _ = tokio::fs::remove_file(&tmp_path).await;
            for (rem_tmp, _) in remaining {
                let _ = tokio::fs::remove_file(&rem_tmp).await;
            }
            for (orig_dest, orig_bak) in swapped.into_iter().rev() {
                let _ = tokio::fs::rename(&orig_bak, &orig_dest).await;
            }
            return Err(VaultError::Io(err));
        }

        swapped.push((dest_path, bak_path));
    }

    if let Err(err) = save_vault_fn().await {
        for (orig_dest, orig_bak) in swapped.into_iter().rev() {
            let _ = tokio::fs::rename(&orig_bak, &orig_dest).await;
        }
        return Err(err);
    }

    for (_, bak_path) in swapped {
        let _ = tokio::fs::remove_file(&bak_path).await;
    }

    Ok(())
}

/// Rotate the master password for an existing vault:
/// 1. Validates `new_password` (>= 8 chars).
/// 2. Verifies `current_password` by decrypting `vault_path`.
/// 3. Derives a brand-new NPV3 Argon2id key with a fresh 16-byte `OsRng` salt.
/// 4. Re-encrypts every file in `payload.safe_files` to an exclusive `.tmp` file (verifying SHA-256)
///    and aborts + cleans up `.tmp` files before modifying any live `.npsafe` or `vault.enc` on error.
/// 5. Moves old `.npsafe` files to `.bak`, swaps in new `.npsafe` files, atomically saves
///    `vault.enc` in NPV3, and rolls back `.bak` -> `.npsafe` if any step fails.
pub async fn change_master_password(
    vault_path: &Path,
    current_password: &str,
    new_password: &str,
    legacy_salt: Option<&[u8]>,
) -> Result<PasswordChangeResult, VaultError> {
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

    // Stage all safe file re-encryptions to randomized exclusive .tmp files first.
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

            let tmp_path = unique_sibling_path(&dest_path, "tmp");
            write_temp_file_exclusive(&tmp_path, &encrypted, false).await?;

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

    commit_rotated_safe_files_and_vault(staged_renames, || {
        save_vault(
            vault_path,
            new_key.as_ref(),
            new_salt,
            new_params,
            &loaded.payload,
        )
    })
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

    #[test]
    fn backup_codes_key_matching_exact_case_whitespace_and_tld_normalized() {
        let mut payload = VaultPayload::default();
        payload
            .backups
            .insert("GitHub".to_string(), vec!["gh-1111".to_string()]);
        payload
            .backups
            .insert(" chess.com ".to_string(), vec!["ch-2222".to_string()]);
        payload
            .backups
            .insert("EpicGames".to_string(), vec!["eg-3333".to_string()]);
        payload
            .backups
            .insert("Proton".to_string(), vec!["pr-4444".to_string()]);
        payload
            .backups
            .insert("OrphanApp".to_string(), vec!["or-5555".to_string()]);

        // 1. Exact match
        assert_eq!(
            payload.find_backup_codes_key("GitHub").as_deref(),
            Some("GitHub")
        );
        // 2. Case-insensitive + whitespace-trimmed match
        assert_eq!(
            payload.find_backup_codes_key("github").as_deref(),
            Some("GitHub")
        );
        assert_eq!(
            payload.find_backup_codes_key("Chess.com").as_deref(),
            Some(" chess.com ")
        );
        assert_eq!(
            payload.find_backup_codes_key("  CHESS.COM  ").as_deref(),
            Some(" chess.com ")
        );
        // 3. Normalized domain/TLD + space/punctuation stripping
        assert_eq!(
            payload.find_backup_codes_key("Chess").as_deref(),
            Some(" chess.com ")
        );
        assert_eq!(
            payload.find_backup_codes_key("Epic Games").as_deref(),
            Some("EpicGames")
        );
        assert_eq!(
            payload.find_backup_codes_key("epic-games.io").as_deref(),
            Some("EpicGames")
        );
        assert_eq!(
            payload.find_backup_codes_key("proton.me").as_deref(),
            Some("Proton")
        );
        assert_eq!(
            payload.find_backup_codes_key("github.com").as_deref(),
            Some("GitHub")
        );
        assert_eq!(payload.find_backup_codes_key("NonExistent"), None);

        // Mutations reuse the resolved key rather than splitting across duplicate keys
        let added_key = payload.add_backup_codes("Chess", &["ch-9999".to_string()]);
        assert_eq!(added_key, " chess.com ");
        assert!(!payload.backups.contains_key("Chess"));
        assert_eq!(
            payload.get_backup_codes_for("Chess.com"),
            vec!["ch-2222".to_string(), "ch-9999".to_string()]
        );

        let taken = payload.take_backup_code_at("Chess.com", 0);
        assert_eq!(
            taken,
            Some((" chess.com ".to_string(), "ch-2222".to_string()))
        );
        payload.restore_backup_code("Chess", "ch-2222".to_string());
        assert_eq!(
            payload.get_backup_codes_for("Chess.com"),
            vec!["ch-2222".to_string(), "ch-9999".to_string()]
        );
    }

    #[test]
    fn backup_codes_merge_per_account_and_top_level_and_attach_unmatched() {
        let mut payload = VaultPayload::default();
        let mut chess_entry = VaultEntry::default();
        chess_entry.email = "player@chess.com".to_string();
        chess_entry.backup_codes = vec!["per-entry-1".to_string(), "shared-dup".to_string()];
        payload.vault.insert("Chess.com".to_string(), chess_entry);

        payload.backups.insert(
            "Chess".to_string(),
            vec!["top-level-1".to_string(), "shared-dup".to_string()],
        );
        payload
            .backups
            .insert("LegacyWeirdName".to_string(), vec!["leg-1".to_string()]);

        // Seamless merge without duplicates
        assert_eq!(
            payload.get_backup_codes_for("Chess.com"),
            vec![
                "top-level-1".to_string(),
                "shared-dup".to_string(),
                "per-entry-1".to_string()
            ]
        );

        // All groups includes both matched ("Chess" -> Some("Chess.com")) and unmatched ("LegacyWeirdName" -> None)
        let groups = payload.all_backup_code_groups();
        assert_eq!(groups.len(), 2);
        let chess_group = groups.iter().find(|(k, _, _)| k == "Chess").unwrap();
        assert_eq!(chess_group.2.as_deref(), Some("Chess.com"));
        assert_eq!(chess_group.1.len(), 3);
        let orphan_group = groups
            .iter()
            .find(|(k, _, _)| k == "LegacyWeirdName")
            .unwrap();
        assert_eq!(orphan_group.2, None);

        // Attaching unmatched group merges into Chess.com's resolved bucket and removes old key
        let dest = payload.attach_backup_codes_group("LegacyWeirdName", "Chess.com");
        assert_eq!(dest, "Chess");
        assert!(!payload.backups.contains_key("LegacyWeirdName"));
        assert_eq!(
            payload.get_backup_codes_for("Chess.com"),
            vec![
                "top-level-1".to_string(),
                "shared-dup".to_string(),
                "per-entry-1".to_string(),
                "leg-1".to_string()
            ]
        );
    }

    #[test]
    fn categories_add_rename_delete_and_email_validation() {
        let mut payload = VaultPayload::default();
        let mut e = VaultEntry::default();
        e.section = "Work".to_string();
        payload.vault.insert("GitHub".to_string(), e);
        payload.section_settings.sections.insert(
            "Work".to_string(),
            SectionConfig {
                color: "#5EA2FF".to_string(),
                ..Default::default()
            },
        );

        assert!(payload.add_category("Finance"));
        assert!(!payload.add_category("finance"));
        assert_eq!(payload.all_categories(), vec!["Finance", "Work"]);

        assert!(payload.rename_category("Work", "Engineering"));
        assert_eq!(payload.vault["GitHub"].section, "Engineering");
        assert_eq!(payload.all_categories(), vec!["Engineering", "Finance"]);
        assert!(payload.section_settings.sections.contains_key("Engineering"));
        assert!(!payload.section_settings.sections.contains_key("Work"));

        assert!(payload.delete_category("Engineering"));
        assert!(payload.vault["GitHub"].section.is_empty());
        assert_eq!(payload.all_categories(), vec!["Finance"]);
        assert!(!payload.section_settings.sections.contains_key("Engineering"));

        assert!(is_valid_email("alice@gmail.com"));
        assert!(is_valid_email("user+tag@10minutemail.net"));
        assert!(is_valid_email("me@sub.temp-mail.xyz"));
        assert!(!is_valid_email(""));
        assert!(!is_valid_email("notanemail"));
        assert!(!is_valid_email("user@localhost"));
        assert!(!is_valid_email("user@domain."));
        assert!(!is_valid_email("bad space@gmail.com"));
    }

    #[tokio::test]
    async fn concurrent_save_vault_calls_do_not_collide_or_corrupt() {
        let dir = std::env::temp_dir().join(format!(
            "mp-test-concurrent-save-{}-{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        let path = dir.join("vault.enc");
        let salt = crypto::generate_salt();
        let params = Argon2Params::default();
        let key = crypto::derive_key_argon2id_with_params(b"concurrent-pw", &salt, params)
            .expect("derive");

        let mut handles = Vec::new();
        for i in 0..8usize {
            let p = path.clone();
            let k = key.clone();
            let mut payload = mock_payload();
            payload.add_category(&format!("Cat-{i}"));
            handles.push(tokio::spawn(async move {
                save_vault(&p, k.as_ref(), salt, params, &payload).await
            }));
        }

        for h in handles {
            h.await.expect("join").expect("concurrent save succeeds");
        }

        let loaded = load_vault(&path, key.as_ref()).await.expect("decrypt final vault");
        assert!(loaded.vault.contains_key("GitHub"));

        let mut rd = tokio::fs::read_dir(&dir).await.expect("read_dir");
        let mut leftover_tmp = 0usize;
        while let Some(entry) = rd.next_entry().await.expect("next_entry") {
            let name = entry.file_name().to_string_lossy().to_string();
            if name.ends_with(".tmp") {
                leftover_tmp += 1;
            }
        }
        assert_eq!(leftover_tmp, 0, "no leftover .tmp files after concurrent saves");
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn change_master_password_rolls_back_safe_files_when_vault_save_fails() {
        let dir = std::env::temp_dir().join(format!(
            "mp-test-rollback-safe-{}-{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        let vault_path = dir.join("vault.enc");
        let old_salt = crypto::generate_salt();
        let new_salt = crypto::generate_salt();
        let params = Argon2Params::default();
        let old_key =
            crypto::derive_key_argon2id_with_params(b"old-strong-password", &old_salt, params)
                .expect("old key");
        let new_key =
            crypto::derive_key_argon2id_with_params(b"new-strong-password", &new_salt, params)
                .expect("new key");

        let src_a = dir.join("secret_a.txt");
        let src_b = dir.join("secret_b.txt");
        tokio::fs::create_dir_all(&dir).await.expect("mkdir");
        tokio::fs::write(&src_a, b"alpha-secret-bytes").await.expect("write a");
        tokio::fs::write(&src_b, b"beta-secret-bytes").await.expect("write b");

        let meta_a = crate::safe::add_safe_file(
            &dir,
            &src_a,
            "note a".into(),
            &old_key,
            old_salt,
            params,
        )
        .await
        .expect("add a");
        let meta_b = crate::safe::add_safe_file(
            &dir,
            &src_b,
            "note b".into(),
            &old_key,
            old_salt,
            params,
        )
        .await
        .expect("add b");

        let mut payload = mock_payload();
        payload.safe_files = vec![meta_a.clone(), meta_b.clone()];
        save_vault(&vault_path, old_key.as_ref(), old_salt, params, &payload)
            .await
            .expect("save initial vault");

        // Stage re-encrypted copies under new_key
        let mut staged = Vec::new();
        for meta in &payload.safe_files {
            let dest_path = crate::safe::safe_file_path(&dir, &meta.id).expect("safe path");
            let plain = crate::safe::read_safe_file(&dir, meta, &old_key)
                .await
                .expect("read old safe");
            let enc = crypto::encrypt_vault_v3_with_key(
                plain.as_slice(),
                new_key.as_ref(),
                new_salt,
                params,
            )
            .expect("encrypt new");
            let tmp_path = unique_sibling_path(&dest_path, "tmp");
            write_temp_file_exclusive(&tmp_path, &enc, false)
                .await
                .expect("write staged tmp");
            staged.push((tmp_path, dest_path));
        }

        // Simulate vault.enc save failure (e.g. disk full / read-only error)
        let res = commit_rotated_safe_files_and_vault(staged, || async {
            Err(VaultError::Io(std::io::Error::other("simulated disk full")))
        })
        .await;
        assert!(res.is_err());

        // Both safe files MUST be rolled back intact and still decrypt with old_key!
        let back_a = crate::safe::read_safe_file(&dir, &meta_a, &old_key)
            .await
            .expect("safe file A rolled back to old key");
        let back_b = crate::safe::read_safe_file(&dir, &meta_b, &old_key)
            .await
            .expect("safe file B rolled back to old key");
        assert_eq!(back_a.as_slice(), b"alpha-secret-bytes");
        assert_eq!(back_b.as_slice(), b"beta-secret-bytes");

        // Verify no leftover .tmp or .bak files inside safe_files dir
        let safe_dir = crate::safe::safe_file_path(&dir, &meta_a.id)
            .expect("safe path")
            .parent()
            .expect("safe dir")
            .to_path_buf();
        let mut rd = tokio::fs::read_dir(&safe_dir).await.expect("read safe_dir");
        while let Some(entry) = rd.next_entry().await.expect("next_entry") {
            let name = entry.file_name().to_string_lossy().to_string();
            assert!(!name.ends_with(".tmp"), "unexpected leftover tmp: {name}");
            assert!(!name.ends_with(".bak"), "unexpected leftover bak: {name}");
        }

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[test]
    fn zeroize_clears_section_settings_and_payload_secrets() {
        let mut payload = mock_payload();
        payload.section_settings.theme = Some(serde_json::json!("dark"));
        payload.section_settings.auto_lock_time = Some(300);
        payload.section_settings.custom_font = Some("Mono".to_string());
        payload.section_settings.sections.insert(
            "Work".to_string(),
            SectionConfig {
                color: "#5EA2FF".to_string(),
                starred: true,
                pinned: true,
                order: Some(1),
            },
        );
        payload.categories.push("Finance".to_string());

        payload.zeroize();

        assert!(payload.vault.is_empty());
        assert!(payload.backups.is_empty());
        assert!(payload.wallets.is_empty());
        assert!(payload.safe_files.is_empty());
        assert!(payload.categories.is_empty());
        assert!(payload.section_settings.theme.is_none());
        assert!(payload.section_settings.auto_lock_time.is_none());
        assert!(payload.section_settings.custom_font.is_none());
        assert!(payload.section_settings.sections.is_empty());
    }

    #[tokio::test]
    async fn private_atomic_writes_and_rename_backup_codes_key() {
        let dir = std::env::temp_dir().join(format!(
            "mp-test-priv-write-{}-{}",
            std::process::id(),
            rand::random::<u32>()
        ));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        let nested_async = dir.join("sub_async").join("secret.bin");
        let nested_sync = dir.join("sub_sync").join("secret.txt");

        write_file_atomic_private(&nested_async, b"async-secret", false)
            .await
            .expect("async private write");
        write_file_atomic_private_sync(&nested_sync, b"sync-secret")
            .expect("sync private write");

        assert_eq!(tokio::fs::read(&nested_async).await.unwrap(), b"async-secret");
        assert_eq!(std::fs::read(&nested_sync).unwrap(), b"sync-secret");

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let f_mode_a = std::fs::metadata(&nested_async).unwrap().permissions().mode() & 0o777;
            let f_mode_s = std::fs::metadata(&nested_sync).unwrap().permissions().mode() & 0o777;
            let d_mode_a = std::fs::metadata(nested_async.parent().unwrap())
                .unwrap()
                .permissions()
                .mode()
                & 0o777;
            assert_eq!(f_mode_a, 0o600);
            assert_eq!(f_mode_s, 0o600);
            assert_eq!(d_mode_a, 0o700);
        }

        // Renaming a login migrates its top-level backup codes bucket
        let mut payload = mock_payload();
        payload.rename_backup_codes_key("GitHub", "GitHub Work");
        assert!(!payload.backups.contains_key("GitHub"));
        assert_eq!(
            payload.backups.get("GitHub Work").unwrap(),
            &vec!["code-1".to_string(), "code-2".to_string()]
        );

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[test]
    fn pinned_categories_sort_first_and_bulk_mutations_are_atomic() {
        let mut payload = VaultPayload::default();
        payload.add_category("Zebra");
        payload.add_category("Alpha");
        payload.add_category("Finance");

        assert_eq!(payload.all_categories(), vec!["Alpha", "Finance", "Zebra"]);
        assert!(payload.toggle_category_pinned("Zebra"));
        assert!(payload.is_category_pinned("zebra"));
        assert_eq!(payload.all_categories(), vec!["Zebra", "Alpha", "Finance"]);

        assert!(payload.set_category_color("Zebra", "#34D399"));
        assert_eq!(payload.category_color("zebra"), Some("#34D399"));

        // Serde compatibility: missing `pinned` defaults to false, existing `starred` counts as pinned
        let legacy: SectionConfig =
            serde_json::from_str(r##"{"color":"#fff","starred":true}"##).unwrap();
        assert!(!legacy.pinned);
        assert!(legacy.is_pinned());

        // Bulk quick-add parser handles pipe, comma, comments, and 2-column fallback
        let raw = "\n# header comment\nGitHub | dev@example.com | s3cr3t!A\nStripe, ops@example.com, p@ss,with,comma\nLocalTool | onlypw123\nGitHub | dup@example.com | ignored\n";
        let parsed = parse_bulk_quick_add(raw);
        assert_eq!(parsed.len(), 4);
        assert_eq!(parsed[1].2, "p@ss,with,comma");

        let (added, skipped) = payload.apply_bulk_quick_add(parsed, "Work", "2026-12-30T00:00:00Z");
        assert_eq!(added, 3);
        assert_eq!(skipped, 1);
        assert_eq!(payload.vault["GitHub"].section, "Work");

        // Bulk star & move & delete
        let targets = vec!["GitHub".to_string(), "Stripe".to_string()];
        assert_eq!(payload.bulk_set_starred(&targets, true, "2026-12-30T01:00:00Z"), 2);
        assert!(payload.vault["GitHub"].starred && payload.vault["Stripe"].starred);

        assert_eq!(
            payload.bulk_move_category(&targets, "Finance", "2026-12-30T02:00:00Z"),
            2
        );
        assert_eq!(payload.vault["GitHub"].section, "Finance");

        assert_eq!(payload.bulk_delete_entries(&targets), 2);
        assert!(!payload.vault.contains_key("GitHub"));
        assert!(!payload.vault.contains_key("Stripe"));
        assert!(payload.vault.contains_key("LocalTool"));
    }

    #[test]
    fn category_favorite_and_custom_color_persist_across_roundtrip() {
        let mut payload = VaultPayload::default();
        let mut e1 = VaultEntry::default();
        e1.section = "Work".to_string();
        e1.starred = true;
        e1.totp_secret = "JBSWY3DPEHPK3PXP".to_string();
        payload.vault.insert("GitHub".to_string(), e1);

        let mut e2 = VaultEntry::default();
        e2.section = "".to_string();
        payload.vault.insert("Scratch".to_string(), e2);

        assert!(payload.add_category("Finance"));
        assert!(payload.toggle_category_pinned("Finance"));
        assert!(payload.set_category_color("Finance", "ef4444"));
        assert_eq!(payload.category_color("finance"), Some("#EF4444"));
        assert!(!payload.set_category_color("Finance", "not-a-color"));

        // Counts
        assert_eq!(payload.category_count("work"), 1);
        assert_eq!(payload.category_count("Finance"), 0);
        assert_eq!(payload.favorites_count(), 1);
        assert_eq!(payload.uncategorized_count(), 1);
        assert_eq!(payload.totp_count(), 1);

        // JSON roundtrip preserves pinned & custom color
        let json = serde_json::to_string(&payload).expect("serialize");
        let mut decoded: VaultPayload = serde_json::from_str(&json).expect("deserialize");
        assert!(decoded.is_category_pinned("Finance"));
        assert_eq!(decoded.category_color("Finance"), Some("#EF4444"));
        assert_eq!(decoded.all_categories(), vec!["Finance", "Work"]);

        // Rename preserves pinned & color
        assert!(decoded.rename_category("Finance", "Banking"));
        assert!(decoded.is_category_pinned("Banking"));
        assert_eq!(decoded.category_color("Banking"), Some("#EF4444"));

        // Clear color returns None
        assert!(decoded.set_category_color("Banking", ""));
        assert_eq!(decoded.category_color("Banking"), None);

        // Backward compatibility: null or missing color & pinned deserialize cleanly
        let legacy_null: SectionConfig =
            serde_json::from_str(r#"{"color":null}"#).expect("null color");
        assert!(legacy_null.color.is_empty());
        assert!(!legacy_null.is_pinned());
        let legacy_empty: SectionConfig = serde_json::from_str(r#"{}"#).expect("empty config");
        assert!(legacy_empty.color.is_empty());
        assert!(!legacy_empty.is_pinned());
    }

    #[test]
    fn natural_alphanumeric_category_ordering_and_rename_updates_accounts_preserving_meta() {
        let mut payload = VaultPayload::default();
        for name in ["zebra", "10Cloud", "2FA", "Alpha", "beta", "Item 10", "Item 2"] {
            payload.add_category(name);
        }
        // Without any pinned categories: digits 0-9 (natural numeric) first, then A-Z case-insensitive
        assert_eq!(
            payload.all_categories(),
            vec!["2FA", "10Cloud", "Alpha", "beta", "Item 2", "Item 10", "zebra"]
        );

        // Pin two categories: pinned group sorts first in natural alphanumeric order, then unpinned
        assert!(payload.toggle_category_pinned("zebra"));
        assert!(payload.toggle_category_pinned("10Cloud"));
        assert!(payload.toggle_category_pinned("2FA"));
        assert_eq!(
            payload.all_categories(),
            vec!["2FA", "10Cloud", "zebra", "Alpha", "beta", "Item 2", "Item 10"]
        );

        // Attach accounts to "zebra", set custom color, rename -> preserves pinned + color + updates all accounts
        assert!(payload.set_category_color("zebra", "#10B981"));
        let mut e1 = VaultEntry::default();
        e1.section = "zebra".to_string();
        let mut e2 = VaultEntry::default();
        e2.section = "Zebra".to_string();
        payload.vault.insert("Acc1".to_string(), e1);
        payload.vault.insert("Acc2".to_string(), e2);

        assert!(payload.rename_category("zebra", "Chess"));
        assert!(payload.is_category_pinned("Chess"));
        assert_eq!(payload.category_color("Chess"), Some("#10B981"));
        assert_eq!(payload.vault["Acc1"].section, "Chess");
        assert_eq!(payload.vault["Acc2"].section, "Chess");
        assert_eq!(payload.category_count("Chess"), 2);
        assert_eq!(
            payload.all_categories(),
            vec!["2FA", "10Cloud", "Chess", "Alpha", "beta", "Item 2", "Item 10"]
        );
    }

    #[tokio::test]
    async fn vault_entry_icon_roundtrips_and_legacy_json_defaults_to_none() {
        let mut payload = VaultPayload::default();
        let mut custom = VaultEntry::default();
        custom.email = "player@example.com".to_string();
        custom.password = "SuperSecret#99".to_string();
        custom.icon = Some("chess".to_string());
        payload.vault.insert("FullMeta".to_string(), custom);

        let mut auto = VaultEntry::default();
        auto.email = "dev@example.com".to_string();
        payload.vault.insert("GitHub".to_string(), auto);

        let dir = std::env::temp_dir().join(format!("mp_icon_rt_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("vault.dat");

        let salt = crypto::generate_salt();
        let params = Argon2Params::default();
        let key = crypto::derive_key_argon2id_with_params(b"MasterPass#2026!", &salt, params)
            .expect("derive");
        save_vault(&path, key.as_ref(), salt, params, &payload)
            .await
            .expect("save");
        let loaded = load_vault(&path, key.as_ref()).await.expect("load");
        assert_eq!(loaded.vault["FullMeta"].icon.as_deref(), Some("chess"));
        assert_eq!(loaded.vault["GitHub"].icon, None);

        // Legacy entry JSON without `icon` deserializes cleanly to None
        let legacy: VaultEntry =
            serde_json::from_str(r#"{"email":"old@example.com","password":"pw"}"#)
                .expect("legacy entry");
        assert_eq!(legacy.icon, None);
        assert!(legacy.name.is_empty());
        assert_eq!(legacy.display_name("LegacyService"), "LegacyService");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn duplicate_display_names_crud_and_legacy_vault_compat() {
        // 1. Legacy vault JSON without any `name` field loads seamlessly
        let legacy_json = r#"{
            "vault": {
                "LegacyGitHub": {
                    "email": "old@example.com",
                    "password": "OldPassword!123",
                    "section": "Work"
                }
            }
        }"#;
        let mut payload: VaultPayload = serde_json::from_str(legacy_json).expect("legacy vault");
        assert_eq!(payload.login_display_name("LegacyGitHub"), "LegacyGitHub");
        assert!(payload.vault["LegacyGitHub"].name.is_empty());

        // 2. Create two accounts with the EXACT same Display Name in different categories & icons
        let mut main_chess = VaultEntry::default();
        main_chess.email = "chess@example.com".to_string();
        main_chess.password = "ChessPass!1234".to_string();
        main_chess.section = "Chess".to_string();
        main_chess.icon = Some("chess".to_string());
        let id_chess = payload.upsert_login(None, "Main", main_chess);

        let mut main_discord = VaultEntry::default();
        main_discord.email = "discord@example.com".to_string();
        main_discord.password = "DiscordPass!5678".to_string();
        main_discord.section = "Discords".to_string();
        main_discord.icon = Some("discord".to_string());
        let id_discord = payload.upsert_login(None, "Main", main_discord);

        assert_ne!(id_chess, id_discord);
        assert_eq!(payload.vault.len(), 3);
        assert_eq!(payload.login_display_name(&id_chess), "Main");
        assert_eq!(payload.login_display_name(&id_discord), "Main");
        assert_eq!(payload.vault[&id_chess].icon.as_deref(), Some("chess"));
        assert_eq!(payload.vault[&id_discord].icon.as_deref(), Some("discord"));

        // Matching helper finds both duplicate display names deterministically
        let matches = payload.find_matching_login_ids("Main");
        assert_eq!(matches.len(), 2);
        assert!(matches.contains(&id_chess));
        assert!(matches.contains(&id_discord));

        // 3. Edit, star, and move one duplicate without affecting the other
        let mut edited_discord = payload.vault[&id_discord].clone();
        edited_discord.password = "RotatedDiscord!9999".to_string();
        let id_discord_after = payload.upsert_login(Some(&id_discord), "Main", edited_discord);
        assert_eq!(id_discord_after, id_discord);
        assert_eq!(payload.vault[&id_chess].password, "ChessPass!1234");
        assert_eq!(payload.vault[&id_discord].password, "RotatedDiscord!9999");

        assert_eq!(
            payload.bulk_set_starred(std::slice::from_ref(&id_discord), true, "2026-12-31T00:00:00Z"),
            1
        );
        assert!(!payload.vault[&id_chess].starred);
        assert!(payload.vault[&id_discord].starred);

        assert_eq!(
            payload.bulk_move_category(std::slice::from_ref(&id_discord), "Social", "2026-12-31T00:01:00Z"),
            1
        );
        assert_eq!(payload.vault[&id_chess].section, "Chess");
        assert_eq!(payload.vault[&id_discord].section, "Social");

        // 4. Encrypted save/load roundtrip preserves both duplicates & legacy entry intact
        let dir = std::env::temp_dir().join(format!("mp_dup_names_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("vault.enc");
        let salt = crypto::generate_salt();
        let params = Argon2Params {
            m_cost: 8192,
            t_cost: 1,
            p_cost: 1,
        };
        let key = crypto::derive_key_argon2id_with_params(b"DupTestMaster#2026!", &salt, params)
            .expect("derive");
        save_vault(&path, key.as_ref(), salt, params, &payload)
            .await
            .expect("save");
        let mut reloaded = load_vault(&path, key.as_ref()).await.expect("load");
        assert_eq!(reloaded.vault.len(), 3);
        assert_eq!(reloaded.login_display_name("LegacyGitHub"), "LegacyGitHub");
        assert_eq!(reloaded.login_display_name(&id_chess), "Main");
        assert_eq!(reloaded.login_display_name(&id_discord), "Main");
        assert_eq!(reloaded.vault[&id_chess].icon.as_deref(), Some("chess"));
        assert_eq!(reloaded.vault[&id_discord].icon.as_deref(), Some("discord"));

        // 5. Deleting one duplicate leaves the other untouched
        assert_eq!(
            reloaded.bulk_delete_entries(std::slice::from_ref(&id_chess)),
            1
        );
        assert!(!reloaded.vault.contains_key(&id_chess));
        assert!(reloaded.vault.contains_key(&id_discord));
        assert_eq!(reloaded.login_display_name(&id_discord), "Main");
        assert_eq!(reloaded.vault[&id_discord].email, "discord@example.com");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
