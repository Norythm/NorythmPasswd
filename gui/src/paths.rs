use std::path::{Path, PathBuf};

use masterpasswd_core::crypto::SALT_LEN;
use masterpasswd_core::vault;

fn get_config_path() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        let np_path = b.config_dir().join("norythmpasswd").join("config.json");
        if np_path.exists() {
            return np_path;
        }
        let mp_path = b.config_dir().join("masterpasswd").join("config.json");
        if mp_path.exists() {
            return mp_path;
        }
        return np_path;
    }
    PathBuf::from(".np_config.json")
}

fn resolve_abs(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(p)
    } else {
        p.to_path_buf()
    }
}

/// Auto-detect vault.enc using the same env / config / XDG resolution order as the CLI.
pub fn resolve_default_vault_path() -> PathBuf {
    if let Ok(env_path) = std::env::var("NP_VAULT").or_else(|_| std::env::var("MP_VAULT")) {
        if !env_path.trim().is_empty() {
            return resolve_abs(&PathBuf::from(env_path.trim()));
        }
    }

    let cfg_path = get_config_path();
    if cfg_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&cfg_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(s) = val.get("vault_path").and_then(|x| x.as_str()) {
                    if !s.trim().is_empty() {
                        return resolve_abs(&PathBuf::from(s.trim()));
                    }
                }
            }
        }
    }

    let cwd_vault = PathBuf::from("vault.enc");
    if cwd_vault.exists() {
        return resolve_abs(&cwd_vault);
    }

    if let Some(base) = directories::BaseDirs::new() {
        let np_base = base.data_local_dir().join("norythmpasswd");
        let mp_base = base.data_local_dir().join("masterpasswd");
        if np_base.join("vault.enc").exists() {
            return np_base.join("vault.enc");
        }
        if mp_base.join("vault.enc").exists() {
            return mp_base.join("vault.enc");
        }
        if let Some(found) = vault::find_vault_file() {
            return found;
        }
        return np_base.join("vault.enc");
    }

    PathBuf::from(".norythmpasswd").join("vault.enc")
}

/// Read companion legacy `.salt` or `security_cfg.json` salt for V1/V2 vault upgrade.
pub fn read_legacy_salt_for_vault(vault_path: &Path) -> Option<Vec<u8>> {
    let salt_path = vault_path.with_extension("salt");
    if salt_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&salt_path) {
            if let Ok(bytes) = hex::decode(content.trim()) {
                if bytes.len() == SALT_LEN {
                    return Some(bytes);
                }
            }
        }
    }

    if let Some(parent) = vault_path.parent() {
        if let Some(hex_salt) = vault::read_salt(parent) {
            if let Ok(bytes) = hex::decode(hex_salt.trim()) {
                return Some(bytes);
            }
            return Some(hex_salt.into_bytes());
        }
    }

    None
}
