use std::path::{Path, PathBuf};

use masterpasswd_core::crypto::SALT_LEN;
use masterpasswd_core::vault;
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::theme::{AppTheme, CustomColors, FontPreference, UiDensity};

fn default_true() -> bool {
    true
}

fn default_sidebar_width() -> f32 {
    236.0
}

fn default_list_pane_width() -> f32 {
    340.0
}

fn default_inspector_width() -> f32 {
    420.0
}

pub const LIST_PANE_MIN_W: f32 = 240.0;
pub const LIST_PANE_MAX_W: f32 = 520.0;
pub const INSPECTOR_MIN_W: f32 = 340.0;
pub const INSPECTOR_MAX_W: f32 = 640.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ViewMode {
    #[default]
    Grid,
    List,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub vault_path: Option<String>,
    #[serde(default)]
    pub lang: Lang,
    #[serde(default)]
    pub theme: AppTheme,
    #[serde(default)]
    pub custom_colors: CustomColors,
    #[serde(default)]
    pub font_pref: FontPreference,
    #[serde(default)]
    pub ui_density: UiDensity,
    #[serde(default)]
    pub view_mode: ViewMode,
    #[serde(default = "default_sidebar_width")]
    pub sidebar_width: f32,
    #[serde(default = "default_list_pane_width")]
    pub list_pane_width: f32,
    #[serde(default = "default_inspector_width")]
    pub inspector_width: f32,
    #[serde(default = "default_true")]
    pub auto_check_updates: bool,
    #[serde(default)]
    pub auto_fetch_logos: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            vault_path: None,
            lang: Lang::default(),
            theme: AppTheme::default(),
            custom_colors: CustomColors::default(),
            font_pref: FontPreference::default(),
            ui_density: UiDensity::default(),
            view_mode: ViewMode::default(),
            sidebar_width: default_sidebar_width(),
            list_pane_width: default_list_pane_width(),
            inspector_width: default_inspector_width(),
            auto_check_updates: true,
            auto_fetch_logos: false,
        }
    }
}

pub fn icon_cache_dir() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        return b.config_dir().join("norythmpasswd").join("icon_cache");
    }
    PathBuf::from(".np_icon_cache")
}

pub fn get_config_path() -> PathBuf {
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

pub fn load_app_config() -> AppConfig {
    let path = get_config_path();
    if let Ok(content) = std::fs::read_to_string(&path) {
        if let Ok(cfg) = serde_json::from_str::<AppConfig>(&content) {
            return cfg;
        }
    }
    AppConfig::default()
}

pub fn save_app_config(cfg: &AppConfig) {
    let path = get_config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut obj = std::fs::read_to_string(&path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&s).ok())
        .unwrap_or_default();

    if let Some(ref vp) = cfg.vault_path {
        if !vp.trim().is_empty() {
            obj.insert(
                "vault_path".to_string(),
                serde_json::Value::String(vp.clone()),
            );
        }
    }
    if let Ok(v) = serde_json::to_value(cfg.lang) {
        obj.insert("lang".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.theme) {
        obj.insert("theme".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(&cfg.custom_colors) {
        obj.insert("custom_colors".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.font_pref) {
        obj.insert("font_pref".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.ui_density) {
        obj.insert("ui_density".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.view_mode) {
        obj.insert("view_mode".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.sidebar_width.clamp(58.0, 300.0)) {
        obj.insert("sidebar_width".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.list_pane_width.clamp(LIST_PANE_MIN_W, LIST_PANE_MAX_W)) {
        obj.insert("list_pane_width".to_string(), v);
    }
    if let Ok(v) = serde_json::to_value(cfg.inspector_width.clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W)) {
        obj.insert("inspector_width".to_string(), v);
    }
    obj.insert(
        "auto_check_updates".to_string(),
        serde_json::Value::Bool(cfg.auto_check_updates),
    );
    obj.insert(
        "auto_fetch_logos".to_string(),
        serde_json::Value::Bool(cfg.auto_fetch_logos),
    );

    if let Ok(serialized) = serde_json::to_string_pretty(&serde_json::Value::Object(obj)) {
        let _ = vault::write_file_atomic_private_sync(&path, serialized.as_bytes());
    }
}

pub fn license_key_path() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        return b.config_dir().join("norythmpasswd").join("license.key");
    }
    PathBuf::from(".license.key")
}

fn legacy_license_key_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.config_dir().join("masterpasswd").join("license.key"))
}

pub fn load_license_key() -> Option<String> {
    let primary = license_key_path();
    let content = std::fs::read_to_string(&primary)
        .ok()
        .or_else(|| legacy_license_key_path().and_then(|p| std::fs::read_to_string(p).ok()))?;
    let trimmed = content.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn save_license_key(token: &str) -> Result<(), String> {
    let path = license_key_path();
    vault::write_file_atomic_private_sync(&path, token.trim().as_bytes())
        .map_err(|e| e.to_string())
}

pub fn remove_license_key() -> Result<(), String> {
    for path in [Some(license_key_path()), legacy_license_key_path()]
        .into_iter()
        .flatten()
    {
        if path.exists() {
            std::fs::remove_file(&path).map_err(|e| e.to_string())?;
        }
    }
    for ref_path in [Some(license_ref_path()), legacy_license_ref_path()]
        .into_iter()
        .flatten()
    {
        if ref_path.exists() {
            let _ = std::fs::remove_file(&ref_path);
        }
    }
    Ok(())
}

pub fn license_ref_path() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        return b.config_dir().join("norythmpasswd").join("license.ref");
    }
    PathBuf::from(".license.ref")
}

fn legacy_license_ref_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.config_dir().join("masterpasswd").join("license.ref"))
}

