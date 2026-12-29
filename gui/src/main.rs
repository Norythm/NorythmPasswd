mod clipboard;
mod paths;
mod views;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::widget::{
    button, column, container, horizontal_rule, horizontal_space, row, text, text_input,
};
use iced::{Color, Element, Length, Padding, Subscription, Task, Theme};
use masterpasswd_core::audit::{self, AuditReport, BreachedEntry};
use masterpasswd_core::backup::{self, MergeStats};
use masterpasswd_core::crypto::{self, Argon2Params};
use masterpasswd_core::passgen::{self, PasswordOptions};
use masterpasswd_core::state::AppState;
use masterpasswd_core::vault::{self, LoadedVault, VaultEntry, VaultPayload};
use zeroize::Zeroize;

const DEFAULT_AUTO_LOCK_SECS: u64 = 15 * 60;

pub type LoadedVaultSlot = Arc<Mutex<Option<LoadedVault>>>;
pub type UnlockPayload = (PathBuf, LoadedVaultSlot, bool);

fn main() -> iced::Result {
    iced::application(App::title, App::update, App::view)
        .subscription(App::subscription)
        .theme(App::theme)
        .window_size((1220.0, 780.0))
        .run_with(App::new)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Logins,
    Totp,
    Audit,
    Backups,
    Wallets,
    Safe,
    Settings,
}

#[derive(Debug, Clone)]
pub struct EditorState {
    pub original_service: Option<String>,
    pub service: String,
    pub email: String,
    pub password: String,
    pub section: String,
    pub totp_secret: String,
    pub phone: String,
    pub notes: String,
    pub starred: bool,
}

impl EditorState {
    fn new_empty() -> Self {
        Self {
            original_service: None,
            service: String::new(),
            email: String::new(),
            password: String::new(),
            section: String::new(),
            totp_secret: String::new(),
            phone: String::new(),
            notes: String::new(),
            starred: false,
        }
    }

    fn from_entry(service: &str, entry: &VaultEntry) -> Self {
        Self {
            original_service: Some(service.to_string()),
            service: service.to_string(),
            email: entry.email.clone(),
            password: entry.password.clone(),
            section: entry.section.clone(),
            totp_secret: entry.totp_secret.clone(),
            phone: entry.phone.clone(),
            notes: entry.notes.clone(),
            starred: entry.starred,
        }
    }

    fn zeroize_secrets(&mut self) {
        self.password.zeroize();
        self.totp_secret.zeroize();
        self.notes.zeroize();
        self.email.zeroize();
        self.phone.zeroize();
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    // Unlock / Create flow
    VaultPathChanged(String),
    BrowseVaultFile,
    BrowseNewVaultFile,
    VaultPathPicked(Option<PathBuf>),
    MasterPasswordChanged(String),
    ConfirmPasswordChanged(String),
    ToggleCreateMode(bool),
    SubmitUnlockOrCreate,
    VaultUnlocked(Result<UnlockPayload, String>),

    // Shell / Security
    SelectTab(NavTab),
    LockVault,
    Tick,
    UserActivity,

    // Logins & Editor
    SearchChanged(String),
    SelectSection(Option<String>),
    SelectService(String),
    ToggleRevealPassword,
    CopySecret { label: String, value: String },
    StartAddEntry,
    StartEditEntry(String),
    CancelEdit,
    EditorServiceChanged(String),
    EditorEmailChanged(String),
    EditorPasswordChanged(String),
    EditorSectionChanged(String),
    EditorTotpChanged(String),
    EditorPhoneChanged(String),
    EditorNotesChanged(String),
    EditorStarredChanged(bool),
    GeneratePassword(usize),
    SaveEntry,
    DeleteEntry(String),
    VaultSaved(Result<VaultPayload, String>),

    // Audit & HIBP
    RefreshAudit,
    RunHibpCheck,
    HibpCompleted(Result<Vec<BreachedEntry>, String>),

    // Backups & Restore
    BackupDirChanged(String),
    PickBackupDir,
    BackupDirPicked(Option<PathBuf>),
    RunGranularBackup,
    BackupCompleted(Result<Vec<PathBuf>, String>),
    RestoreFileChanged(String),
    PickRestoreFile,
    RestoreFilePicked(Option<PathBuf>),
    RestorePasswordChanged(String),
    RestoreOverwriteToggled(bool),
    RunRestoreBackup,
    RestoreCompleted(Result<(VaultPayload, String, MergeStats), String>),
}

struct App {
    app_state: AppState,
    vault_path_input: String,
    master_password: String,
    confirm_password: String,
    create_mode: bool,
    unlock_busy: bool,
    unlock_error: Option<String>,

