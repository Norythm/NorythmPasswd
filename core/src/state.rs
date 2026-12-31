use std::path::PathBuf;
use std::sync::{Arc, RwLock};

use zeroize::Zeroizing;

use crate::crypto::{Argon2Params, KEY_LEN, SALT_LEN};
use crate::vault::VaultPayload as Vault;

#[derive(Debug, Clone, Default)]
pub struct AppState {
    pub vault: Arc<RwLock<Option<Vault>>>,
    pub master_key: Arc<RwLock<Option<Zeroizing<[u8; KEY_LEN]>>>>,
    pub salt: Arc<RwLock<Option<Zeroizing<[u8; SALT_LEN]>>>>,
    pub argon2_params: Arc<RwLock<Option<Zeroizing<Argon2Params>>>>,
    pub vault_dir: Arc<RwLock<Option<PathBuf>>>,
}

impl AppState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> Option<Vault> {
        self.vault.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    pub fn set_vault(&self, payload: Vault) {
        let mut guard = self.vault.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(payload);
    }

    pub fn unlock(&self, key: Zeroizing<[u8; KEY_LEN]>) {
        let mut guard = self.master_key.write().unwrap_or_else(|e| e.into_inner());
        *guard = Some(key);
    }

    pub fn unlock_with_kdf(
        &self,
        key: Zeroizing<[u8; KEY_LEN]>,
        salt: [u8; SALT_LEN],
        params: Argon2Params,
    ) {
        *self.master_key.write().unwrap_or_else(|e| e.into_inner()) = Some(key);
        *self.salt.write().unwrap_or_else(|e| e.into_inner()) = Some(Zeroizing::new(salt));
        *self
            .argon2_params
            .write()
            .unwrap_or_else(|e| e.into_inner()) = Some(Zeroizing::new(params));
    }

    pub fn salt(&self) -> Option<[u8; SALT_LEN]> {
        self.salt
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|s| **s)
    }

    pub fn argon2_params(&self) -> Option<Argon2Params> {
        self.argon2_params
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .as_ref()
            .map(|p| **p)
    }

    pub fn lock(&self) {
        *self.master_key.write().unwrap_or_else(|e| e.into_inner()) = None;
        *self.salt.write().unwrap_or_else(|e| e.into_inner()) = None;
        *self
            .argon2_params
            .write()
            .unwrap_or_else(|e| e.into_inner()) = None;
        *self.vault.write().unwrap_or_else(|e| e.into_inner()) = None;
    }

    pub fn is_unlocked(&self) -> bool {
        self.master_key
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .is_some()
    }
}