pub fn load_license_ref() -> Option<String> {
    let primary = license_ref_path();
    let content = std::fs::read_to_string(&primary)
        .ok()
        .or_else(|| legacy_license_ref_path().and_then(|p| std::fs::read_to_string(p).ok()))?;
    let trimmed = content.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

pub fn save_license_ref(activation_key: &str) -> Result<(), String> {
    let path = license_ref_path();
    vault::write_file_atomic_private_sync(&path, activation_key.trim().as_bytes())
        .map_err(|e| e.to_string())
}

pub fn remove_license_ref() {
    for ref_path in [Some(license_ref_path()), legacy_license_ref_path()]
        .into_iter()
        .flatten()
    {
        if ref_path.exists() {
            let _ = std::fs::remove_file(&ref_path);
        }
    }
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

pub fn resolve_default_vault_path() -> PathBuf {
    if let Ok(env_path) = std::env::var("NP_VAULT").or_else(|_| std::env::var("MP_VAULT")) {
        if !env_path.trim().is_empty() {
            return resolve_abs(&PathBuf::from(env_path.trim()));
        }
    }

    let cfg = load_app_config();
    if let Some(ref s) = cfg.vault_path {
        if !s.trim().is_empty() {
            return resolve_abs(&PathBuf::from(s.trim()));
        }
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
        let cwd_vault = PathBuf::from("vault.enc");
        if cwd_vault.exists() {
            return resolve_abs(&cwd_vault);
        }
        if let Some(found) = vault::find_vault_file() {
            return found;
        }
        return np_base.join("vault.enc");
    }

    let cwd_vault = PathBuf::from("vault.enc");
    if cwd_vault.exists() {
        return resolve_abs(&cwd_vault);
    }

    PathBuf::from(".norythmpasswd").join("vault.enc")
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn license_paths_live_under_norythmpasswd_config_dir() {
        let key_path = license_key_path();
        let ref_path = license_ref_path();
        assert!(key_path.ends_with("license.key") || key_path == Path::new(".license.key"));
        assert!(ref_path.ends_with("license.ref") || ref_path == Path::new(".license.ref"));
        if directories::BaseDirs::new().is_some() {
            assert!(
                key_path.to_string_lossy().contains("norythmpasswd"),
                "expected unified norythmpasswd dir, got {}",
                key_path.display()
            );
            assert!(
                ref_path.to_string_lossy().contains("norythmpasswd"),
                "expected unified norythmpasswd dir, got {}",
                ref_path.display()
            );
        }
    }

    #[test]
    fn resizable_layout_widths_and_view_mode_serialize_cleanly() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.sidebar_width, 236.0);
        assert_eq!(cfg.list_pane_width, 340.0);
        assert_eq!(cfg.inspector_width, 420.0);
        assert_eq!(cfg.view_mode, ViewMode::Grid);

        // Old config.json without view_mode / inspector_width still deserializes cleanly with defaults
        let legacy: AppConfig =
            serde_json::from_str(r#"{"sidebar_width": 160.0}"#).expect("legacy config");
        assert_eq!(legacy.sidebar_width, 160.0);
        assert_eq!(legacy.list_pane_width, 340.0);
        assert_eq!(legacy.inspector_width, 420.0);
        assert_eq!(legacy.view_mode, ViewMode::Grid);

        let custom = AppConfig {
            sidebar_width: 248.0,
            list_pane_width: 410.0,
            inspector_width: 480.0,
            view_mode: ViewMode::List,
            ..Default::default()
        };
        let raw = serde_json::to_string(&custom).unwrap();
        let parsed: AppConfig = serde_json::from_str(&raw).unwrap();
        assert_eq!(parsed.sidebar_width, 248.0);
        assert_eq!(parsed.list_pane_width, 410.0);
        assert_eq!(parsed.inspector_width, 480.0);
        assert_eq!(parsed.view_mode, ViewMode::List);
    }
}