    // Unlocked session
    active_tab: NavTab,
    vault_snapshot: Option<VaultPayload>,
    search_query: String,
    selected_section: Option<String>,
    selected_service: Option<String>,
    reveal_password: bool,
    editor: Option<EditorState>,
    saving: bool,
    status_banner: Option<(String, bool)>,

    // Audit
    audit_report: Option<AuditReport>,
    hibp_running: bool,
    hibp_results: Option<Vec<BreachedEntry>>,
    hibp_error: Option<String>,

    // Backups
    backup_dir_input: String,
    last_exported_backups: Vec<PathBuf>,
    backup_busy: bool,
    restore_file_input: String,
    restore_password: String,
    restore_overwrite: bool,
    restore_busy: bool,
    restore_summary: Option<String>,

    // Timers
    now_unix: u64,
    last_activity: Instant,
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let default_path = paths::resolve_default_vault_path();
        let create_mode = !default_path.exists();
        let default_backup_dir = default_path
            .parent()
            .map(|p| p.join("ENCRYPTED-BACKUPS"))
            .unwrap_or_else(|| PathBuf::from("ENCRYPTED-BACKUPS"));

        let app = Self {
            app_state: AppState::new(),
            vault_path_input: default_path.to_string_lossy().to_string(),
            master_password: String::new(),
            confirm_password: String::new(),
            create_mode,
            unlock_busy: false,
            unlock_error: None,

            active_tab: NavTab::Logins,
            vault_snapshot: None,
            search_query: String::new(),
            selected_section: None,
            selected_service: None,
            reveal_password: false,
            editor: None,
            saving: false,
            status_banner: None,

            audit_report: None,
            hibp_running: false,
            hibp_results: None,
            hibp_error: None,

            backup_dir_input: default_backup_dir.to_string_lossy().to_string(),
            last_exported_backups: Vec::new(),
            backup_busy: false,
            restore_file_input: String::new(),
            restore_password: String::new(),
            restore_overwrite: false,
            restore_busy: false,
            restore_summary: None,

            now_unix: current_unix_secs(),
            last_activity: Instant::now(),
        };

        (app, Task::none())
    }

    fn title(&self) -> String {
        if self.app_state.is_unlocked() {
            "NorythmPasswd — Offline Vault".to_string()
        } else {
            "NorythmPasswd — Unlock Vault".to_string()
        }
    }

    fn theme(&self) -> Theme {
        Theme::custom(
            "Norythm Dark".to_string(),
            iced::theme::Palette {
                background: Color::from_rgb(0.055, 0.064, 0.085),
                text: Color::from_rgb(0.90, 0.93, 0.96),
                primary: Color::from_rgb(0.24, 0.54, 0.95),
                success: Color::from_rgb(0.22, 0.70, 0.34),
                danger: Color::from_rgb(0.88, 0.27, 0.25),
            },
        )
    }

    fn subscription(&self) -> Subscription<Message> {
        let ticker = iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick);
        let activity = iced::event::listen_with(|event, _status, _id| match event {
            iced::Event::Mouse(
                iced::mouse::Event::ButtonPressed(_) | iced::mouse::Event::WheelScrolled { .. },
            )
            | iced::Event::Keyboard(iced::keyboard::Event::KeyPressed { .. }) => {
                Some(Message::UserActivity)
            }
            _ => None,
        });
        Subscription::batch([ticker, activity])
    }

    fn auto_lock_secs(&self) -> u64 {
        self.vault_snapshot
            .as_ref()
            .and_then(|v| v.section_settings.auto_lock_time)
            .filter(|&secs| secs >= 60)
            .unwrap_or(DEFAULT_AUTO_LOCK_SECS)
    }

    fn lock_and_clear(&mut self, reason: Option<String>) {
        self.app_state.lock();
        self.master_password.zeroize();
        self.confirm_password.zeroize();
        self.restore_password.zeroize();
        if let Some(mut ed) = self.editor.take() {
            ed.zeroize_secrets();
        }
        self.vault_snapshot = None;
        self.selected_service = None;
        self.selected_section = None;
        self.reveal_password = false;
        self.audit_report = None;
        self.hibp_results = None;
        self.hibp_error = None;
        self.hibp_running = false;
        self.saving = false;
        self.backup_busy = false;
        self.restore_busy = false;
        self.restore_summary = None;
        self.status_banner = None;
        self.unlock_error = reason;
        self.active_tab = NavTab::Logins;
    }

    fn refresh_audit(&mut self) {
        if let Some(ref payload) = self.vault_snapshot {
            self.audit_report = Some(audit::audit_vault(payload, audit::Utc::now()));
        }
    }

    fn persist_payload(&mut self, next_payload: VaultPayload) -> Task<Message> {
        let vault_path = PathBuf::from(self.vault_path_input.trim());
        let key_opt = self
            .app_state
            .master_key
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        let Some(key) = key_opt else {
            self.status_banner = Some(("Vault is locked.".to_string(), true));
            return Task::none();
        };
        let Some(salt) = self.app_state.salt() else {
            self.status_banner = Some(("Missing vault salt in memory.".to_string(), true));
            return Task::none();
        };
        let params = self.app_state.argon2_params().unwrap_or_default();

        self.saving = true;
        Task::perform(
            async move {
                vault::save_vault(&vault_path, key.as_ref(), salt, params, &next_payload)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(next_payload)
            },
            Message::VaultSaved,
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        if !matches!(message, Message::Tick) {
            self.last_activity = Instant::now();
        }

        match message {
            Message::UserActivity => Task::none(),

            Message::Tick => {
                self.now_unix = current_unix_secs();
                if self.app_state.is_unlocked() {
                    let timeout = Duration::from_secs(self.auto_lock_secs());
                    if self.last_activity.elapsed() >= timeout {
                        self.lock_and_clear(Some(
                            "Vault auto-locked after inactivity.".to_string(),
                        ));
                    }
                }
                Task::none()
            }

            Message::VaultPathChanged(path) => {
                self.create_mode = !PathBuf::from(path.trim()).exists();
                self.vault_path_input = path;
                self.unlock_error = None;
                Task::none()
            }

            Message::BrowseVaultFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Select vault.enc")
                        .add_filter("Vault Files", &["enc", "vault"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::VaultPathPicked,
            ),

            Message::BrowseNewVaultFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Create New V3 Vault")
                        .set_file_name("vault.enc")
                        .add_filter("Vault Files", &["enc"])
                        .save_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::VaultPathPicked,
            ),

            Message::VaultPathPicked(Some(path)) => {
                self.create_mode = !path.exists();
                self.vault_path_input = path.to_string_lossy().to_string();
                if let Some(parent) = path.parent() {
                    self.backup_dir_input = parent
                        .join("ENCRYPTED-BACKUPS")
                        .to_string_lossy()
                        .to_string();
                }
                self.unlock_error = None;
                Task::none()
            }

            Message::VaultPathPicked(None) => Task::none(),

            Message::MasterPasswordChanged(p) => {
                self.master_password = p;
                self.unlock_error = None;
                Task::none()
            }

            Message::ConfirmPasswordChanged(p) => {
                self.confirm_password = p;
                self.unlock_error = None;
                Task::none()
            }

            Message::ToggleCreateMode(create) => {
                self.create_mode = create;
                self.unlock_error = None;
                Task::none()
            }

            Message::SubmitUnlockOrCreate => {
                if self.unlock_busy {
                    return Task::none();
                }
                let path_str = self.vault_path_input.trim().to_string();
                if path_str.is_empty() {
                    self.unlock_error = Some("Vault file path cannot be empty.".to_string());
                    return Task::none();
                }
                if self.master_password.is_empty() {
                    self.unlock_error = Some("Master password cannot be empty.".to_string());
                    return Task::none();
                }

                let vault_path = PathBuf::from(&path_str);
                let is_create = self.create_mode || !vault_path.exists();

                if is_create && self.master_password != self.confirm_password {
                    self.unlock_error = Some("Master passwords do not match.".to_string());
                    return Task::none();
                }

                let mut password = std::mem::take(&mut self.master_password);
                self.confirm_password.zeroize();
                self.unlock_busy = true;
                self.unlock_error = None;

                Task::perform(
                    async move {
                        let res = if is_create {
                            let salt = crypto::generate_salt();
                            let params = Argon2Params::default();
                            let key = crypto::derive_key_argon2id_with_params(
                                password.as_bytes(),
                                &salt,
                                params,
                            )
                            .map_err(|e| format!("Key derivation failed: {e}"))?;
                            let payload = VaultPayload::default();
                            vault::save_vault(&vault_path, key.as_ref(), salt, params, &payload)
                                .await
                                .map_err(|e| format!("Failed to create V3 vault: {e}"))?;
                            Ok((
                                vault_path,
                                Arc::new(Mutex::new(Some(LoadedVault {
                                    payload,
                                    key,
                                    salt,
                                    params,
                                    upgraded: false,
                                }))),
                                true,
                            ))
                        } else {
                            let legacy_salt = paths::read_legacy_salt_for_vault(&vault_path);
                            let mut loaded = vault::load_vault_with_password(
                                &vault_path,
                                &password,
                                legacy_salt.as_deref(),
                            )
                            .await
                            .map_err(|_| {
                                "Invalid master password or corrupted vault file.".to_string()
                            })?;
                            if loaded.upgraded {
                                let _ = vault::save_vault(
                                    &vault_path,
                                    loaded.key.as_ref(),
                                    loaded.salt,
                                    loaded.params,
                                    &loaded.payload,
                                )
                                .await;
                                loaded.upgraded = false;
                            }
                            Ok((vault_path, Arc::new(Mutex::new(Some(loaded))), false))
                        };
                        password.zeroize();
                        res
                    },
                    Message::VaultUnlocked,
                )
            }

            Message::VaultUnlocked(Ok((vault_path, loaded_slot, created))) => {
                self.unlock_busy = false;
                let Some(loaded) = loaded_slot
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .take()
                else {
                    self.unlock_error = Some("Failed to transfer unlocked vault.".to_string());
                    return Task::none();
                };
                self.unlock_error = None;
                self.create_mode = false;
                self.vault_path_input = vault_path.to_string_lossy().to_string();
                if let Some(parent) = vault_path.parent() {
                    *self
                        .app_state
                        .vault_dir
                        .write()
                        .unwrap_or_else(|e| e.into_inner()) = Some(parent.to_path_buf());
                    self.backup_dir_input = parent
                        .join("ENCRYPTED-BACKUPS")
                        .to_string_lossy()
                        .to_string();
                }
                self.app_state
                    .unlock_with_kdf(loaded.key, loaded.salt, loaded.params);
                self.app_state.set_vault(loaded.payload.clone());
                self.vault_snapshot = Some(loaded.payload);
                self.refresh_audit();
                self.last_activity = Instant::now();
                self.status_banner = Some((
                    if created {
                        "Created new NPV3 Argon2id vault.".to_string()
                    } else {
                        "Vault unlocked.".to_string()
                    },
                    false,
                ));
                Task::none()
            }

            Message::VaultUnlocked(Err(err)) => {
                self.unlock_busy = false;
                self.unlock_error = Some(err);
                Task::none()
            }

            Message::SelectTab(tab) => {
                self.active_tab = tab;
                if tab == NavTab::Audit {
                    self.refresh_audit();
                }
                Task::none()
            }

            Message::LockVault => {
                self.lock_and_clear(None);
                Task::none()
            }

            Message::SearchChanged(q) => {
                self.search_query = q;
                Task::none()
            }

            Message::SelectSection(sec) => {
                self.selected_section = sec;
                Task::none()
            }

            Message::SelectService(name) => {
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                self.selected_service = Some(name);
                self.reveal_password = false;
                Task::none()
            }

            Message::ToggleRevealPassword => {
                self.reveal_password = !self.reveal_password;
                Task::none()
            }

            Message::CopySecret { label, value } => {
                if value.is_empty() {
                    self.status_banner = Some((format!("Nothing to copy for {label}."), true));
                    return Task::none();
                }
                match clipboard::copy_secret_with_autoclear(value, clipboard::CLIPBOARD_CLEAR_SECS)
                {
                    Ok(()) => {
                        self.status_banner = Some((
                            format!(
                                "Copied {label} (SHA-256 verified auto-clear in {}s).",
                                clipboard::CLIPBOARD_CLEAR_SECS
                            ),
                            false,
                        ));
                    }
                    Err(e) => {
                        self.status_banner = Some((e, true));
                    }
                }
                Task::none()
            }

            Message::StartAddEntry => {
                let mut ed = EditorState::new_empty();
                if let Some(ref sec) = self.selected_section {
                    if sec != "Uncategorized" {
                        ed.section = sec.clone();
                    }
                }
                self.editor = Some(ed);
                Task::none()
            }

            Message::StartEditEntry(service) => {
                if let Some(entry) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| v.vault.get(&service))
                {
                    self.editor = Some(EditorState::from_entry(&service, entry));
                }
                Task::none()
            }

            Message::CancelEdit => {
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                Task::none()
            }

            Message::EditorServiceChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.service = v;
                }
                Task::none()
            }

            Message::EditorEmailChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.email = v;
                }
                Task::none()
            }

            Message::EditorPasswordChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.password = v;
                }
                Task::none()
            }

            Message::EditorSectionChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.section = v;
                }
                Task::none()
            }

            Message::EditorTotpChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.totp_secret = v;
                }
                Task::none()
            }

            Message::EditorPhoneChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.phone = v;
                }
                Task::none()
            }

            Message::EditorNotesChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.notes = v;
                }
                Task::none()
            }

            Message::EditorStarredChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.starred = v;
                }
                Task::none()
            }

            Message::GeneratePassword(len) => {
                if let Some(ed) = self.editor.as_mut() {
                    let opts = PasswordOptions {
                        length: len,
                        ..Default::default()
                    };
                    if let Ok(pw) = passgen::generate_password(&opts) {
                        ed.password = pw;
                    }
                }
                Task::none()
            }

            Message::SaveEntry => {
                if self.saving {
                    return Task::none();
                }
                let Some(ed) = self.editor.clone() else {
                    return Task::none();
                };
                let service_name = ed.service.trim().to_string();
                if service_name.is_empty() {
                    self.status_banner = Some(("Service name cannot be empty.".to_string(), true));
                    return Task::none();
                }

                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };

                let mut entry = ed
                    .original_service
                    .as_ref()
                    .and_then(|old| next_payload.vault.remove(old))
                    .unwrap_or_default();

                entry.email = ed.email.trim().to_string();
                entry.password = ed.password;
                entry.section = ed.section.trim().to_string();
                entry.totp_secret = ed.totp_secret.trim().to_string();
                entry.phone = ed.phone.trim().to_string();
                entry.notes = ed.notes;
                entry.starred = ed.starred;
                entry.last_modified = audit::Utc::now().to_rfc3339();

                next_payload.vault.insert(service_name.clone(), entry);
                self.selected_service = Some(service_name);
                if let Some(mut old_ed) = self.editor.take() {
                    old_ed.zeroize_secrets();
                }
                self.persist_payload(next_payload)
            }

            Message::DeleteEntry(service) => {
                if self.saving {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                next_payload.vault.remove(&service);
                if self.selected_service.as_deref() == Some(service.as_str()) {
                    self.selected_service = None;
                }
                self.persist_payload(next_payload)
            }

            Message::VaultSaved(Ok(saved_payload)) => {
                self.saving = false;
                self.app_state.set_vault(saved_payload.clone());
                self.vault_snapshot = Some(saved_payload);
                self.refresh_audit();
                self.status_banner = Some(("Vault saved atomically (NPV3).".to_string(), false));
                Task::none()
            }

            Message::VaultSaved(Err(e)) => {
                self.saving = false;
                self.status_banner = Some((format!("Failed to save vault: {e}"), true));
                Task::none()
            }

            Message::RefreshAudit => {
                self.refresh_audit();
                Task::none()
            }

            Message::RunHibpCheck => {
                if self.hibp_running {
                    return Task::none();
                }
                let Some(payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                self.hibp_running = true;
                self.hibp_error = None;
                Task::perform(
                    async move {
                        audit::check_vault_hibp(&payload)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    Message::HibpCompleted,
                )
            }

            Message::HibpCompleted(Ok(results)) => {
                self.hibp_running = false;
                self.hibp_error = None;
                self.hibp_results = Some(results);
                Task::none()
            }

            Message::HibpCompleted(Err(e)) => {
                self.hibp_running = false;
                self.hibp_error = Some(e);
                Task::none()
            }

            Message::BackupDirChanged(d) => {
                self.backup_dir_input = d;
                Task::none()
            }

            Message::PickBackupDir => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Choose Encrypted Backup Directory")
                        .pick_folder()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::BackupDirPicked,
            ),

            Message::BackupDirPicked(Some(dir)) => {
                self.backup_dir_input = dir.to_string_lossy().to_string();
                Task::none()
            }

            Message::BackupDirPicked(None) => Task::none(),

            Message::RunGranularBackup => {
                if self.backup_busy {
                    return Task::none();
                }
                let dir_str = self.backup_dir_input.trim().to_string();
                if dir_str.is_empty() {
                    self.status_banner = Some(("Select a backup target directory first.".to_string(), true));
                    return Task::none();
                }
                let Some(payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let key_opt = self
                    .app_state
                    .master_key
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let (Some(key), Some(salt)) = (key_opt, self.app_state.salt()) else {
                    return Task::none();
                };
                let params = self.app_state.argon2_params().unwrap_or_default();
                let target_dir = PathBuf::from(dir_str);

                self.backup_busy = true;
                Task::perform(
                    async move {
                        backup::export_all_granular_backups(
                            &target_dir,
                            &payload,
                            &key,
                            salt,
                            params,
                        )
                        .await
                        .map_err(|e| e.to_string())
                    },
                    Message::BackupCompleted,
                )
            }

            Message::BackupCompleted(Ok(paths)) => {
                self.backup_busy = false;
                let count = paths.len();
                self.last_exported_backups = paths;
                self.status_banner = Some((
                    format!("Exported {count} encrypted NPV3 backup snapshot(s)."),
                    false,
                ));
                Task::none()
            }

            Message::BackupCompleted(Err(e)) => {
                self.backup_busy = false;
                self.status_banner = Some((format!("Backup export failed: {e}"), true));
                Task::none()
            }

            Message::RestoreFileChanged(f) => {
                self.restore_file_input = f;
                Task::none()
            }

            Message::PickRestoreFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Select Encrypted .npbak Backup")
                        .add_filter("Encrypted Backup", &["npbak"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::RestoreFilePicked,
            ),

            Message::RestoreFilePicked(Some(path)) => {
                self.restore_file_input = path.to_string_lossy().to_string();
                Task::none()
            }

            Message::RestoreFilePicked(None) => Task::none(),

            Message::RestorePasswordChanged(p) => {
                self.restore_password = p;
                Task::none()
            }

            Message::RestoreOverwriteToggled(v) => {
                self.restore_overwrite = v;
                Task::none()
            }

            Message::RunRestoreBackup => {
                if self.restore_busy {
                    return Task::none();
                }
                let file_str = self.restore_file_input.trim().to_string();
                if file_str.is_empty() {
                    self.status_banner = Some(("Choose a .npbak file to restore.".to_string(), true));
                    return Task::none();
                }
                if self.restore_password.is_empty() {
                    self.status_banner = Some(("Enter the backup master password.".to_string(), true));
                    return Task::none();
                }
                let Some(mut payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let key_opt = self
                    .app_state
                    .master_key
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let (Some(key), Some(salt)) = (key_opt, self.app_state.salt()) else {
                    return Task::none();
                };
                let params = self.app_state.argon2_params().unwrap_or_default();
                let vault_path = PathBuf::from(self.vault_path_input.trim());
                let backup_path = PathBuf::from(file_str);
                let mut password = std::mem::take(&mut self.restore_password);
                let overwrite = self.restore_overwrite;

                self.restore_busy = true;
                self.restore_summary = None;

                Task::perform(
                    async move {
                        let env = backup::restore_encrypted_backup(&backup_path, &password)
                            .await
                            .map_err(|e| format!("Failed to decrypt backup: {e}"))?;
                        password.zeroize();
                        let scope = env.scope.to_string();
                        let stats = backup::merge_backup_into_vault(&mut payload, env, overwrite);
                        vault::save_vault(&vault_path, key.as_ref(), salt, params, &payload)
                            .await
                            .map_err(|e| format!("Failed to save merged vault: {e}"))?;
                        Ok((payload, scope, stats))
                    },
                    Message::RestoreCompleted,
                )
            }

            Message::RestoreCompleted(Ok((merged_payload, scope, stats))) => {
                self.restore_busy = false;
                self.app_state.set_vault(merged_payload.clone());
                self.vault_snapshot = Some(merged_payload);
                self.refresh_audit();
                let summary = format!(
                    "Restored {scope}: entries +{} ~{} (skipped {}), TOTP ~{}, backup codes +{} ~{}.",
                    stats.entries_added,
                    stats.entries_updated,
                    stats.entries_skipped,
                    stats.totp_updated,
                    stats.backup_codes_added,
                    stats.backup_codes_updated,
                );
                self.restore_summary = Some(summary.clone());
                self.status_banner = Some((summary, false));
                Task::none()
            }

            Message::RestoreCompleted(Err(e)) => {
                self.restore_busy = false;
                self.status_banner = Some((e, true));
                Task::none()
            }
        }
    }

    fn view(&self) -> Element<'_, Message> {
        if !self.app_state.is_unlocked() {
            return self.unlock_view();
        }

        let sidebar = self.sidebar_view();
        let main_content = match self.active_tab {
            NavTab::Logins => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::logins::logins_view(
                        payload,
                        &self.search_query,
                        self.selected_section.as_deref(),
                        self.selected_service.as_deref(),
                        self.reveal_password,
                        self.editor.as_ref(),
                        self.now_unix,
                        self.saving,
                    )
                } else {
                    text("Loading vault...").into()
                }
            }
            NavTab::Totp => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::logins::totp_view(payload, self.now_unix)
                } else {
                    text("Loading vault...").into()
                }
            }
            NavTab::Audit => views::audit::audit_view(
                self.audit_report.as_ref(),
                self.hibp_running,
                self.hibp_results.as_deref(),
                self.hibp_error.as_deref(),
            ),
            NavTab::Backups => views::backups::backups_view(
                &self.backup_dir_input,
                &self.last_exported_backups,
                self.backup_busy,
                &self.restore_file_input,
                &self.restore_password,
                self.restore_overwrite,
                self.restore_busy,
                self.restore_summary.as_deref(),
            ),
            NavTab::Wallets => views::placeholders::wallets_placeholder(
                self.vault_snapshot
                    .as_ref()
                    .map(|v| v.wallets.len())
                    .unwrap_or(0),
            ),
            NavTab::Safe => views::placeholders::safe_placeholder(
                self.vault_snapshot
                    .as_ref()
                    .map(|v| v.safe_files.len())
                    .unwrap_or(0),
            ),
            NavTab::Settings => views::placeholders::settings_placeholder(
                &self.vault_path_input,
                self.auto_lock_secs() / 60,
            ),
        };

        let mut workspace = column![].spacing(10).padding(18).height(Length::Fill);
        if let Some((ref msg, is_err)) = self.status_banner {
            workspace = workspace.push(
                container(text(msg).size(13).color(if is_err {
                    views::ACCENT_RED
                } else {
                    views::ACCENT_GREEN
                }))
                .padding(Padding::from([8, 12]))
                .width(Length::Fill)
                .style(views::surface_style),
            );
        }
        workspace = workspace.push(main_content);

        row![sidebar, container(workspace).width(Length::Fill).height(Length::Fill)]
            .height(Length::Fill)
            .into()
    }

    fn sidebar_view(&self) -> Element<'_, Message> {
        let tabs: [(NavTab, &str); 7] = [
            (NavTab::Logins, "Logins"),
            (NavTab::Totp, "2FA / TOTP"),
            (NavTab::Audit, "Security Audit"),
            (NavTab::Backups, "Backups"),
            (NavTab::Wallets, "Wallets"),
            (NavTab::Safe, "Digital Safe"),
            (NavTab::Settings, "Settings & Pro"),
        ];

        let mut nav = column![
            text("NorythmPasswd").size(19),
            text("Offline NPV3 Vault").size(11).color(views::TEXT_MUTED),
            horizontal_rule(1),
        ]
        .spacing(8);

        for (tab, label) in tabs {
            let active = self.active_tab == tab;
            nav = nav.push(
                button(text(label).size(14))
                    .on_press(Message::SelectTab(tab))
                    .width(Length::Fill)
                    .padding(Padding::from([10, 12]))
                    .style(if active {
                        button::primary
                    } else {
                        button::text
                    }),
            );
        }

        let remaining = self
            .auto_lock_secs()
            .saturating_sub(self.last_activity.elapsed().as_secs());

        let footer = column![
            horizontal_rule(1),
            text(format!(
                "Auto-lock in {:02}:{:02}",
                remaining / 60,
                remaining % 60
            ))
            .size(11)
            .color(views::TEXT_MUTED),
            button(text("Lock Vault").size(14))
                .on_press(Message::LockVault)
                .width(Length::Fill)
                .padding(Padding::from([10, 12]))
                .style(button::danger),
        ]
        .spacing(8);

        container(
            column![
                nav,
                container(column![]).height(Length::Fill),
                footer,
            ]
            .height(Length::Fill),
        )
        .width(Length::Fixed(220.0))
        .height(Length::Fill)
        .padding(14)
        .style(views::sidebar_style)
        .into()
    }

    fn unlock_view(&self) -> Element<'_, Message> {
        let vault_exists = PathBuf::from(self.vault_path_input.trim()).exists();
        let is_create = self.create_mode || !vault_exists;

        let action_label = if self.unlock_busy {
            if is_create {
                "Deriving Argon2id Key & Creating..."
            } else {
                "Deriving Argon2id Key & Unlocking..."
            }
        } else if is_create {
            "Create V3 Vault"
        } else {
            "Unlock Vault"
        };

        let submit_btn = if self.unlock_busy {
            button(text(action_label).size(15))
                .width(Length::Fill)
                .padding(Padding::from([12, 18]))
                .style(button::primary)
        } else {
            button(text(action_label).size(15))
                .on_press(Message::SubmitUnlockOrCreate)
                .width(Length::Fill)
                .padding(Padding::from([12, 18]))
                .style(button::primary)
        };

        let mut card = column![
            text("NorythmPasswd").size(28),
            text("100% Offline-First Authenticated Vault (NPV3 / Argon2id + AES-256-GCM)")
                .size(12)
                .color(views::TEXT_MUTED),
            horizontal_rule(1),
            row![
                button(text("Open Existing").size(13))
                    .on_press(Message::ToggleCreateMode(false))
                    .padding(Padding::from([7, 14]))
                    .style(if !is_create {
                        button::primary
                    } else {
                        button::secondary
                    }),
                button(text("Create New Vault").size(13))
                    .on_press(Message::ToggleCreateMode(true))
                    .padding(Padding::from([7, 14]))
                    .style(if is_create {
                        button::primary
                    } else {
                        button::secondary
                    }),
                horizontal_space(),
            ]
            .spacing(8),
            text("Vault File Path").size(12).color(views::TEXT_MUTED),
            row![
                text_input("/path/to/vault.enc", &self.vault_path_input)
                    .on_input(Message::VaultPathChanged)
                    .padding(10)
                    .width(Length::Fill),
                button(text("Browse").size(13))
                    .on_press(if is_create {
                        Message::BrowseNewVaultFile
                    } else {
                        Message::BrowseVaultFile
                    })
                    .padding(Padding::from([10, 14]))
                    .style(button::secondary),
            ]
            .spacing(8),
            text("Master Password").size(12).color(views::TEXT_MUTED),
            text_input("Enter master password...", &self.master_password)
                .on_input(Message::MasterPasswordChanged)
                .on_submit(Message::SubmitUnlockOrCreate)
                .secure(true)
                .padding(10),
        ]
        .spacing(10);

        if is_create {
            card = card
                .push(
                    text("Confirm Master Password")
                        .size(12)
                        .color(views::TEXT_MUTED),
                )
                .push(
                    text_input("Re-enter master password...", &self.confirm_password)
                        .on_input(Message::ConfirmPasswordChanged)
                        .on_submit(Message::SubmitUnlockOrCreate)
                        .secure(true)
                        .padding(10),
                );
        }

        if let Some(ref err) = self.unlock_error {
            card = card.push(text(err).size(13).color(views::ACCENT_RED));
        }

        card = card.push(submit_btn);

        container(
            container(card)
                .width(Length::Fixed(520.0))
                .padding(26)
                .style(views::card_style),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}
