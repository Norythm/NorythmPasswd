#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod clipboard;
mod i18n;
mod icons;
mod paths;
mod theme;
mod views;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::widget::{button, column, container, mouse_area, row, space, text_editor, tooltip, Space};
use iced::{mouse, Alignment, Color, Element, Length, Padding, Size, Subscription, Task, Theme};
use masterpasswd_core::audit::{self, AuditReport, BreachedEntry};
use masterpasswd_core::backup::{self, BackupScope, MergeStats};
use masterpasswd_core::backup_codes::{self, ExtractedBackupCodes};
use masterpasswd_core::csv_import;
use masterpasswd_core::email_sync::{self, EmailBackupInfo};
use masterpasswd_core::license::{
    self, ActivationResult, ActiveDeviceSlot, LicenseStatus, ProFeature,
};
use masterpasswd_core::passgen::{self, PasswordOptions};
use masterpasswd_core::safe;
use masterpasswd_core::state::AppState;
use masterpasswd_core::totp;
use masterpasswd_core::updater::{self, UpdateCheck, UpdateInfo};
use masterpasswd_core::vault::{
    self, EmailSyncConfig, LoadedVault, SafeFileMeta, VaultEntry, VaultError, VaultPayload, Wallet,
    WalletField,
};
use zeroize::{Zeroize, Zeroizing};

use crate::i18n::{input, t, tr, txt, txt_block, Key, Lang};
use crate::icons::{combine_phone_dial, handle_phone_digits_input, icon, split_phone_dial_opt, Icon};
use crate::paths::AppConfig;
use crate::theme::{
    accent_bar_style, ghost_btn, ghost_danger_btn, input_style, nav_rail_btn, primary_btn,
    rail_style, resize_handle_style, secondary_btn, sheet_style, toast_style, tooltip_style,
    topbar_style, workspace_bg_style, AppTheme, CustomColors, FontPreference,
};
use crate::views::hairline;

const DEFAULT_AUTO_LOCK_SECS: u64 = 15 * 60;
const TOAST_TTL_SECS: u64 = 5;
const MAX_PASSWORD_ATTEMPTS: u8 = 3;
const MAX_DROPPED_TEXT_BYTES: u64 = 1_048_576;
const MAX_CSV_IMPORT_BYTES: u64 = 8 * 1_048_576;
const SIDEBAR_MIN_W: f32 = 58.0;
const SIDEBAR_MAX_W: f32 = 230.0;
const SIDEBAR_LABEL_THRESHOLD: f32 = 115.0;
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon-256.png");
pub const LOGINS_SEARCH_ID: &str = "logins_search_input";

pub type LoadedVaultSlot = Arc<Mutex<Option<LoadedVault>>>;
pub type UnlockPayload = (PathBuf, LoadedVaultSlot, bool);

fn load_app_icon() -> Option<iced::window::Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(APP_ICON_PNG));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0u8; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).ok()?;
    let bytes = &buf[..info.buffer_size()];
    let rgba = match info.color_type {
        png::ColorType::Rgba => bytes.to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((info.width * info.height * 4) as usize);
            for &[r, g, b] in bytes.as_chunks::<3>().0 {
                out.extend_from_slice(&[r, g, b, 255]);
            }
            out
        }
        _ => return None,
    };
    iced::window::icon::from_rgba(rgba, info.width, info.height).ok()
}

fn main() -> iced::Result {
    let cfg = paths::load_app_config();
    let mut loaded_fonts = theme::load_system_fonts();
    let font_files = std::mem::take(&mut loaded_fonts.files);
    let initial_font = cfg.font_pref.resolve(&loaded_fonts);
    theme::init_loaded_fonts(loaded_fonts);
    theme::set_active_font_pref(cfg.font_pref);

    let glassy_blur = cfg.theme.is_glassy() && cfg.custom_colors.backdrop_blur;
    let mut window_settings = iced::window::Settings {
        size: Size::new(1180.0, 760.0),
        icon: load_app_icon(),
        transparent: glassy_blur,
        blur: glassy_blur,
        ..Default::default()
    };
    #[cfg(target_os = "linux")]
    {
        window_settings.platform_specific.application_id = "norythmpasswd".to_string();
    }

    let mut app = iced::application(App::new, App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(App::theme)
        .default_font(initial_font)
        .window(window_settings);

    for bytes in font_files {
        app = app.font(Cow::Owned(bytes));
    }

    let res = app.run();
    clipboard::clear_if_matching_now();
    res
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TotpSubTab {
    #[default]
    Live2fa,
    BackupCodes,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SectionFilter {
    #[default]
    All,
    Uncategorized,
    Named(String),
}

impl SectionFilter {
    pub fn matches_entry_section(&self, raw_section: &str) -> bool {
        let trimmed = raw_section.trim();
        match self {
            Self::All => true,
            Self::Uncategorized => trimmed.is_empty(),
            Self::Named(target) => !trimmed.is_empty() && trimmed.eq_ignore_ascii_case(target),
        }
    }

    pub fn prefill_section(&self) -> Option<&str> {
        match self {
            Self::Named(name) if !name.trim().is_empty() => Some(name.as_str()),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingConfirm {
    DeleteLogin(String),
    DeleteWallet(String),
    DeleteCategory(String),
    DeleteBackupCode(String, usize),
    DeactivateLicense,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasswordField {
    UnlockMaster,
    UnlockConfirm,
    MasterCurrent,
    MasterNew,
    MasterConfirm,
    LoginEditor,
    BackupExport,
    BackupRestore,
    EmailApp,
    EmailBackup,
}

#[derive(Debug, Default)]
pub struct PasswordVisibility {
    pub unlock_master: bool,
    pub unlock_confirm: bool,
    pub master_current: bool,
    pub master_new: bool,
    pub master_confirm: bool,
    pub login_editor: bool,
    pub backup_export: bool,
    pub backup_restore: bool,
    pub email_app: bool,
    pub email_backup: bool,
    pub wallet_editor_fields: HashSet<usize>,
}

impl PasswordVisibility {
    pub fn toggle(&mut self, field: PasswordField) {
        match field {
            PasswordField::UnlockMaster => self.unlock_master = !self.unlock_master,
            PasswordField::UnlockConfirm => self.unlock_confirm = !self.unlock_confirm,
            PasswordField::MasterCurrent => self.master_current = !self.master_current,
            PasswordField::MasterNew => self.master_new = !self.master_new,
            PasswordField::MasterConfirm => self.master_confirm = !self.master_confirm,
            PasswordField::LoginEditor => self.login_editor = !self.login_editor,
            PasswordField::BackupExport => self.backup_export = !self.backup_export,
            PasswordField::BackupRestore => self.backup_restore = !self.backup_restore,
            PasswordField::EmailApp => self.email_app = !self.email_app,
            PasswordField::EmailBackup => self.email_backup = !self.email_backup,
        }
    }

    pub fn reset(&mut self) {
        self.unlock_master = false;
        self.unlock_confirm = false;
        self.master_current = false;
        self.master_new = false;
        self.master_confirm = false;
        self.login_editor = false;
        self.backup_export = false;
        self.backup_restore = false;
        self.email_app = false;
        self.email_backup = false;
        self.wallet_editor_fields.clear();
    }
}

pub fn mask_license_key(raw: &str) -> String {
    let trimmed = raw.trim();
    let segments: Vec<&str> = trimmed.split('-').collect();
    if segments.len() >= 3 && !segments[0].is_empty() && !segments[segments.len() - 1].is_empty() {
        let mut out = Vec::with_capacity(segments.len());
        out.push(segments[0]);
        out.extend(std::iter::repeat_n("••••", segments.len() - 2));
        out.push(segments[segments.len() - 1]);
        return out.join("-");
    }
    let chars: Vec<char> = trimmed.chars().collect();
    if chars.len() > 8 {
        let prefix: String = chars[..4].iter().collect();
        let suffix: String = chars[chars.len() - 4..].iter().collect();
        return format!("{prefix}••••{suffix}");
    }
    "••••••••".to_string()
}

#[derive(Debug, Clone)]
pub struct PendingCodesImport {
    pub filename: String,
    pub extracted: ExtractedBackupCodes,
    pub target_account: String,
}

impl Drop for PendingCodesImport {
    fn drop(&mut self) {
        self.filename.zeroize();
        self.extracted.zeroize();
        self.target_account.zeroize();
    }
}

#[derive(Debug, Clone)]
pub struct PasswordGenConfig {
    pub expanded_login: bool,
    pub expanded_change_pw: bool,
    pub length: u32,
    pub uppercase: bool,
    pub numbers: bool,
    pub symbols: bool,
}

impl Default for PasswordGenConfig {
    fn default() -> Self {
        Self {
            expanded_login: false,
            expanded_change_pw: false,
            length: 20,
            uppercase: true,
            numbers: true,
            symbols: true,
        }
    }
}

pub struct EditorState {
    pub original_service: Option<String>,
    pub service: String,
    pub email: String,
    pub username: String,
    pub password: String,
    pub section: String,
    pub new_category_input: String,
    pub totp_secret: String,
    pub phone_country: String,
    pub phone_digits: String,
    pub phone_picker_open: bool,
    pub phone_country_query: String,
    pub notes_content: text_editor::Content,
    pub starred: bool,
}

impl EditorState {
    fn new_empty() -> Self {
        Self {
            original_service: None,
            service: String::new(),
            email: String::new(),
            username: String::new(),
            password: String::new(),
            section: String::new(),
            new_category_input: String::new(),
            totp_secret: String::new(),
            phone_country: String::new(),
            phone_digits: String::new(),
            phone_picker_open: false,
            phone_country_query: String::new(),
            notes_content: text_editor::Content::new(),
            starred: false,
        }
    }

    fn from_entry(service: &str, entry: &VaultEntry) -> Self {
        let (country_opt, digits) = split_phone_dial_opt(&entry.phone);
        Self {
            original_service: Some(service.to_string()),
            service: service.to_string(),
            email: entry.email.clone(),
            username: entry.username.clone(),
            password: entry.password.clone(),
            section: entry.section.clone(),
            new_category_input: String::new(),
            totp_secret: entry.totp_secret.clone(),
            phone_country: country_opt.map(|c| c.code.to_string()).unwrap_or_default(),
            phone_digits: digits,
            phone_picker_open: false,
            phone_country_query: String::new(),
            notes_content: text_editor::Content::with_text(&entry.notes),
            starred: entry.starred,
        }
    }

    fn zeroize_secrets(&mut self) {
        self.password.zeroize();
        self.totp_secret.zeroize();
        self.email.zeroize();
        self.username.zeroize();
        self.phone_digits.zeroize();
        self.notes_content = text_editor::Content::new();
    }
}

impl Drop for EditorState {
    fn drop(&mut self) {
        self.zeroize_secrets();
    }
}

#[derive(Debug, Clone)]
pub struct WalletFieldDraft {
    pub name: String,
    pub value: String,
    pub is_secret: bool,
}

impl Drop for WalletFieldDraft {
    fn drop(&mut self) {
        self.name.zeroize();
        self.value.zeroize();
    }
}

#[derive(Debug, Clone)]
pub struct WalletEditorState {
    pub id: Option<String>,
    pub name: String,
    pub wallet_type: String,
    pub fields: Vec<WalletFieldDraft>,
}

impl WalletEditorState {
    fn new_empty() -> Self {
        Self {
            id: None,
            name: String::new(),
            wallet_type: "CRYPTO".to_string(),
            fields: vec![
                WalletFieldDraft {
                    name: "Address".to_string(),
                    value: String::new(),
                    is_secret: false,
                },
                WalletFieldDraft {
                    name: "Seed / Private Key".to_string(),
                    value: String::new(),
                    is_secret: true,
                },
            ],
        }
    }

    fn from_wallet(w: &Wallet) -> Self {
        Self {
            id: Some(w.id.clone()),
            name: w.name.clone(),
            wallet_type: if w.wallet_type.is_empty() {
                "CRYPTO".to_string()
            } else {
                w.wallet_type.clone()
            },
            fields: w
                .fields
                .iter()
                .map(|f| WalletFieldDraft {
                    name: f.name.clone(),
                    value: f.value.clone(),
                    is_secret: f.is_secret,
                })
                .collect(),
        }
    }

    fn zeroize_secrets(&mut self) {
        for f in &mut self.fields {
            f.value.zeroize();
            f.name.zeroize();
        }
    }
}

impl Drop for WalletEditorState {
    fn drop(&mut self) {
        self.zeroize_secrets();
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    // Unlock / Create
    VaultPathChanged(String),
    BrowseVaultFile,
    BrowseNewVaultFile,
    VaultPathPicked(Option<PathBuf>),
    MasterPasswordChanged(String),
    ConfirmPasswordChanged(String),
    ToggleCreateMode(bool),
    SubmitUnlockOrCreate,
    VaultUnlocked(Result<UnlockPayload, (bool, String)>),

    // Shell / Preferences / Security
    SelectTab(NavTab),
    ToggleRail,
    StartSidebarResize,
    SidebarResizeMove(f32),
    EndSidebarResize,
    LockVault,
    ShortcutLock,
    ShortcutSearch,
    ShortcutNew,
    ShortcutEscape,
    RequestConfirm(PendingConfirm),
    CancelConfirm,
    TogglePasswordVisibility(PasswordField),
    ToggleWalletEditorFieldReveal(usize),
    ToggleRevealLicenseKey,
    Tick,
    UserActivity,
    FileDropped(PathBuf),
    BackupCodesFileLoaded {
        session_id: u64,
        path: PathBuf,
        result: Result<String, String>,
    },
    SetLang(Lang),
    SetTheme(AppTheme),
    SetFont(FontPreference),
    CustomAccentChanged(String),
    CustomBgChanged(String),
    CustomSurfaceChanged(String),
    CustomTextChanged(String),
    GlassOpacityChanged(f32),
    ToggleBackdropBlur(bool),
    ResetCustomColors,
    SetAutoLock(u64),

    // Logins & Backup Codes
    SearchChanged(String),
    TotpSearchChanged(String),
    WalletsSearchChanged(String),
    SafeSearchChanged(String),
    PickCsvImport,
    CsvImportPicked(Option<PathBuf>),
    CsvImportLoaded {
        session_id: u64,
        result: Result<String, String>,
    },
    SelectSection(SectionFilter),
    SelectService(String),
    OpenLoginFromAudit(String),
    BackToLoginsList,
    ToggleRevealPassword,
    CopySecret { label: String, value: String },
    StartAddEntry,
    StartEditEntry(String),
    CancelEdit,
    EditorServiceChanged(String),
    EditorEmailChanged(String),
    EditorUsernameChanged(String),
    EditorPasswordChanged(String),
    EditorSectionChanged(String),
    EditorNewCategoryChanged(String),
    EditorAddNewCategory,
    EditorTotpChanged(String),
    TogglePhoneCountryPicker,
    EditorPhoneCountryQueryChanged(String),
    EditorPhoneCountryChanged(String),
    EditorPhoneDigitsChanged(String),
    EditorNotesAction(text_editor::Action),
    EditorStarredChanged(bool),
    TogglePassgenPanel { for_master: bool },
    PassgenLengthChanged(u32),
    PassgenUppercaseToggled(bool),
    PassgenNumbersToggled(bool),
    PassgenSymbolsToggled(bool),
    PassgenApply { for_master: bool },
    ToggleCategoryManager,
    NewCategoryInputChanged(String),
    CreateCategoryFromManager,
    StartRenameCategory(String),
    CategoryRenameInputChanged(String),
    CommitRenameCategory,
    CancelRenameCategory,
    DeleteCategory(String),
    SaveEntry,
    DeleteEntry(String),
    VaultSaved {
        session_id: u64,
        result: Result<VaultPayload, String>,
    },
    BackupCodesInputChanged(String),
    TotpCodesServiceChanged(String),
    SelectTotpSubTab(TotpSubTab),
    BackupGroupAttachTargetChanged { group: String, target: String },
    AttachBackupGroup { from_key: String, to_login: String },
    AddBackupCodes(String),
    AddBackupCodesFromTotpTab,
    UseBackupCode { service: String, index: usize },
    UndoBackupCode,
    RemoveBackupCode { service: String, index: usize },
    PickBackupCodesTxt,
    BackupCodesTxtPicked(Option<PathBuf>),
    PendingImportTargetChanged(String),
    ConfirmImportBackupCodes,
    CancelImportBackupCodes,

    // Audit & HIBP
    RefreshAudit,
    RunHibpCheck,
    HibpCompleted {
        session_id: u64,
        result: Result<Vec<BreachedEntry>, String>,
    },

    // Backups & Restore
    BackupDirChanged(String),
    ExportBackupPasswordChanged(String),
    PickBackupDir,
    BackupDirPicked(Option<PathBuf>),
    RunFullBackup,
    RunGranularBackup,
    BackupCompleted {
        session_id: u64,
        result: Result<Vec<PathBuf>, String>,
    },
    RestoreFileChanged(String),
    PickRestoreFile,
    RestoreFilePicked(Option<PathBuf>),
    RestorePasswordChanged(String),
    RestoreOverwriteToggled(bool),
    RunRestoreBackup,
    RestoreCompleted {
        session_id: u64,
        from_email: bool,
        result: Result<(VaultPayload, String, MergeStats), String>,
    },

    // Gmail / IMAP Email Sync
    EmailApplyGmailPreset,
    EmailHostChanged(String),
    EmailPortChanged(String),
    EmailMailboxChanged(String),
    EmailAddressChanged(String),
    EmailAppPasswordChanged(String),
    EmailSaveInVaultToggled(bool),
    EmailBackupPasswordChanged(String),
    EmailRestoreOverwriteToggled(bool),
    EmailPushBackup,
    EmailPushCompleted {
        session_id: u64,
        result: Result<EmailBackupInfo, String>,
    },
    EmailRefreshList,
    EmailListCompleted {
        session_id: u64,
        result: Result<Vec<EmailBackupInfo>, String>,
    },
    EmailPullAndRestore { uid: u32, overwrite: bool },

    // Wallets
    SelectWallet(String),
    ToggleWalletFieldReveal(String, usize),
    StartAddWallet,
    StartEditWallet(String),
    CancelWalletEdit,
    WalletEditorNameChanged(String),
    WalletEditorTypeChanged(String),
    WalletEditorAddField,
    WalletEditorRemoveField(usize),
    WalletEditorFieldNameChanged(usize, String),
    WalletEditorFieldValueChanged(usize, String),
    WalletEditorFieldSecretChanged(usize, bool),
    SaveWallet,
    DeleteWallet(String),

    // Digital Safe
    SafeNotesChanged(String),
    PickSafeFileToAdd,
    SafeFilePickedToAdd(Option<PathBuf>),
    SafeFileAdded {
        session_id: u64,
        result: Result<(SafeFileMeta, VaultPayload), String>,
    },
    PickSafeExportDest(String),
    SafeExportDestPicked(String, Option<PathBuf>),
    SafeFileExported {
        session_id: u64,
        result: Result<PathBuf, String>,
    },
    RequestDeleteSafeFile(String),
    CancelDeleteSafeFile,
    ConfirmDeleteSafeFile(String),
    SafeFileDeleted {
        session_id: u64,
        result: Result<VaultPayload, String>,
    },

    // License
    LicenseInputChanged(String),
    ActivateLicense,
    ReplaceDeviceAndActivate(String),
    CancelLicenseSlotsFull,
    LicenseActivationFinished {
        key: String,
        result: Result<ActivationResult, String>,
    },
    RemoveLicense,
    LicenseDeactivationFinished(Result<(), String>),

    // Change Master Password
    PwCurrentChanged(String),
    PwNewChanged(String),
    PwConfirmChanged(String),
    SubmitChangePassword,
    PasswordChanged {
        session_id: u64,
        result: Result<LoadedVaultSlot, (bool, String)>,
    },

    // Verified Auto-Updater
    OpenUpdatesTab,
    ToggleAutoCheckUpdates(bool),
    CheckForUpdates { silent: bool },
    UpdateCheckFinished { silent: bool, result: Result<UpdateCheck, String> },
    DownloadAndInstallUpdate,
    UpdateInstallFinished(Result<String, String>),
    RestartApp,
}

impl Message {
    fn is_user_activity(&self) -> bool {
        !matches!(
            self,
            Message::Tick
                | Message::VaultUnlocked(_)
                | Message::VaultSaved { .. }
                | Message::HibpCompleted { .. }
                | Message::BackupCompleted { .. }
                | Message::RestoreCompleted { .. }
                | Message::EmailPushCompleted { .. }
                | Message::EmailListCompleted { .. }
                | Message::SafeFileAdded { .. }
                | Message::SafeFileExported { .. }
                | Message::SafeFileDeleted { .. }
                | Message::LicenseActivationFinished { .. }
                | Message::LicenseDeactivationFinished(_)
                | Message::PasswordChanged { .. }
                | Message::BackupCodesFileLoaded { .. }
                | Message::CsvImportLoaded { .. }
                | Message::UpdateCheckFinished { .. }
                | Message::UpdateInstallFinished(_)
        )
    }
}

fn is_session_completion_valid(
    unlocked: bool,
    current_session_id: u64,
    msg_session_id: u64,
) -> bool {
    unlocked && current_session_id == msg_session_id
}

fn should_auto_lock(
    auto_lock_secs: u64,
    monotonic_elapsed_secs: u64,
    last_activity_unix: u64,
    now_unix: u64,
) -> bool {
    auto_lock_secs > 0
        && (monotonic_elapsed_secs >= auto_lock_secs
            || now_unix.saturating_sub(last_activity_unix) >= auto_lock_secs)
}

fn resolve_restart_exe_path(
    captured_at_startup: Option<&std::path::Path>,
    current_exe: Option<&std::path::Path>,
) -> Option<PathBuf> {
    if let Some(p) = captured_at_startup {
        if !p.as_os_str().is_empty() {
            return Some(p.to_path_buf());
        }
    }
    let cur = current_exe?;
    let s = cur.to_string_lossy();
    if let Some(stripped) = s.strip_suffix(" (deleted)") {
        if !stripped.is_empty() {
            return Some(PathBuf::from(stripped));
        }
    }
    Some(cur.to_path_buf())
}

fn classify_unlock_error(err: &VaultError, invalid_password_msg: &str) -> (bool, String) {
    match err {
        VaultError::Crypto(_) => (true, invalid_password_msg.to_string()),
        other => (false, other.to_string()),
    }
}

fn has_service_name_collision(
    vault: &HashMap<String, VaultEntry>,
    original_service: Option<&str>,
    target_service: &str,
) -> bool {
    vault.keys().any(|k| {
        k.eq_ignore_ascii_case(target_service)
            && original_service
                .map(|orig| !k.eq_ignore_ascii_case(orig))
                .unwrap_or(true)
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropAction {
    SetVaultPath,
    SetRestoreFile,
    AddSafeFile,
    ImportBackupCodes,
    Ignore,
}

fn classify_dropped_file(unlocked: bool, active_tab: NavTab, path: &std::path::Path) -> DropAction {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if !unlocked {
        return match ext.as_str() {
            "enc" | "vault" => DropAction::SetVaultPath,
            _ => DropAction::Ignore,
        };
    }

    match active_tab {
        NavTab::Backups => {
            if ext == "npbak" {
                DropAction::SetRestoreFile
            } else {
                DropAction::Ignore
            }
        }
        NavTab::Safe => DropAction::AddSafeFile,
        NavTab::Logins | NavTab::Totp => match ext.as_str() {
            "txt" | "csv" | "md" => DropAction::ImportBackupCodes,
            _ => DropAction::Ignore,
        },
        _ => match ext.as_str() {
            "npbak" => DropAction::SetRestoreFile,
            "txt" | "csv" | "md" => DropAction::ImportBackupCodes,
            _ => DropAction::Ignore,
        },
    }
}

async fn read_backup_codes_file_bounded(path: &std::path::Path) -> Result<String, String> {
    let meta = tokio::fs::metadata(path)
        .await
        .map_err(|e| format!("Failed to read file: {e}"))?;
    if meta.len() > MAX_DROPPED_TEXT_BYTES {
        return Err(format!(
            "File too large for backup codes import ({} bytes; max 1 MB)",
            meta.len()
        ));
    }
    tokio::fs::read_to_string(path)
        .await
        .map_err(|e| format!("Could not read text file: {e}"))
}

struct App {
    app_state: AppState,
    lang: Lang,
    current_theme: AppTheme,
    custom_colors: CustomColors,
    font_pref: FontPreference,
    sidebar_width: f32,
    resizing_sidebar: bool,
    device_hash: String,
    device_name: String,
    license_status: LicenseStatus,
    license_input: String,
    active_license_ref: Option<String>,
    license_ref_revealed: bool,
    license_busy: bool,
    license_error: Option<String>,
    license_slots_full: Option<(Vec<ActiveDeviceSlot>, u32, u32, u32)>,
    pending_confirm: Option<PendingConfirm>,
    pw_vis: PasswordVisibility,

    // Unlock screen
    vault_path_input: String,
    master_password: String,
    confirm_password: String,
    create_mode: bool,
    unlock_busy: bool,
    unlock_error: Option<String>,
    unlock_failed_attempts: u8,

    // Session
    session_id: u64,
    active_tab: NavTab,
    totp_sub_tab: TotpSubTab,
    vault_snapshot: Option<VaultPayload>,
    search_query: String,
    totp_search_query: String,
    wallets_search_query: String,
    safe_search_query: String,
    selected_section: SectionFilter,
    selected_service: Option<String>,
    reveal_password: bool,
    editor: Option<EditorState>,
    pending_editor_save: Option<String>,
    passgen: PasswordGenConfig,
    cat_mgr_open: bool,
    cat_mgr_new_name: String,
    cat_mgr_rename_target: Option<String>,
    cat_mgr_rename_input: String,
    backup_codes_input: String,
    totp_codes_service: String,
    attach_targets: HashMap<String, String>,
    pending_codes_import: Option<PendingCodesImport>,
    undo_backup_code: Option<(String, String)>,
    saving: bool,
    toast: Option<(String, bool, bool, Instant)>,

    // Audit
    audit_report: Option<AuditReport>,
    hibp_running: bool,
    hibp_results: Option<Vec<BreachedEntry>>,
    hibp_error: Option<String>,

    // Backups
    backup_dir_input: String,
    export_backup_password: String,
    last_exported_backups: Vec<PathBuf>,
    backup_busy: bool,
    restore_file_input: String,
    restore_password: String,
    restore_overwrite: bool,
    restore_busy: bool,
    restore_summary: Option<String>,

    // Gmail / IMAP Email Sync
    email_host: String,
    email_port: String,
    email_mailbox: String,
    email_address: String,
    email_app_password: String,
    email_save_in_vault: bool,
    email_backup_password: String,
    email_restore_overwrite: bool,
    email_sync_busy: bool,
    email_backups: Vec<EmailBackupInfo>,
    email_sync_error: Option<String>,

    // Wallets
    selected_wallet_id: Option<String>,
    revealed_wallet_fields: HashSet<(String, usize)>,
    wallet_editor: Option<WalletEditorState>,

    // Digital Safe
    safe_notes_input: String,
    pending_safe_delete_id: Option<String>,
    safe_busy: bool,

    // Change Master Password
    pw_current: String,
    pw_new: String,
    pw_confirm: String,
    pw_change_busy: bool,
    pw_change_error: Option<String>,
    pw_change_failed_attempts: u8,

    // Verified Auto-Updater
    original_exe_path: Option<PathBuf>,
    auto_check_updates: bool,
    update_checking: bool,
    update_installing: bool,
    update_checked_once: bool,
    update_no_releases: bool,
    update_available: Option<UpdateInfo>,
    update_installed_version: Option<String>,
    update_error: Option<String>,

    // Timers
    now_unix: u64,
    last_activity: Instant,
    last_activity_unix: u64,
}

impl Drop for App {
    fn drop(&mut self) {
        self.lock_and_clear(None);
    }
}

impl App {
    fn new() -> (Self, Task<Message>) {
        let cfg = paths::load_app_config();
        let default_path = paths::resolve_default_vault_path();
        let create_mode = !default_path.exists();
        let default_backup_dir = default_path
            .parent()
            .map(|p| p.join("ENCRYPTED-BACKUPS"))
            .unwrap_or_else(|| PathBuf::from("ENCRYPTED-BACKUPS"));

        let device_hash = license::compute_local_device_hash();
        let device_name = license::local_device_name();
        let license_status = match paths::load_license_key() {
            Some(tok) => match license::verify_license_for_device(&tok, &device_hash) {
                Ok(status) => status,
                Err(e) => LicenseStatus::Invalid(e.to_string()),
            },
            None => LicenseStatus::Unlicensed,
        };

        let app = Self {
            app_state: AppState::new(),
            lang: cfg.lang,
            current_theme: cfg.theme,
            custom_colors: cfg.custom_colors,
            font_pref: cfg.font_pref,
            sidebar_width: cfg.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W),
            resizing_sidebar: false,
            device_hash,
            device_name,
            license_status,
            license_input: String::new(),
            active_license_ref: paths::load_license_ref(),
            license_ref_revealed: false,
            license_busy: false,
            license_error: None,
            license_slots_full: None,
            pending_confirm: None,
            pw_vis: PasswordVisibility::default(),

            vault_path_input: default_path.to_string_lossy().to_string(),
            master_password: String::new(),
            confirm_password: String::new(),
            create_mode,
            unlock_busy: false,
            unlock_error: None,
            unlock_failed_attempts: 0,

            session_id: 0,
            active_tab: NavTab::Logins,
            totp_sub_tab: TotpSubTab::Live2fa,
            vault_snapshot: None,
            search_query: String::new(),
            totp_search_query: String::new(),
            wallets_search_query: String::new(),
            safe_search_query: String::new(),
            selected_section: SectionFilter::All,
            selected_service: None,
            reveal_password: false,
            editor: None,
            pending_editor_save: None,
            passgen: PasswordGenConfig::default(),
            cat_mgr_open: false,
            cat_mgr_new_name: String::new(),
            cat_mgr_rename_target: None,
            cat_mgr_rename_input: String::new(),
            backup_codes_input: String::new(),
            totp_codes_service: String::new(),
            attach_targets: HashMap::new(),
            pending_codes_import: None,
            undo_backup_code: None,
            saving: false,
            toast: None,

            audit_report: None,
            hibp_running: false,
            hibp_results: None,
            hibp_error: None,

            backup_dir_input: default_backup_dir.to_string_lossy().to_string(),
            export_backup_password: String::new(),
            last_exported_backups: Vec::new(),
            backup_busy: false,
            restore_file_input: String::new(),
            restore_password: String::new(),
            restore_overwrite: false,
            restore_busy: false,
            restore_summary: None,

            email_host: "imap.gmail.com".to_string(),
            email_port: "993".to_string(),
            email_mailbox: "NorythmPasswd".to_string(),
            email_address: String::new(),
            email_app_password: String::new(),
            email_save_in_vault: false,
            email_backup_password: String::new(),
            email_restore_overwrite: false,
            email_sync_busy: false,
            email_backups: Vec::new(),
            email_sync_error: None,

            selected_wallet_id: None,
            revealed_wallet_fields: HashSet::new(),
            wallet_editor: None,

            safe_notes_input: String::new(),
            pending_safe_delete_id: None,
            safe_busy: false,

            pw_current: String::new(),
            pw_new: String::new(),
            pw_confirm: String::new(),
            pw_change_busy: false,
            pw_change_error: None,
            pw_change_failed_attempts: 0,

            original_exe_path: std::env::current_exe().ok(),
            auto_check_updates: cfg.auto_check_updates,
            update_checking: cfg.auto_check_updates,
            update_installing: false,
            update_checked_once: false,
            update_no_releases: false,
            update_available: None,
            update_installed_version: None,
            update_error: None,

            now_unix: current_unix_secs(),
            last_activity: Instant::now(),
            last_activity_unix: current_unix_secs(),
        };

        let init_task = if cfg.auto_check_updates {
            Task::perform(
                async {
                    updater::check_for_update(
                        updater::DEFAULT_UPDATE_REPO,
                        env!("CARGO_PKG_VERSION"),
                    )
                    .await
                    .map_err(|e| e.to_string())
                },
                |result| Message::UpdateCheckFinished {
                    silent: true,
                    result,
                },
            )
        } else {
            Task::none()
        };

        (app, init_task)
    }

    fn is_pro_enabled(&self, feature: ProFeature) -> bool {
        if cfg!(feature = "dev-pro") {
            return true;
        }
        license::is_feature_enabled(&self.license_status, feature)
    }

    fn save_preferences(&self) {
        let cfg = AppConfig {
            vault_path: Some(self.vault_path_input.trim().to_string()),
            lang: self.lang,
            theme: self.current_theme,
            custom_colors: self.custom_colors.clone(),
            font_pref: self.font_pref,
            sidebar_width: self.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W),
            auto_check_updates: self.auto_check_updates,
        };
        paths::save_app_config(&cfg);
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        self.toast = Some((msg.into(), is_error, false, Instant::now()));
    }

    fn show_undo_toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), false, true, Instant::now()));
    }

    fn title(&self) -> String {
        tr(self.lang, Key::AppName).to_string()
    }

    fn theme(&self) -> Theme {
        self.current_theme.iced_theme(&self.custom_colors)
    }

    fn subscription(&self) -> Subscription<Message> {
        let ticker = iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick);
        let events = iced::event::listen_with(|event, _status, _id| match event {
            iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                Some(Message::FileDropped(path))
            }
            iced::Event::Mouse(
                iced::mouse::Event::ButtonPressed(_) | iced::mouse::Event::WheelScrolled { .. },
            ) => Some(Message::UserActivity),
            iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                key, modifiers, ..
            }) => {
                use iced::keyboard::key::Named;
                use iced::keyboard::Key;

                if modifiers.command() {
                    if let Key::Character(ref ch) = key {
                        match ch.as_str() {
                            "l" | "L" => return Some(Message::ShortcutLock),
                            "f" | "F" => return Some(Message::ShortcutSearch),
                            "n" | "N" => return Some(Message::ShortcutNew),
                            _ => {}
                        }
                    }
                } else if key == Key::Named(Named::Escape) {
                    return Some(Message::ShortcutEscape);
                }
                Some(Message::UserActivity)
            }
            _ => None,
        });
        if self.resizing_sidebar {
            let drag = iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::SidebarResizeMove(position.x))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) => Some(Message::EndSidebarResize),
                _ => None,
            });
            return Subscription::batch([ticker, events, drag]);
        }
        Subscription::batch([ticker, events])
    }

    fn auto_lock_secs(&self) -> u64 {
        match self
            .vault_snapshot
            .as_ref()
            .and_then(|v| v.section_settings.auto_lock_time)
        {
            Some(0) => 0,
            Some(secs) if secs >= 60 => secs,
            _ => DEFAULT_AUTO_LOCK_SECS,
        }
    }

    fn vault_dir(&self) -> PathBuf {
        PathBuf::from(self.vault_path_input.trim())
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.to_path_buf())
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn is_active_session(&self, session_id: u64) -> bool {
        is_session_completion_valid(self.app_state.is_unlocked(), self.session_id, session_id)
    }

    fn vault_write_busy(&self) -> bool {
        self.saving || self.safe_busy || self.restore_busy || self.pw_change_busy
    }

    fn lock_and_clear(&mut self, reason: Option<String>) {
        self.session_id = self.session_id.wrapping_add(1);
        clipboard::clear_if_matching_now();
        self.app_state.lock();
        self.master_password.zeroize();
        self.confirm_password.zeroize();
        self.export_backup_password.zeroize();
        self.restore_password.zeroize();
        self.email_host = "imap.gmail.com".to_string();
        self.email_port = "993".to_string();
        self.email_mailbox = "NorythmPasswd".to_string();
        self.email_address.zeroize();
        self.email_app_password.zeroize();
        self.email_save_in_vault = false;
        self.email_backup_password.zeroize();
        self.email_restore_overwrite = false;
        self.email_backups.clear();
        self.email_sync_error = None;
        self.email_sync_busy = false;
        self.backup_codes_input.zeroize();
        self.totp_codes_service.zeroize();
        self.search_query.zeroize();
        self.totp_search_query.zeroize();
        self.wallets_search_query.zeroize();
        self.safe_search_query.zeroize();
        self.safe_notes_input.zeroize();
        self.last_exported_backups.clear();
        self.restore_file_input.clear();
        self.pw_current.zeroize();
        self.pw_new.zeroize();
        self.pw_confirm.zeroize();
        self.pw_change_busy = false;
        self.pw_change_error = None;
        self.pw_change_failed_attempts = 0;
        self.resizing_sidebar = false;
        self.cat_mgr_open = false;
        self.cat_mgr_new_name.clear();
        self.cat_mgr_rename_target = None;
        self.cat_mgr_rename_input.clear();
        if let Some(mut ed) = self.editor.take() {
            ed.zeroize_secrets();
        }
        self.pending_editor_save = None;
        if let Some(mut wed) = self.wallet_editor.take() {
            wed.zeroize_secrets();
        }
        if let Some((_, mut code)) = self.undo_backup_code.take() {
            code.zeroize();
        }
        self.pending_codes_import = None;
        self.attach_targets.clear();
        self.vault_snapshot = None;
        self.selected_service = None;
        self.selected_section = SectionFilter::All;
        self.selected_wallet_id = None;
        self.revealed_wallet_fields.clear();
        self.pending_safe_delete_id = None;
        self.pending_confirm = None;
        self.license_ref_revealed = false;
        self.pw_vis.reset();
        self.reveal_password = false;
        self.audit_report = None;
        self.hibp_results = None;
        self.hibp_error = None;
        self.hibp_running = false;
        self.saving = false;
        self.backup_busy = false;
        self.restore_busy = false;
        self.safe_busy = false;
        self.restore_summary = None;
        self.toast = None;
        self.unlock_error = reason;
        self.active_tab = NavTab::Logins;
    }

    fn refresh_audit(&mut self) {
        if let Some(ref payload) = self.vault_snapshot {
            self.audit_report = Some(audit::audit_vault(payload, audit::Utc::now()));
        }
    }

    fn persist_payload(&mut self, next_payload: VaultPayload) -> Task<Message> {
        if self.vault_write_busy() {
            return Task::none();
        }
        let vault_path = PathBuf::from(self.vault_path_input.trim());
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
        let session_id = self.session_id;

        self.saving = true;
        Task::perform(
            async move {
                vault::save_vault(&vault_path, key.as_ref(), salt, params, &next_payload)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(next_payload)
            },
            move |result| Message::VaultSaved { session_id, result },
        )
    }

    fn queue_backup_codes_file_load(&self, path: PathBuf) -> Task<Message> {
        if !self.app_state.is_unlocked() {
            return Task::none();
        }
        let session_id = self.session_id;
        let path_for_cb = path.clone();
        Task::perform(
            async move { read_backup_codes_file_bounded(&path).await },
            move |result| Message::BackupCodesFileLoaded {
                session_id,
                path: path_for_cb,
                result,
            },
        )
    }

    fn apply_loaded_backup_codes_txt(&mut self, path: PathBuf, content: &str) {
        let Some(ref payload) = self.vault_snapshot else {
            return;
        };
        let filename = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("backup_codes.txt")
            .to_string();

        let existing_accounts: Vec<(String, String)> = payload
            .vault
            .iter()
            .map(|(k, v)| (k.clone(), v.email.clone()))
            .collect();

        let extracted = backup_codes::parse_backup_codes_file(&filename, content, &existing_accounts);
        if extracted.codes.is_empty() {
            self.show_toast(tr(self.lang, Key::NoBackupCodes), true);
            return;
        }

        let target_account = extracted
            .matched_account
            .clone()
            .or_else(|| self.selected_service.clone())
            .or_else(|| extracted.detected_service.clone())
            .unwrap_or_default();

        self.pending_codes_import = Some(PendingCodesImport {
            filename,
            extracted,
            target_account,
        });

        if !matches!(self.active_tab, NavTab::Logins | NavTab::Totp) {
            self.active_tab = NavTab::Logins;
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        if message.is_user_activity() {
            self.last_activity = Instant::now();
            self.last_activity_unix = current_unix_secs();
        }

        match message {
            Message::UserActivity => Task::none(),

            Message::Tick => {
                self.now_unix = current_unix_secs();
                if let Some((_, _, has_undo, shown_at)) = self.toast {
                    let ttl = if has_undo { 10 } else { TOAST_TTL_SECS };
                    if shown_at.elapsed() >= Duration::from_secs(ttl) {
                        self.toast = None;
                        if let Some((_, mut code)) = self.undo_backup_code.take() {
                            code.zeroize();
                        }
                    }
                }
                if self.app_state.is_unlocked() {
                    let secs = self.auto_lock_secs();
                    if should_auto_lock(
                        secs,
                        self.last_activity.elapsed().as_secs(),
                        self.last_activity_unix,
                        self.now_unix,
                    ) {
                        let msg = tr(self.lang, Key::ErrAutoLocked).to_string();
                        self.lock_and_clear(Some(msg));
                    }
                }
                Task::none()
            }

            Message::ShortcutLock => {
                if self.app_state.is_unlocked() {
                    self.lock_and_clear(None);
                }
                Task::none()
            }

            Message::ShortcutSearch => {
                if !self.app_state.is_unlocked() {
                    return Task::none();
                }
                self.active_tab = NavTab::Logins;
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                self.pending_editor_save = None;
                self.selected_service = None;
                iced::widget::operation::focus(iced::widget::Id::new(LOGINS_SEARCH_ID))
            }

            Message::ShortcutNew => {
                if !self.app_state.is_unlocked() || self.active_tab != NavTab::Logins {
                    return Task::none();
                }
                self.update(Message::StartAddEntry)
            }

            Message::ShortcutEscape => {
                if let Some(ed) = self.editor.as_mut() {
                    if ed.phone_picker_open {
                        ed.phone_picker_open = false;
                        return Task::none();
                    }
                }
                if self.editor.is_some() {
                    return self.update(Message::CancelEdit);
                }
                if self.wallet_editor.is_some() {
                    return self.update(Message::CancelWalletEdit);
                }
                if self.cat_mgr_open {
                    self.cat_mgr_open = false;
                    self.cat_mgr_rename_target = None;
                    return Task::none();
                }
                if self.pending_codes_import.is_some() {
                    self.pending_codes_import = None;
                    return Task::none();
                }
                if self.pending_confirm.is_some() {
                    self.pending_confirm = None;
                    return Task::none();
                }
                if self.pending_safe_delete_id.is_some() {
                    self.pending_safe_delete_id = None;
                    return Task::none();
                }
                Task::none()
            }

            Message::RequestConfirm(confirm) => {
                self.pending_confirm = Some(confirm);
                Task::none()
            }

            Message::CancelConfirm => {
                self.pending_confirm = None;
                Task::none()
            }

            Message::TogglePasswordVisibility(field) => {
                self.pw_vis.toggle(field);
                Task::none()
            }

            Message::ToggleWalletEditorFieldReveal(idx) => {
                if !self.pw_vis.wallet_editor_fields.remove(&idx) {
                    self.pw_vis.wallet_editor_fields.insert(idx);
                }
                Task::none()
            }

            Message::ToggleRevealLicenseKey => {
                self.license_ref_revealed = !self.license_ref_revealed;
                Task::none()
            }

            Message::FileDropped(path) => match classify_dropped_file(
                self.app_state.is_unlocked(),
                self.active_tab,
                &path,
            ) {
                DropAction::SetVaultPath => {
                    self.create_mode = !path.exists();
                    self.vault_path_input = path.to_string_lossy().to_string();
                    self.unlock_error = None;
                    self.unlock_failed_attempts = 0;
                    Task::none()
                }
                DropAction::SetRestoreFile => {
                    self.active_tab = NavTab::Backups;
                    self.restore_file_input = path.to_string_lossy().to_string();
                    Task::none()
                }
                DropAction::AddSafeFile => {
                    if self.is_pro_enabled(ProFeature::DigitalSafe) {
                        self.update(Message::SafeFilePickedToAdd(Some(path)))
                    } else {
                        Task::none()
                    }
                }
                DropAction::ImportBackupCodes => self.queue_backup_codes_file_load(path),
                DropAction::Ignore => Task::none(),
            },

            Message::BackupCodesFileLoaded {
                session_id,
                path,
                result,
            } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                match result {
                    Ok(content) => self.apply_loaded_backup_codes_txt(path, &content),
                    Err(e) => self.show_toast(e, true),
                }
                Task::none()
            }

            Message::ToggleRail => {
                self.sidebar_width = if self.sidebar_width < SIDEBAR_LABEL_THRESHOLD {
                    200.0
                } else {
                    62.0
                };
                self.save_preferences();
                Task::none()
            }

            Message::StartSidebarResize => {
                self.resizing_sidebar = true;
                Task::none()
            }

            Message::SidebarResizeMove(x) => {
                if self.resizing_sidebar {
                    self.sidebar_width = x.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
                }
                Task::none()
            }

            Message::EndSidebarResize => {
                if self.resizing_sidebar {
                    self.resizing_sidebar = false;
                    self.save_preferences();
                }
                Task::none()
            }

            Message::SetLang(lang) => {
                self.lang = lang;
                self.save_preferences();
                Task::none()
            }

            Message::SetTheme(theme) => {
                self.current_theme = theme;
                self.save_preferences();
                Task::none()
            }

            Message::SetFont(pref) => {
                self.font_pref = pref;
                theme::set_active_font_pref(pref);
                self.save_preferences();
                Task::none()
            }

            Message::CustomAccentChanged(v) => {
                self.custom_colors.accent_hex = v;
                self.save_preferences();
                Task::none()
            }

            Message::CustomBgChanged(v) => {
                self.custom_colors.bg_hex = v;
                self.save_preferences();
                Task::none()
            }

            Message::CustomSurfaceChanged(v) => {
                self.custom_colors.surface_hex = v;
                self.save_preferences();
                Task::none()
            }

            Message::CustomTextChanged(v) => {
                self.custom_colors.text_hex = v;
                self.save_preferences();
                Task::none()
            }

            Message::GlassOpacityChanged(v) => {
                self.custom_colors.glass_opacity =
                    v.clamp(theme::GLASS_OPACITY_MIN, theme::GLASS_OPACITY_MAX);
                self.save_preferences();
                Task::none()
            }

            Message::ToggleBackdropBlur(enabled) => {
                self.custom_colors.backdrop_blur = enabled;
                self.save_preferences();
                Task::none()
            }

            Message::ResetCustomColors => {
                self.custom_colors = CustomColors::default();
                self.save_preferences();
                Task::none()
            }

            Message::SetAutoLock(secs) => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                next_payload.section_settings.auto_lock_time = Some(secs);
                self.last_activity = Instant::now();
                self.last_activity_unix = current_unix_secs();
                self.persist_payload(next_payload)
            }

            Message::VaultPathChanged(path) => {
                self.vault_path_input = path;
                self.unlock_error = None;
                self.unlock_failed_attempts = 0;
                Task::none()
            }

            Message::BrowseVaultFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("vault.enc")
                        .add_filter("Vault", &["enc", "vault"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::VaultPathPicked,
            ),

            Message::BrowseNewVaultFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("vault.enc")
                        .set_file_name("vault.enc")
                        .add_filter("Vault", &["enc"])
                        .save_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::VaultPathPicked,
            ),

            Message::VaultPathPicked(Some(path)) => {
                if !self.create_mode {
                    self.create_mode = !path.exists();
                }
                self.vault_path_input = path.to_string_lossy().to_string();
                if let Some(parent) = path.parent() {
                    self.backup_dir_input = parent
                        .join("ENCRYPTED-BACKUPS")
                        .to_string_lossy()
                        .to_string();
                }
                self.unlock_error = None;
                self.unlock_failed_attempts = 0;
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
                self.pw_vis.unlock_master = false;
                self.pw_vis.unlock_confirm = false;
                Task::none()
            }

            Message::SubmitUnlockOrCreate => {
                if self.unlock_busy {
                    return Task::none();
                }
                let path_str = self.vault_path_input.trim().to_string();
                if path_str.is_empty() {
                    self.unlock_error = Some(tr(self.lang, Key::ErrEmptyPath).to_string());
                    return Task::none();
                }
                if self.master_password.is_empty() {
                    self.unlock_error = Some(tr(self.lang, Key::ErrEmptyPassword).to_string());
                    return Task::none();
                }

                let vault_path = PathBuf::from(&path_str);
                let is_create = self.create_mode;

                if is_create && vault_path.exists() {
                    self.unlock_error =
                        Some(tr(self.lang, Key::ErrVaultAlreadyExists).to_string());
                    return Task::none();
                }

                if is_create && self.master_password != self.confirm_password {
                    self.unlock_error = Some(tr(self.lang, Key::ErrPasswordMismatch).to_string());
                    return Task::none();
                }

                let password = Zeroizing::new(std::mem::take(&mut self.master_password));
                self.confirm_password.zeroize();
                self.pw_vis.unlock_master = false;
                self.pw_vis.unlock_confirm = false;
                self.unlock_busy = true;
                self.unlock_error = None;
                let invalid_msg = tr(self.lang, Key::ErrInvalidPassword).to_string();
                let exists_msg = tr(self.lang, Key::ErrVaultAlreadyExists).to_string();

                Task::perform(
                    async move {
                        if is_create {
                            match vault::create_new_vault(&vault_path, &password).await {
                                Ok(loaded) => {
                                    Ok((vault_path, Arc::new(Mutex::new(Some(loaded))), true))
                                }
                                Err(VaultError::AlreadyExists(_)) => Err((false, exists_msg)),
                                Err(e) => Err((false, e.to_string())),
                            }
                        } else {
                            let legacy_salt = paths::read_legacy_salt_for_vault(&vault_path);
                            let mut loaded = vault::load_vault_with_password(
                                &vault_path,
                                &password,
                                legacy_salt.as_deref(),
                            )
                            .await
                            .map_err(|e| classify_unlock_error(&e, &invalid_msg))?;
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
                        }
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
                    return Task::none();
                };
                self.session_id = self.session_id.wrapping_add(1);
                self.unlock_error = None;
                self.unlock_failed_attempts = 0;
                self.pw_change_failed_attempts = 0;
                self.create_mode = false;
                self.vault_path_input = vault_path.to_string_lossy().to_string();
                self.save_preferences();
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
                if let Some(ref es) = loaded.payload.email_sync {
                    self.email_host = es.host.clone();
                    self.email_port = es.port.to_string();
                    self.email_mailbox = es.mailbox.clone();
                    self.email_address = es.email.clone();
                    self.email_app_password = es.app_password.clone().unwrap_or_default();
                    self.email_save_in_vault = true;
                } else {
                    self.email_host = "imap.gmail.com".to_string();
                    self.email_port = "993".to_string();
                    self.email_mailbox = "NorythmPasswd".to_string();
                    self.email_address.clear();
                    self.email_app_password.zeroize();
                    self.email_save_in_vault = false;
                }
                self.email_backups.clear();
                self.email_sync_error = None;
                self.app_state.set_vault(loaded.payload.clone());
                self.vault_snapshot = Some(loaded.payload);
                self.refresh_audit();
                self.last_activity = Instant::now();
                self.last_activity_unix = current_unix_secs();
                let toast_key = if created {
                    Key::ToastVaultCreated
                } else {
                    Key::ToastVaultUnlocked
                };
                self.show_toast(tr(self.lang, toast_key), false);
                Task::none()
            }

            Message::VaultUnlocked(Err((is_auth_err, err))) => {
                self.unlock_busy = false;
                if is_auth_err {
                    self.unlock_failed_attempts = self.unlock_failed_attempts.saturating_add(1);
                    if self.unlock_failed_attempts >= MAX_PASSWORD_ATTEMPTS {
                        self.lock_and_clear(None);
                        return iced::exit();
                    }
                    let remaining = MAX_PASSWORD_ATTEMPTS - self.unlock_failed_attempts;
                    self.unlock_error = Some(format_attempts_left(self.lang, remaining));
                } else {
                    self.unlock_error = Some(err);
                }
                Task::none()
            }

            Message::SelectTab(tab) => {
                self.active_tab = tab;
                self.pending_confirm = None;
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

            Message::TotpSearchChanged(q) => {
                self.totp_search_query = q;
                Task::none()
            }

            Message::WalletsSearchChanged(q) => {
                self.wallets_search_query = q;
                Task::none()
            }

            Message::SafeSearchChanged(q) => {
                self.safe_search_query = q;
                Task::none()
            }

            Message::PickCsvImport => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Import Browser / Bitwarden CSV")
                            .add_filter("CSV", &["csv"])
                            .pick_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::CsvImportPicked,
                )
            }

            Message::CsvImportPicked(None) => Task::none(),

            Message::CsvImportPicked(Some(path)) => {
                if !self.app_state.is_unlocked() {
                    return Task::none();
                }
                let session_id = self.session_id;
                Task::perform(
                    async move {
                        let meta = tokio::fs::metadata(&path)
                            .await
                            .map_err(|e| format!("Failed to read CSV: {e}"))?;
                        if meta.len() > MAX_CSV_IMPORT_BYTES {
                            return Err(format!(
                                "CSV file too large ({} bytes; max 8 MB)",
                                meta.len()
                            ));
                        }
                        tokio::fs::read_to_string(&path)
                            .await
                            .map_err(|e| format!("Could not read CSV file: {e}"))
                    },
                    move |result| Message::CsvImportLoaded { session_id, result },
                )
            }

            Message::CsvImportLoaded { session_id, result } => {
                if !self.is_active_session(session_id) || self.vault_write_busy() {
                    return Task::none();
                }
                let content = match result {
                    Ok(c) => Zeroizing::new(c),
                    Err(e) => {
                        self.show_toast(e, true);
                        return Task::none();
                    }
                };
                let parsed = match csv_import::parse_logins_csv(&content) {
                    Ok(entries) => entries,
                    Err(e) => {
                        self.show_toast(e, true);
                        return Task::none();
                    }
                };
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let stats = csv_import::merge_csv_logins(&mut next_payload, parsed, false);
                let msg = match self.lang {
                    Lang::En => format!(
                        "CSV imported: +{} added, {} skipped",
                        stats.added, stats.skipped
                    ),
                    Lang::Ar => format!(
                        "تم استيراد CSV: +{} جديد، تم تخطي {}",
                        stats.added, stats.skipped
                    ),
                };
                self.show_toast(msg, false);
                self.persist_payload(next_payload)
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
                self.pending_confirm = None;
                self.backup_codes_input.zeroize();
                Task::none()
            }

            Message::OpenLoginFromAudit(name) => {
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                self.pending_editor_save = None;
                self.active_tab = NavTab::Logins;
                self.selected_section = SectionFilter::All;
                self.selected_service = Some(name);
                self.reveal_password = false;
                self.pending_confirm = None;
                self.backup_codes_input.zeroize();
                Task::none()
            }

            Message::BackToLoginsList => {
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                self.selected_service = None;
                self.reveal_password = false;
                self.pending_confirm = None;
                self.backup_codes_input.zeroize();
                Task::none()
            }

            Message::ToggleRevealPassword => {
                self.reveal_password = !self.reveal_password;
                Task::none()
            }

            Message::CopySecret { label: _, value } => {
                if value.is_empty() {
                    return Task::none();
                }
                match clipboard::copy_sensitive(value) {
                    Ok(()) => self.show_toast(tr(self.lang, Key::ToastCopied), false),
                    Err(e) => self.show_toast(e, true),
                }
                Task::none()
            }

            Message::StartAddEntry => {
                let mut ed = EditorState::new_empty();
                if let Some(sec) = self.selected_section.prefill_section() {
                    ed.section = sec.to_string();
                }
                self.pending_editor_save = None;
                self.pending_confirm = None;
                self.pw_vis.login_editor = false;
                self.editor = Some(ed);
                Task::none()
            }

            Message::StartEditEntry(service) => {
                if let Some(entry) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| v.vault.get(&service))
                {
                    self.pending_editor_save = None;
                    self.pending_confirm = None;
                    self.pw_vis.login_editor = false;
                    self.editor = Some(EditorState::from_entry(&service, entry));
                }
                Task::none()
            }

            Message::CancelEdit => {
                self.pending_editor_save = None;
                self.pending_confirm = None;
                self.pw_vis.login_editor = false;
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
            Message::EditorUsernameChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.username = v;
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
            Message::EditorNewCategoryChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.new_category_input = v;
                }
                Task::none()
            }
            Message::EditorAddNewCategory => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let new_cat = self
                    .editor
                    .as_mut()
                    .map(|ed| std::mem::take(&mut ed.new_category_input))
                    .unwrap_or_default();
                let trimmed = new_cat.trim().to_string();
                if trimmed.is_empty() {
                    return Task::none();
                }
                if let Some(ed) = self.editor.as_mut() {
                    ed.section = trimmed.clone();
                }
                if let Some(mut next_payload) = self.vault_snapshot.clone() {
                    if next_payload.add_category(&trimmed) {
                        return self.persist_payload(next_payload);
                    }
                }
                Task::none()
            }
            Message::EditorTotpChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.totp_secret = v;
                }
                Task::none()
            }
            Message::TogglePhoneCountryPicker => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.phone_picker_open = !ed.phone_picker_open;
                    if !ed.phone_picker_open {
                        ed.phone_country_query.clear();
                    }
                }
                Task::none()
            }
            Message::EditorPhoneCountryQueryChanged(q) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.phone_country_query = q;
                }
                Task::none()
            }
            Message::EditorPhoneCountryChanged(code) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.phone_country = code;
                    ed.phone_picker_open = false;
                    ed.phone_country_query.clear();
                }
                Task::none()
            }
            Message::EditorPhoneDigitsChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    let (cc, digits) = handle_phone_digits_input(&ed.phone_country, &v);
                    ed.phone_country = cc;
                    ed.phone_digits = digits;
                }
                Task::none()
            }
            Message::EditorNotesAction(action) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.notes_content.perform(action);
                }
                Task::none()
            }
            Message::EditorStarredChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.starred = v;
                }
                Task::none()
            }

            Message::TogglePassgenPanel { for_master } => {
                if for_master {
                    self.passgen.expanded_change_pw = !self.passgen.expanded_change_pw;
                } else {
                    self.passgen.expanded_login = !self.passgen.expanded_login;
                }
                Task::none()
            }
            Message::PassgenLengthChanged(len) => {
                self.passgen.length = len.clamp(12, 64);
                Task::none()
            }
            Message::PassgenUppercaseToggled(v) => {
                self.passgen.uppercase = v;
                Task::none()
            }
            Message::PassgenNumbersToggled(v) => {
                self.passgen.numbers = v;
                Task::none()
            }
            Message::PassgenSymbolsToggled(v) => {
                self.passgen.symbols = v;
                Task::none()
            }
            Message::PassgenApply { for_master } => {
                let opts = PasswordOptions {
                    length: self.passgen.length.clamp(12, 64) as usize,
                    uppercase: self.passgen.uppercase,
                    lowercase: true,
                    digits: self.passgen.numbers,
                    symbols: self.passgen.symbols,
                    exclude_ambiguous: false,
                };
                if let Ok(pw) = passgen::generate_password(&opts) {
                    if for_master {
                        self.pw_new = pw.clone();
                        self.pw_confirm = pw;
                        self.pw_vis.master_new = true;
                    } else if let Some(ed) = self.editor.as_mut() {
                        ed.password = pw;
                    }
                }
                Task::none()
            }

            Message::ToggleCategoryManager => {
                self.cat_mgr_open = !self.cat_mgr_open;
                self.cat_mgr_rename_target = None;
                self.cat_mgr_rename_input.clear();
                Task::none()
            }
            Message::NewCategoryInputChanged(v) => {
                self.cat_mgr_new_name = v;
                Task::none()
            }
            Message::CreateCategoryFromManager => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let name = std::mem::take(&mut self.cat_mgr_new_name);
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if next_payload.add_category(&name) {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }
            Message::StartRenameCategory(old) => {
                self.cat_mgr_rename_input = old.clone();
                self.cat_mgr_rename_target = Some(old);
                Task::none()
            }
            Message::CategoryRenameInputChanged(v) => {
                self.cat_mgr_rename_input = v;
                Task::none()
            }
            Message::CommitRenameCategory => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(old) = self.cat_mgr_rename_target.take() else {
                    return Task::none();
                };
                let new_name = std::mem::take(&mut self.cat_mgr_rename_input);
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if next_payload.rename_category(&old, &new_name) {
                    if matches!(
                        &self.selected_section,
                        SectionFilter::Named(s) if s.eq_ignore_ascii_case(&old)
                    ) {
                        self.selected_section = SectionFilter::Named(new_name.trim().to_string());
                    }
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }
            Message::CancelRenameCategory => {
                self.cat_mgr_rename_target = None;
                self.cat_mgr_rename_input.clear();
                Task::none()
            }
            Message::DeleteCategory(name) => {
                self.pending_confirm = None;
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if next_payload.delete_category(&name) {
                    if matches!(
                        &self.selected_section,
                        SectionFilter::Named(s) if s.eq_ignore_ascii_case(&name)
                    ) {
                        self.selected_section = SectionFilter::All;
                    }
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::SaveEntry => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(ed) = self.editor.as_ref() else {
                    return Task::none();
                };
                let service_name = ed.service.trim().to_string();
                if service_name.is_empty() {
                    self.show_toast(
                        match self.lang {
                            Lang::En => "Account name is required",
                            Lang::Ar => "اسم الحساب مطلوب",
                        },
                        true,
                    );
                    return Task::none();
                }
                let email_trimmed = ed.email.trim().to_string();
                if !email_trimmed.is_empty() && !vault::is_valid_email(&email_trimmed) {
                    self.show_toast(tr(self.lang, Key::ErrInvalidEmail), true);
                    return Task::none();
                }
                let totp_trimmed = ed.totp_secret.trim().to_string();
                if !totp_trimmed.is_empty()
                    && totp::generate_totp_at(&totp_trimmed, self.now_unix).is_err()
                {
                    self.show_toast(tr(self.lang, Key::InvalidSecret), true);
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };

                if has_service_name_collision(
                    &next_payload.vault,
                    ed.original_service.as_deref(),
                    &service_name,
                ) {
                    let msg = match self.lang {
                        Lang::En => format!("An account named '{service_name}' already exists"),
                        Lang::Ar => format!("يوجد حساب باسم '{service_name}' بالفعل"),
                    };
                    self.show_toast(msg, true);
                    return Task::none();
                }

                let notes_text = ed.notes_content.text().trim_end_matches('\n').to_string();
                let phone_combined = combine_phone_dial(&ed.phone_country, &ed.phone_digits);
                let section_trimmed = ed.section.trim().to_string();
                if !section_trimmed.is_empty() {
                    next_payload.add_category(&section_trimmed);
                }

                let mut entry = ed
                    .original_service
                    .as_ref()
                    .and_then(|old| next_payload.vault.remove(old))
                    .unwrap_or_default();

                if let Some(ref old_service) = ed.original_service {
                    next_payload.rename_backup_codes_key(old_service, &service_name);
                }

                entry.email = email_trimmed;
                entry.username = ed.username.trim().to_string();
                entry.password = ed.password.clone();
                entry.section = section_trimmed;
                entry.totp_secret = ed.totp_secret.trim().to_string();
                entry.phone = phone_combined;
                entry.notes = notes_text;
                entry.starred = ed.starred;
                entry.last_modified = audit::Utc::now().to_rfc3339();

                next_payload.vault.insert(service_name.clone(), entry);
                // Keep editor draft alive until VaultSaved(Ok) confirms persistence.
                self.pending_editor_save = Some(service_name);
                self.persist_payload(next_payload)
            }

            Message::DeleteEntry(service) => {
                self.pending_confirm = None;
                if self.vault_write_busy() {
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

            Message::BackupCodesInputChanged(v) => {
                self.backup_codes_input = v;
                Task::none()
            }

            Message::TotpCodesServiceChanged(v) => {
                self.totp_codes_service = v;
                Task::none()
            }

            Message::SelectTotpSubTab(sub) => {
                self.totp_sub_tab = sub;
                Task::none()
            }

            Message::BackupGroupAttachTargetChanged { group, target } => {
                self.attach_targets.insert(group, target);
                Task::none()
            }

            Message::AttachBackupGroup { from_key, to_login } => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                self.attach_targets.remove(&from_key);
                next_payload.attach_backup_codes_group(&from_key, &to_login);
                self.show_toast(tr(self.lang, Key::ToastGroupAttached), false);
                self.persist_payload(next_payload)
            }

            Message::AddBackupCodes(service) => self.append_backup_codes(service),

            Message::AddBackupCodesFromTotpTab => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let svc = self.totp_codes_service.trim().to_string();
                if svc.is_empty() {
                    return Task::none();
                }
                self.totp_codes_service.clear();
                self.append_backup_codes(svc)
            }

            // Hardened Copy & Use: MUST confirm clipboard copy succeeded BEFORE deleting code
            Message::UseBackupCode { service, index } => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let Some(code_to_copy) = next_payload
                    .get_backup_codes_for(&service)
                    .get(index)
                    .cloned()
                else {
                    return Task::none();
                };

                if let Err(e) = clipboard::copy_sensitive(code_to_copy) {
                    // Copy failed: do NOT delete the code!
                    self.show_toast(e, true);
                    return Task::none();
                }

                let Some((resolved_key, removed_code)) =
                    next_payload.take_backup_code_at(&service, index)
                else {
                    return Task::none();
                };
                self.undo_backup_code = Some((resolved_key, removed_code));
                self.show_undo_toast(tr(self.lang, Key::ToastCodeUsed));
                self.persist_payload(next_payload)
            }

            Message::UndoBackupCode => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some((service, code)) = self.undo_backup_code.take() else {
                    return Task::none();
                };
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                next_payload.restore_backup_code(&service, code);
                self.show_toast(tr(self.lang, Key::ToastUndoRestored), false);
                self.persist_payload(next_payload)
            }

            Message::RemoveBackupCode { service, index } => {
                self.pending_confirm = None;
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if next_payload.take_backup_code_at(&service, index).is_some() {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::PickBackupCodesTxt => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Import Backup Codes (.txt)")
                        .add_filter("Text", &["txt", "csv", "md"])
                        .pick_file()
                        .await
                        .map(|h| h.path().to_path_buf())
                },
                Message::BackupCodesTxtPicked,
            ),

            Message::BackupCodesTxtPicked(Some(path)) => self.queue_backup_codes_file_load(path),

            Message::BackupCodesTxtPicked(None) => Task::none(),

            Message::PendingImportTargetChanged(target) => {
                if let Some(imp) = self.pending_codes_import.as_mut() {
                    imp.target_account = target;
                }
                Task::none()
            }

            Message::ConfirmImportBackupCodes => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(imp) = self.pending_codes_import.take() else {
                    return Task::none();
                };
                let target = imp.target_account.trim().to_string();
                let target = if target.is_empty() {
                    imp.extracted
                        .detected_service
                        .clone()
                        .unwrap_or_else(|| "Imported".to_string())
                } else {
                    target
                };
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                next_payload.add_backup_codes(&target, &imp.extracted.codes);
                if self.active_tab == NavTab::Totp {
                    self.totp_sub_tab = TotpSubTab::BackupCodes;
                }
                self.show_toast(tr(self.lang, Key::ToastCodesImported), false);
                self.persist_payload(next_payload)
            }

            Message::CancelImportBackupCodes => {
                self.pending_codes_import = None;
                Task::none()
            }

            Message::VaultSaved { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.saving = false;
                match result {
                    Ok(saved_payload) => {
                        if let Some(saved_service) = self.pending_editor_save.take() {
                            self.selected_service = Some(saved_service);
                            if let Some(mut old_ed) = self.editor.take() {
                                old_ed.zeroize_secrets();
                            }
                            self.passgen.expanded_login = false;
                        }
                        self.app_state.set_vault(saved_payload.clone());
                        self.vault_snapshot = Some(saved_payload);
                        self.refresh_audit();
                        if !matches!(self.toast, Some((_, _, true, _))) {
                            self.show_toast(tr(self.lang, Key::ToastSaved), false);
                        }
                    }
                    Err(e) => {
                        self.pending_editor_save = None;
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            Message::RefreshAudit => {
                self.refresh_audit();
                Task::none()
            }

            Message::RunHibpCheck => {
                if self.hibp_running || !self.is_pro_enabled(ProFeature::HibpScanner) {
                    return Task::none();
                }
                let Some(payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let session_id = self.session_id;
                self.hibp_running = true;
                self.hibp_error = None;
                Task::perform(
                    async move {
                        audit::check_vault_hibp(&payload)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |result| Message::HibpCompleted { session_id, result },
                )
            }

            Message::HibpCompleted { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.hibp_running = false;
                match result {
                    Ok(results) => {
                        self.hibp_error = None;
                        self.hibp_results = Some(results);
                    }
                    Err(e) => {
                        self.hibp_error = Some(e);
                    }
                }
                Task::none()
            }

            Message::BackupDirChanged(d) => {
                self.backup_dir_input = d;
                Task::none()
            }

            Message::ExportBackupPasswordChanged(p) => {
                self.export_backup_password = p;
                Task::none()
            }

            Message::PickBackupDir => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title("Backup Folder")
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

            Message::RunFullBackup => self.trigger_backup(false),

            Message::RunGranularBackup => {
                if !self.is_pro_enabled(ProFeature::GranularBackups) {
                    return Task::none();
                }
                self.trigger_backup(true)
            }

            Message::BackupCompleted { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.backup_busy = false;
                match result {
                    Ok(paths) => {
                        let count = paths.len();
                        self.last_exported_backups = paths;
                        self.show_toast(
                            format!("{} ({count})", tr(self.lang, Key::ExportedFiles)),
                            false,
                        );
                    }
                    Err(e) => {
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            Message::RestoreFileChanged(f) => {
                self.restore_file_input = f;
                Task::none()
            }

            Message::PickRestoreFile => Task::perform(
                async {
                    rfd::AsyncFileDialog::new()
                        .set_title(".npbak")
                        .add_filter("Backup", &["npbak"])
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
                if self.vault_write_busy() {
                    return Task::none();
                }
                let file_str = self.restore_file_input.trim().to_string();
                if file_str.is_empty() || self.restore_password.is_empty() {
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
                let password = Zeroizing::new(std::mem::take(&mut self.restore_password));
                let overwrite = self.restore_overwrite;
                let session_id = self.session_id;

                self.restore_busy = true;
                self.restore_summary = None;

                Task::perform(
                    async move {
                        let env = backup::restore_encrypted_backup(&backup_path, &password)
                            .await
                            .map_err(|e| e.to_string())?;
                        drop(password);
                        let scope = env.scope.to_string();
                        let stats = backup::merge_backup_into_vault(&mut payload, env, overwrite);
                        vault::save_vault(&vault_path, key.as_ref(), salt, params, &payload)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok((payload, scope, stats))
                    },
                    move |result| Message::RestoreCompleted {
                        session_id,
                        from_email: false,
                        result,
                    },
                )
            }

            Message::RestoreCompleted {
                session_id,
                from_email,
                result,
            } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.restore_busy = false;
                self.email_sync_busy = false;
                match result {
                    Ok((merged_payload, scope, stats)) => {
                        if from_email {
                            self.email_sync_error = None;
                        }
                        self.app_state.set_vault(merged_payload.clone());
                        self.vault_snapshot = Some(merged_payload);
                        self.refresh_audit();
                        let summary = format!(
                            "{scope}: +{} ~{} (skip {}) · TOTP ~{} · codes +{}",
                            stats.entries_added,
                            stats.entries_updated,
                            stats.entries_skipped,
                            stats.totp_updated,
                            stats.backup_codes_added,
                        );
                        self.restore_summary = Some(summary.clone());
                        self.show_toast(summary, false);
                    }
                    Err(e) => {
                        if from_email {
                            self.email_sync_error = Some(e.clone());
                        }
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            // Gmail / IMAP Email Sync
            Message::EmailApplyGmailPreset => {
                self.email_host = "imap.gmail.com".to_string();
                self.email_port = "993".to_string();
                if self.email_mailbox.trim().is_empty() {
                    self.email_mailbox = "NorythmPasswd".to_string();
                }
                Task::none()
            }

            Message::EmailHostChanged(v) => {
                self.email_host = v;
                Task::none()
            }

            Message::EmailPortChanged(v) => {
                self.email_port = v.chars().filter(|c| c.is_ascii_digit()).collect();
                Task::none()
            }

            Message::EmailMailboxChanged(v) => {
                self.email_mailbox = v;
                Task::none()
            }

            Message::EmailAddressChanged(v) => {
                self.email_address = v;
                Task::none()
            }

            Message::EmailAppPasswordChanged(v) => {
                self.email_app_password = v;
                Task::none()
            }

            Message::EmailSaveInVaultToggled(v) => {
                self.email_save_in_vault = v;
                if !v && !self.vault_write_busy() {
                    if let Some(mut next_payload) = self.vault_snapshot.clone() {
                        if next_payload.email_sync.is_some() {
                            next_payload.email_sync = None;
                            return self.persist_payload(next_payload);
                        }
                    }
                }
                Task::none()
            }

            Message::EmailBackupPasswordChanged(v) => {
                self.email_backup_password = v;
                Task::none()
            }

            Message::EmailRestoreOverwriteToggled(v) => {
                self.email_restore_overwrite = v;
                Task::none()
            }

            Message::EmailPushBackup => {
                if self.email_sync_busy || self.vault_write_busy() {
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
                let cfg = self.current_email_sync_config(false);
                let app_pw = Zeroizing::new(self.email_app_password.clone());
                let custom_bpw = Zeroizing::new(self.email_backup_password.clone());
                let save_cfg = self.email_save_in_vault;
                let session_id = self.session_id;

                let mut save_task = Task::none();
                if save_cfg {
                    payload.email_sync = Some(self.current_email_sync_config(true));
                    save_task = self.persist_payload(payload.clone());
                } else if payload.email_sync.is_some() {
                    payload.email_sync = None;
                    save_task = self.persist_payload(payload.clone());
                }

                self.email_sync_busy = true;
                self.email_sync_error = None;
                let filename = format!(
                    "vault_{}.npbak",
                    masterpasswd_core::audit::Utc::now().format("%Y%m%d_%H%M%S")
                );

                let push_task = Task::perform(
                    async move {
                        let npbak = if custom_bpw.trim().is_empty() {
                            backup::encode_encrypted_backup(
                                &payload,
                                BackupScope::FullVault,
                                &key,
                                salt,
                                params,
                            )
                        } else {
                            backup::encode_encrypted_backup_with_password(
                                &payload,
                                BackupScope::FullVault,
                                &custom_bpw,
                            )
                        };
                        drop(custom_bpw);
                        let npbak_bytes = npbak.map_err(|e| e.to_string())?;
                        email_sync::push_backup_to_imap(&cfg, &app_pw, &filename, &npbak_bytes)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |result| Message::EmailPushCompleted { session_id, result },
                );
                Task::batch([save_task, push_task])
            }

            Message::EmailPushCompleted { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.email_sync_busy = false;
                match result {
                    Ok(info) => {
                        self.email_sync_error = None;
                        self.email_backups
                            .retain(|b| b.uid != info.uid || info.uid == 0);
                        self.email_backups.insert(0, info);
                        self.show_toast(tr(self.lang, Key::ToastEmailPushed), false);
                    }
                    Err(e) => {
                        self.email_sync_error = Some(e.clone());
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            Message::EmailRefreshList => {
                if self.email_sync_busy || (self.email_save_in_vault && self.vault_write_busy()) {
                    return Task::none();
                }
                let cfg = self.current_email_sync_config(false);
                let app_pw = Zeroizing::new(self.email_app_password.clone());
                let session_id = self.session_id;
                let mut save_task = Task::none();
                if self.email_save_in_vault {
                    if let Some(mut next_payload) = self.vault_snapshot.clone() {
                        next_payload.email_sync = Some(self.current_email_sync_config(true));
                        save_task = self.persist_payload(next_payload);
                    }
                }
                self.email_sync_busy = true;
                self.email_sync_error = None;
                let list_task = Task::perform(
                    async move {
                        email_sync::list_imap_backups(&cfg, &app_pw)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |result| Message::EmailListCompleted { session_id, result },
                );
                Task::batch([save_task, list_task])
            }

            Message::EmailListCompleted { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.email_sync_busy = false;
                match result {
                    Ok(list) => {
                        self.email_sync_error = None;
                        self.email_backups = list;
                    }
                    Err(e) => {
                        self.email_sync_error = Some(e.clone());
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            Message::EmailPullAndRestore { uid, overwrite } => {
                if self.email_sync_busy || self.vault_write_busy() {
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
                let cfg = self.current_email_sync_config(false);
                let app_pw = Zeroizing::new(self.email_app_password.clone());
                let decrypt_pw = Zeroizing::new(if !self.email_backup_password.is_empty() {
                    self.email_backup_password.clone()
                } else {
                    self.restore_password.clone()
                });
                let session_id = self.session_id;

                self.email_sync_busy = true;
                self.restore_busy = true;
                self.email_sync_error = None;

                Task::perform(
                    async move {
                        let (_fname, npbak_bytes) =
                            email_sync::pull_imap_backup(&cfg, &app_pw, uid)
                                .await
                                .map_err(|e| e.to_string())?;
                        drop(app_pw);

                        let env = if decrypt_pw.is_empty() {
                            backup::restore_encrypted_backup_bytes_with_key(&npbak_bytes, &key)
                        } else {
                            backup::restore_encrypted_backup_bytes(&npbak_bytes, &decrypt_pw)
                        }
                        .map_err(|e| e.to_string())?;
                        drop(decrypt_pw);

                        let scope = env.scope.to_string();
                        let stats = backup::merge_backup_into_vault(&mut payload, env, overwrite);
                        vault::save_vault(&vault_path, key.as_ref(), salt, params, &payload)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok((payload, scope, stats))
                    },
                    move |result| Message::RestoreCompleted {
                        session_id,
                        from_email: true,
                        result,
                    },
                )
            }

            // Wallets
            Message::SelectWallet(id) => {
                if let Some(mut ed) = self.wallet_editor.take() {
                    ed.zeroize_secrets();
                }
                self.pw_vis.wallet_editor_fields.clear();
                self.pending_confirm = None;
                self.selected_wallet_id = Some(id);
                Task::none()
            }

            Message::ToggleWalletFieldReveal(id, idx) => {
                let key = (id, idx);
                if !self.revealed_wallet_fields.remove(&key) {
                    self.revealed_wallet_fields.insert(key);
                }
                Task::none()
            }

            Message::StartAddWallet => {
                if !self.is_pro_enabled(ProFeature::Wallets) {
                    return Task::none();
                }
                self.pending_confirm = None;
                self.pw_vis.wallet_editor_fields.clear();
                self.wallet_editor = Some(WalletEditorState::new_empty());
                Task::none()
            }

            Message::StartEditWallet(id) => {
                if !self.is_pro_enabled(ProFeature::Wallets) {
                    return Task::none();
                }
                if let Some(w) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| v.get_wallet(&id))
                {
                    self.pending_confirm = None;
                    self.pw_vis.wallet_editor_fields.clear();
                    self.wallet_editor = Some(WalletEditorState::from_wallet(w));
                }
                Task::none()
            }

            Message::CancelWalletEdit => {
                self.pending_confirm = None;
                self.pw_vis.wallet_editor_fields.clear();
                if let Some(mut ed) = self.wallet_editor.take() {
                    ed.zeroize_secrets();
                }
                Task::none()
            }

            Message::WalletEditorNameChanged(v) => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    ed.name = v;
                }
                Task::none()
            }

            Message::WalletEditorTypeChanged(v) => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    ed.wallet_type = v;
                }
                Task::none()
            }

            Message::WalletEditorAddField => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    ed.fields.push(WalletFieldDraft {
                        name: String::new(),
                        value: String::new(),
                        is_secret: false,
                    });
                }
                Task::none()
            }

            Message::WalletEditorRemoveField(idx) => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    if idx < ed.fields.len() {
                        ed.fields.remove(idx);
                        self.pw_vis.wallet_editor_fields = self
                            .pw_vis
                            .wallet_editor_fields
                            .iter()
                            .filter_map(|&i| {
                                if i == idx {
                                    None
                                } else if i > idx {
                                    Some(i - 1)
                                } else {
                                    Some(i)
                                }
                            })
                            .collect();
                    }
                }
                Task::none()
            }

            Message::WalletEditorFieldNameChanged(idx, v) => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    if let Some(f) = ed.fields.get_mut(idx) {
                        f.name = v;
                    }
                }
                Task::none()
            }

            Message::WalletEditorFieldValueChanged(idx, v) => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    if let Some(f) = ed.fields.get_mut(idx) {
                        f.value = v;
                    }
                }
                Task::none()
            }

            Message::WalletEditorFieldSecretChanged(idx, v) => {
                if let Some(ed) = self.wallet_editor.as_mut() {
                    if let Some(f) = ed.fields.get_mut(idx) {
                        f.is_secret = v;
                        if !v {
                            self.pw_vis.wallet_editor_fields.remove(&idx);
                        }
                    }
                }
                Task::none()
            }

            Message::SaveWallet => {
                if self.vault_write_busy() || !self.is_pro_enabled(ProFeature::Wallets) {
                    return Task::none();
                }
                let Some(ed) = self.wallet_editor.clone() else {
                    return Task::none();
                };
                if ed.name.trim().is_empty() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let mut w = Wallet::default();
                if let Some(id) = ed.id.clone() {
                    w.id = id;
                }
                w.name = ed.name.trim().to_string();
                w.wallet_type = ed.wallet_type.clone();
                w.fields = ed
                    .fields
                    .iter()
                    .filter(|f| !f.name.trim().is_empty() || !f.value.is_empty())
                    .map(|f| {
                        let mut wf = WalletField::default();
                        wf.name = f.name.trim().to_string();
                        wf.value = f.value.clone();
                        wf.is_secret = f.is_secret;
                        wf
                    })
                    .collect();

                let id = next_payload.add_wallet(w);
                self.selected_wallet_id = Some(id);
                self.pw_vis.wallet_editor_fields.clear();
                if let Some(mut old_ed) = self.wallet_editor.take() {
                    old_ed.zeroize_secrets();
                }
                self.persist_payload(next_payload)
            }

            Message::DeleteWallet(id) => {
                self.pending_confirm = None;
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                next_payload.remove_wallet(&id);
                self.revealed_wallet_fields.retain(|(wid, _)| wid != &id);
                if self.selected_wallet_id.as_deref() == Some(id.as_str()) {
                    self.selected_wallet_id = None;
                }
                self.persist_payload(next_payload)
            }

            // Digital Safe
            Message::SafeNotesChanged(v) => {
                self.safe_notes_input = v;
                Task::none()
            }

            Message::PickSafeFileToAdd => {
                if self.safe_busy || !self.is_pro_enabled(ProFeature::DigitalSafe) {
                    return Task::none();
                }
                Task::perform(
                    async {
                        rfd::AsyncFileDialog::new()
                            .set_title("Encrypt File")
                            .pick_file()
                            .await
                            .map(|h| h.path().to_path_buf())
                    },
                    Message::SafeFilePickedToAdd,
                )
            }

            Message::SafeFilePickedToAdd(None) => Task::none(),

            Message::SafeFilePickedToAdd(Some(src_path)) => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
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
                let vault_dir = self.vault_dir();
                let notes = std::mem::take(&mut self.safe_notes_input);
                let session_id = self.session_id;

                self.safe_busy = true;
                Task::perform(
                    async move {
                        let meta =
                            safe::add_safe_file(&vault_dir, &src_path, notes, &key, salt, params)
                                .await
                                .map_err(|e| e.to_string())?;
                        next_payload.safe_files.push(meta.clone());
                        vault::save_vault(&vault_path, key.as_ref(), salt, params, &next_payload)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok((meta, next_payload))
                    },
                    move |result| Message::SafeFileAdded { session_id, result },
                )
            }

            Message::SafeFileAdded { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.safe_busy = false;
                match result {
                    Ok((_meta, saved_payload)) => {
                        self.app_state.set_vault(saved_payload.clone());
                        self.vault_snapshot = Some(saved_payload);
                        self.show_toast(tr(self.lang, Key::ToastFileAdded), false);
                    }
                    Err(e) => {
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            Message::PickSafeExportDest(id) => {
                let default_name = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| v.safe_files.iter().find(|f| f.id == id))
                    .map(|f| f.original_name.clone())
                    .unwrap_or_else(|| "decrypted.bin".to_string());
                Task::perform(
                    async move {
                        let picked = rfd::AsyncFileDialog::new()
                            .set_title("Export Safe File")
                            .set_file_name(&default_name)
                            .save_file()
                            .await
                            .map(|h| h.path().to_path_buf());
                        (id, picked)
                    },
                    |(id, dest)| Message::SafeExportDestPicked(id, dest),
                )
            }

            Message::SafeExportDestPicked(_, None) => Task::none(),

            Message::SafeExportDestPicked(id, Some(dest_path)) => {
                let Some(meta) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| v.safe_files.iter().find(|f| f.id == id))
                    .cloned()
                else {
                    return Task::none();
                };
                let key_opt = self
                    .app_state
                    .master_key
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .clone();
                let Some(key) = key_opt else {
                    return Task::none();
                };
                let vault_dir = self.vault_dir();
                let session_id = self.session_id;
                Task::perform(
                    async move {
                        safe::export_safe_file(&vault_dir, &meta, &dest_path, &key)
                            .await
                            .map_err(|e| e.to_string())
                    },
                    move |result| Message::SafeFileExported { session_id, result },
                )
            }

            Message::SafeFileExported { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                match result {
                    Ok(_path) => self.show_toast(tr(self.lang, Key::ToastFileExported), false),
                    Err(e) => self.show_toast(e, true),
                }
                Task::none()
            }

            Message::RequestDeleteSafeFile(id) => {
                self.pending_safe_delete_id = Some(id);
                Task::none()
            }

            Message::CancelDeleteSafeFile => {
                self.pending_safe_delete_id = None;
                Task::none()
            }

            Message::ConfirmDeleteSafeFile(id) => {
                self.pending_safe_delete_id = None;
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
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
                let vault_dir = self.vault_dir();
                let session_id = self.session_id;

                self.safe_busy = true;
                Task::perform(
                    async move {
                        if let Err(e) = safe::delete_safe_file(&vault_dir, &id).await {
                            if !matches!(e, safe::SafeError::NotFound(_)) {
                                return Err(e.to_string());
                            }
                        }
                        next_payload.safe_files.retain(|f| f.id != id);
                        vault::save_vault(&vault_path, key.as_ref(), salt, params, &next_payload)
                            .await
                            .map_err(|e| e.to_string())?;
                        Ok(next_payload)
                    },
                    move |result| Message::SafeFileDeleted { session_id, result },
                )
            }

            Message::SafeFileDeleted { session_id, result } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                self.safe_busy = false;
                match result {
                    Ok(saved_payload) => {
                        self.app_state.set_vault(saved_payload.clone());
                        self.vault_snapshot = Some(saved_payload);
                        self.show_toast(tr(self.lang, Key::ToastFileDeleted), false);
                    }
                    Err(e) => {
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            // License Activation & Device Management
            Message::LicenseInputChanged(v) => {
                self.license_input = v;
                self.license_error = None;
                Task::none()
            }

            Message::ActivateLicense => {
                if self.license_busy {
                    return Task::none();
                }
                let raw = self.license_input.trim().to_string();
                if raw.is_empty() {
                    return Task::none();
                }
                self.license_error = None;

                // Direct signed token (contains '.') verifies strictly offline against this device
                if raw.contains('.') {
                    match license::verify_license_for_device(&raw, &self.device_hash) {
                        Ok(LicenseStatus::Active(claims)) => {
                            if let Err(e) = paths::save_license_key(&raw) {
                                self.license_error = Some(e.clone());
                                self.show_toast(e, true);
                            } else {
                                paths::remove_license_ref();
                                self.active_license_ref = None;
                                self.license_ref_revealed = false;
                                self.license_status = LicenseStatus::Active(claims);
                                self.license_input.clear();
                                self.license_slots_full = None;
                                self.show_toast(tr(self.lang, Key::ToastLicenseActivated), false);
                            }
                        }
                        Ok(other) => {
                            let err_msg = match &other {
                                LicenseStatus::Invalid(r) => r.clone(),
                                LicenseStatus::Expired(_) => {
                                    tr(self.lang, Key::StatusExpired).to_string()
                                }
                                _ => tr(self.lang, Key::StatusInvalid).to_string(),
                            };
                            self.license_status = other;
                            self.license_error = Some(err_msg.clone());
                            self.show_toast(err_msg, true);
                        }
                        Err(e) => {
                            let msg = e.to_string();
                            self.license_status = LicenseStatus::Invalid(msg.clone());
                            self.license_error = Some(msg.clone());
                            self.show_toast(msg, true);
                        }
                    }
                    return Task::none();
                }

                // Online activation key (e.g. NORY-XXXX-XXXX-XXXX)
                self.license_busy = true;
                let endpoint = license::resolved_activation_endpoint();
                let device_hash = self.device_hash.clone();
                let device_name = self.device_name.clone();
                let key_for_cb = raw.clone();
                Task::perform(
                    async move {
                        license::activate_license_online(
                            &endpoint,
                            &raw,
                            &device_hash,
                            &device_name,
                            None,
                        )
                        .await
                        .map_err(|e| e.to_string())
                    },
                    move |result| Message::LicenseActivationFinished {
                        key: key_for_cb,
                        result,
                    },
                )
            }

            Message::ReplaceDeviceAndActivate(old_device_hash) => {
                if self.license_busy {
                    return Task::none();
                }
                let raw = self.license_input.trim().to_string();
                if raw.is_empty() {
                    return Task::none();
                }
                self.license_busy = true;
                self.license_error = None;
                let endpoint = license::resolved_activation_endpoint();
                let device_hash = self.device_hash.clone();
                let device_name = self.device_name.clone();
                let key_for_cb = raw.clone();
                Task::perform(
                    async move {
                        license::activate_license_online(
                            &endpoint,
                            &raw,
                            &device_hash,
                            &device_name,
                            Some(&old_device_hash),
                        )
                        .await
                        .map_err(|e| e.to_string())
                    },
                    move |result| Message::LicenseActivationFinished {
                        key: key_for_cb,
                        result,
                    },
                )
            }

            Message::CancelLicenseSlotsFull => {
                self.license_slots_full = None;
                self.license_error = None;
                Task::none()
            }

            Message::LicenseActivationFinished { key, result } => {
                self.license_busy = false;
                match result {
                    Ok(ActivationResult::Activated { token, .. }) => {
                        let verified_status =
                            match license::verify_license_for_device(&token, &self.device_hash) {
                                Ok(LicenseStatus::Active(c)) => Ok(LicenseStatus::Active(c)),
                                Ok(other) => Err(match other {
                                    LicenseStatus::Invalid(r) => r,
                                    LicenseStatus::Expired(_) => {
                                        tr(self.lang, Key::StatusExpired).to_string()
                                    }
                                    _ => tr(self.lang, Key::StatusInvalid).to_string(),
                                }),
                                Err(e) => Err(e.to_string()),
                            };
                        match verified_status {
                            Ok(active_status) => {
                                if let Err(e) = paths::save_license_key(&token) {
                                    self.license_error = Some(e.clone());
                                    self.show_toast(e, true);
                                } else {
                                    let _ = paths::save_license_ref(&key);
                                    self.active_license_ref = Some(key);
                                    self.license_ref_revealed = false;
                                    self.license_status = active_status;
                                    self.license_input.clear();
                                    self.license_slots_full = None;
                                    self.license_error = None;
                                    self.show_toast(
                                        tr(self.lang, Key::ToastLicenseActivated),
                                        false,
                                    );
                                }
                            }
                            Err(msg) => {
                                self.license_error = Some(msg.clone());
                                self.show_toast(msg, true);
                            }
                        }
                    }
                    Ok(ActivationResult::SlotsFull {
                        active_devices,
                        max_devices,
                        swaps_remaining,
                        cooldown_days,
                    }) => {
                        self.license_slots_full = Some((
                            active_devices,
                            max_devices,
                            swaps_remaining,
                            cooldown_days,
                        ));
                        self.license_error = None;
                    }
                    Err(msg) => {
                        self.license_error = Some(msg.clone());
                        self.show_toast(msg, true);
                    }
                }
                Task::none()
            }

            Message::RemoveLicense => {
                self.pending_confirm = None;
                if self.license_busy {
                    return Task::none();
                }
                if let Some(ref_key) = paths::load_license_ref() {
                    self.license_busy = true;
                    self.license_error = None;
                    let endpoint = license::resolved_activation_endpoint();
                    let device_hash = self.device_hash.clone();
                    return Task::perform(
                        async move {
                            license::deactivate_license_online(&endpoint, &ref_key, &device_hash)
                                .await
                                .map_err(|e| e.to_string())
                        },
                        Message::LicenseDeactivationFinished,
                    );
                }
                let _ = paths::remove_license_key();
                self.active_license_ref = None;
                self.license_ref_revealed = false;
                self.license_status = LicenseStatus::Unlicensed;
                self.license_input.clear();
                self.license_slots_full = None;
                self.license_error = None;
                self.show_toast(tr(self.lang, Key::ToastLicenseRemoved), false);
                Task::none()
            }

            Message::LicenseDeactivationFinished(res) => {
                self.license_busy = false;
                match res {
                    Ok(()) => {
                        let _ = paths::remove_license_key();
                        self.active_license_ref = None;
                        self.license_ref_revealed = false;
                        self.license_status = LicenseStatus::Unlicensed;
                        self.license_input.clear();
                        self.license_slots_full = None;
                        self.license_error = None;
                        self.show_toast(tr(self.lang, Key::ToastLicenseRemoved), false);
                    }
                    Err(e) => {
                        // Keep the local license intact so the user isn't stranded offline
                        // while the server still holds their device slot.
                        self.license_error = Some(e.clone());
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            // Change Master Password
            Message::PwCurrentChanged(v) => {
                self.pw_current = v;
                Task::none()
            }
            Message::PwNewChanged(v) => {
                self.pw_new = v;
                Task::none()
            }
            Message::PwConfirmChanged(v) => {
                self.pw_confirm = v;
                Task::none()
            }
            Message::SubmitChangePassword => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                if self.pw_current.is_empty() {
                    self.show_toast(tr(self.lang, Key::ErrEmptyPassword), true);
                    return Task::none();
                }
                if self.pw_new.chars().count() < 8 {
                    self.show_toast(tr(self.lang, Key::ErrWeakNewPassword), true);
                    return Task::none();
                }
                if self.pw_new != self.pw_confirm {
                    self.show_toast(tr(self.lang, Key::ErrPasswordMismatch), true);
                    return Task::none();
                }

                let vault_path = PathBuf::from(self.vault_path_input.trim());
                let cur_pw = Zeroizing::new(std::mem::take(&mut self.pw_current));
                let new_pw = Zeroizing::new(std::mem::take(&mut self.pw_new));
                self.pw_confirm.zeroize();
                let session_id = self.session_id;
                self.pw_change_busy = true;
                self.pw_change_error = None;

                Task::perform(
                    async move {
                        let legacy_salt = paths::read_legacy_salt_for_vault(&vault_path);
                        vault::change_master_password(
                            &vault_path,
                            &cur_pw,
                            &new_pw,
                            legacy_salt.as_deref(),
                        )
                        .await
                        .map(|(payload, key, salt, params)| {
                            Arc::new(Mutex::new(Some(LoadedVault {
                                payload,
                                key,
                                salt,
                                params,
                                upgraded: false,
                            })))
                        })
                        .map_err(|e| {
                            let is_auth = matches!(e, VaultError::Crypto(_));
                            (is_auth, e.to_string())
                        })
                    },
                    move |result| Message::PasswordChanged { session_id, result },
                )
            }
            Message::PasswordChanged { session_id, result } => {
                if !self.is_active_session(session_id) {
                    if let Ok(slot) = result {
                        let _ = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                    }
                    return Task::none();
                }
                self.pw_change_busy = false;
                match result {
                    Ok(slot) => {
                        self.pw_change_error = None;
                        self.pw_change_failed_attempts = 0;
                        self.passgen.expanded_change_pw = false;
                        self.pw_vis.master_current = false;
                        self.pw_vis.master_new = false;
                        self.pw_vis.master_confirm = false;
                        if let Some(loaded) = slot.lock().unwrap_or_else(|e| e.into_inner()).take()
                        {
                            self.app_state
                                .unlock_with_kdf(loaded.key, loaded.salt, loaded.params);
                            self.app_state.set_vault(loaded.payload.clone());
                            self.vault_snapshot = Some(loaded.payload);
                            self.refresh_audit();
                            self.show_toast(tr(self.lang, Key::ToastPasswordChanged), false);
                        }
                    }
                    Err((is_auth_err, e)) => {
                        if is_auth_err {
                            self.pw_change_failed_attempts =
                                self.pw_change_failed_attempts.saturating_add(1);
                            if self.pw_change_failed_attempts >= MAX_PASSWORD_ATTEMPTS {
                                self.lock_and_clear(None);
                                return iced::exit();
                            }
                            let remaining = MAX_PASSWORD_ATTEMPTS - self.pw_change_failed_attempts;
                            let msg = format_attempts_left(self.lang, remaining);
                            self.pw_change_error = Some(msg.clone());
                            self.show_toast(msg, true);
                        } else {
                            self.pw_change_error = Some(e.clone());
                            self.show_toast(e, true);
                        }
                    }
                }
                Task::none()
            }

            // Verified Auto-Updater
            Message::OpenUpdatesTab => {
                self.active_tab = NavTab::Settings;
                Task::none()
            }

            Message::ToggleAutoCheckUpdates(enabled) => {
                self.auto_check_updates = enabled;
                self.save_preferences();
                Task::none()
            }

            Message::CheckForUpdates { silent } => {
                if self.update_checking || self.update_installing {
                    return Task::none();
                }
                self.update_checking = true;
                if !silent {
                    self.update_error = None;
                }
                Task::perform(
                    async {
                        updater::check_for_update(
                            updater::DEFAULT_UPDATE_REPO,
                            env!("CARGO_PKG_VERSION"),
                        )
                        .await
                        .map_err(|e| e.to_string())
                    },
                    move |result| Message::UpdateCheckFinished { silent, result },
                )
            }

            Message::UpdateCheckFinished { silent, result } => {
                self.update_checking = false;
                match result {
                    Ok(UpdateCheck::Available(info)) => {
                        self.update_checked_once = true;
                        self.update_no_releases = false;
                        self.update_error = None;
                        self.update_available = Some(info);
                    }
                    Ok(UpdateCheck::UpToDate) => {
                        self.update_checked_once = true;
                        self.update_no_releases = false;
                        self.update_error = None;
                        self.update_available = None;
                    }
                    Ok(UpdateCheck::NoReleases) => {
                        self.update_checked_once = true;
                        self.update_no_releases = true;
                        self.update_error = None;
                        self.update_available = None;
                    }
                    Err(e) => {
                        if !silent {
                            self.update_error = Some(e);
                        }
                    }
                }
                Task::none()
            }

            Message::DownloadAndInstallUpdate => {
                if self.update_installing {
                    return Task::none();
                }
                let Some(info) = self.update_available.clone() else {
                    return Task::none();
                };
                self.update_installing = true;
                self.update_error = None;
                Task::perform(
                    async move {
                        let verified_path = updater::download_and_verify_update(&info)
                            .await
                            .map_err(|e| e.to_string())?;
                        let replace_path = verified_path.clone();
                        let replace_res = tokio::task::spawn_blocking(move || {
                            self_replace::self_replace(&replace_path)
                        })
                        .await
                        .map_err(|e| format!("failed to join update replace task: {e}"))?;
                        let _ = tokio::fs::remove_file(&verified_path).await;
                        replace_res.map_err(|e| format!("failed to replace executable: {e}"))?;
                        Ok(info.version)
                    },
                    Message::UpdateInstallFinished,
                )
            }

            Message::UpdateInstallFinished(Ok(version)) => {
                self.update_installing = false;
                self.update_available = None;
                self.update_installed_version = Some(version.clone());
                self.show_toast(
                    format!("{} v{version}", tr(self.lang, Key::UpdateInstalled)),
                    false,
                );
                Task::none()
            }

            Message::UpdateInstallFinished(Err(e)) => {
                self.update_installing = false;
                self.update_error = Some(e.clone());
                self.show_toast(e, true);
                Task::none()
            }

            Message::RestartApp => {
                if self.vault_write_busy() {
                    self.show_toast(
                        match self.lang {
                            Lang::En => "Wait for the current save to finish before restarting",
                            Lang::Ar => "انتظر اكتمال الحفظ قبل إعادة التشغيل",
                        },
                        true,
                    );
                    return Task::none();
                }
                let exe = resolve_restart_exe_path(
                    self.original_exe_path.as_deref(),
                    std::env::current_exe().ok().as_deref(),
                );
                self.lock_and_clear(None);
                match exe {
                    Some(path) => match std::process::Command::new(&path).spawn() {
                        Ok(_) => iced::exit(),
                        Err(e) => {
                            self.show_toast(
                                format!("Updated, but auto-relaunch failed ({e}). Please reopen the app."),
                                true,
                            );
                            Task::none()
                        }
                    },
                    None => {
                        self.show_toast(
                            "Updated, but executable path could not be resolved. Please reopen the app.",
                            true,
                        );
                        Task::none()
                    }
                }
            }
        }
    }

    fn append_backup_codes(&mut self, service: String) -> Task<Message> {
        if self.vault_write_busy() {
            return Task::none();
        }
        let parsed: Vec<String> = self
            .backup_codes_input
            .split([',', '\n', '\r', '\t', ' '])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        self.backup_codes_input.zeroize();
        if parsed.is_empty() {
            return Task::none();
        }
        let Some(mut next_payload) = self.vault_snapshot.clone() else {
            return Task::none();
        };
        next_payload.add_backup_codes(&service, &parsed);
        self.persist_payload(next_payload)
    }

    fn current_email_sync_config(&self, include_password: bool) -> EmailSyncConfig {
        let port = self.email_port.trim().parse::<u16>().unwrap_or(993);
        let host = if self.email_host.trim().is_empty() {
            "imap.gmail.com".to_string()
        } else {
            self.email_host.trim().to_string()
        };
        let mailbox = if self.email_mailbox.trim().is_empty() {
            "NorythmPasswd".to_string()
        } else {
            self.email_mailbox.trim().to_string()
        };
        EmailSyncConfig {
            host,
            port,
            email: self.email_address.trim().to_string(),
            mailbox,
            app_password: if include_password && !self.email_app_password.trim().is_empty() {
                Some(self.email_app_password.clone())
            } else {
                None
            },
        }
    }

    fn email_sync_view_data(&self) -> views::backups::EmailSyncViewData<'_> {
        views::backups::EmailSyncViewData {
            host: &self.email_host,
            port: &self.email_port,
            email: &self.email_address,
            mailbox: &self.email_mailbox,
            app_password: &self.email_app_password,
            save_in_vault: self.email_save_in_vault,
            backup_password: &self.email_backup_password,
            restore_overwrite: self.email_restore_overwrite,
            busy: self.email_sync_busy,
            list: &self.email_backups,
            error: self.email_sync_error.as_deref(),
        }
    }

    fn trigger_backup(&mut self, granular: bool) -> Task<Message> {
        if self.backup_busy {
            return Task::none();
        }
        let dir_str = self.backup_dir_input.trim().to_string();
        if dir_str.is_empty() {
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
        let custom_pw = Zeroizing::new(std::mem::take(&mut self.export_backup_password));
        let session_id = self.session_id;

        self.backup_busy = true;
        Task::perform(
            async move {
                if !custom_pw.is_empty() {
                    if granular {
                        backup::export_all_granular_backups_with_password(
                            &target_dir,
                            &payload,
                            &custom_pw,
                        )
                        .await
                        .map_err(|e| e.to_string())
                    } else {
                        let p = backup::export_encrypted_backup_with_password(
                            &target_dir,
                            &payload,
                            BackupScope::FullVault,
                            &custom_pw,
                        )
                        .await
                        .map_err(|e| e.to_string())?;
                        Ok(vec![p])
                    }
                } else if granular {
                    backup::export_all_granular_backups(&target_dir, &payload, &key, salt, params)
                        .await
                        .map_err(|e| e.to_string())
                } else {
                    let p = backup::export_encrypted_backup(
                        &target_dir,
                        &payload,
                        BackupScope::FullVault,
                        &key,
                        salt,
                        params,
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    Ok(vec![p])
                }
            },
            move |result| Message::BackupCompleted { session_id, result },
        )
    }

    fn active_tab_title_key(&self) -> Key {
        match self.active_tab {
            NavTab::Logins => Key::TabLogins,
            NavTab::Totp => Key::TabTotp,
            NavTab::Audit => Key::TabAudit,
            NavTab::Backups => Key::TabBackups,
            NavTab::Wallets => Key::TabWallets,
            NavTab::Safe => Key::TabSafe,
            NavTab::Settings => Key::TabSettings,
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let tokens = self.current_theme.tokens(&self.custom_colors);
        if !self.app_state.is_unlocked() {
            return self.unlock_view(tokens);
        }

        let sidebar = self.sidebar_view(tokens);
        let topbar = self.topbar_view(tokens);

        let main_content: Element<'_, Message> = match self.active_tab {
            NavTab::Logins => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::logins::logins_view(
                        payload,
                        &self.search_query,
                        &self.selected_section,
                        self.selected_service.as_deref(),
                        self.reveal_password,
                        self.pw_vis.login_editor,
                        self.editor.as_ref(),
                        &self.passgen,
                        views::logins::CategoryManagerView {
                            open: self.cat_mgr_open,
                            new_name: &self.cat_mgr_new_name,
                            rename_target: self.cat_mgr_rename_target.as_deref(),
                            rename_input: &self.cat_mgr_rename_input,
                        },
                        &self.backup_codes_input,
                        self.pending_codes_import.as_ref(),
                        self.pending_confirm.as_ref(),
                        self.now_unix,
                        self.saving,
                        self.lang,
                        tokens,
                    )
                } else {
                    txt("").into()
                }
            }
            NavTab::Totp => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::logins::totp_view(
                        payload,
                        self.totp_sub_tab,
                        &self.totp_search_query,
                        self.now_unix,
                        &self.totp_codes_service,
                        &self.backup_codes_input,
                        &self.attach_targets,
                        self.pending_codes_import.as_ref(),
                        self.pending_confirm.as_ref(),
                        self.lang,
                        tokens,
                    )
                } else {
                    txt("").into()
                }
            }
            NavTab::Audit => views::audit::audit_view(
                self.audit_report.as_ref(),
                self.is_pro_enabled(ProFeature::HibpScanner),
                self.hibp_running,
                self.hibp_results.as_deref(),
                self.hibp_error.as_deref(),
                self.lang,
                tokens,
            ),
            NavTab::Backups => views::backups::backups_view(
                &self.backup_dir_input,
                &self.export_backup_password,
                &self.last_exported_backups,
                self.backup_busy,
                self.is_pro_enabled(ProFeature::GranularBackups),
                &self.restore_file_input,
                &self.restore_password,
                self.restore_overwrite,
                self.restore_busy,
                self.restore_summary.as_deref(),
                self.email_sync_view_data(),
                &self.pw_vis,
                self.lang,
                tokens,
            ),
            NavTab::Wallets => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::wallets::wallets_view(
                        payload,
                        &self.wallets_search_query,
                        self.selected_wallet_id.as_deref(),
                        &self.revealed_wallet_fields,
                        &self.pw_vis.wallet_editor_fields,
                        self.wallet_editor.as_ref(),
                        self.pending_confirm.as_ref(),
                        self.is_pro_enabled(ProFeature::Wallets),
                        self.saving,
                        self.lang,
                        tokens,
                    )
                } else {
                    txt("").into()
                }
            }
            NavTab::Safe => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::safe::safe_view(
                        payload,
                        &self.safe_search_query,
                        &self.safe_notes_input,
                        self.pending_safe_delete_id.as_deref(),
                        self.is_pro_enabled(ProFeature::DigitalSafe),
                        self.safe_busy,
                        self.lang,
                        tokens,
                    )
                } else {
                    txt("").into()
                }
            }
            NavTab::Settings => views::settings::settings_view(
                self.lang,
                self.current_theme,
                &self.custom_colors,
                self.font_pref,
                self.auto_lock_secs(),
                views::settings::LicenseViewData {
                    status: &self.license_status,
                    input: &self.license_input,
                    active_key_ref: self.active_license_ref.as_deref(),
                    active_key_revealed: self.license_ref_revealed,
                    busy: self.license_busy,
                    error: self.license_error.as_deref(),
                    device_name: &self.device_name,
                    slots_full: self.license_slots_full.as_ref().map(
                        |(devs, max_d, swaps, cd)| views::settings::LicenseSlotsFullView {
                            active_devices: devs.as_slice(),
                            max_devices: *max_d,
                            swaps_remaining: *swaps,
                            cooldown_days: *cd,
                        },
                    ),
                    pending_confirm: self.pending_confirm.as_ref(),
                },
                &self.pw_current,
                &self.pw_new,
                &self.pw_confirm,
                &self.pw_vis,
                self.pw_change_busy,
                self.pw_change_error.as_deref(),
                &self.passgen,
                views::settings::UpdatesViewData {
                    current_version: env!("CARGO_PKG_VERSION"),
                    auto_check: self.auto_check_updates,
                    checking: self.update_checking,
                    installing: self.update_installing,
                    checked_once: self.update_checked_once,
                    no_releases: self.update_no_releases,
                    available: self.update_available.as_ref(),
                    installed_version: self.update_installed_version.as_deref(),
                    error: self.update_error.as_deref(),
                },
                tokens,
            ),
        };

        let mut workspace = column![topbar, hairline(tokens)].height(Length::Fill);

        if let Some((ref msg, is_err, has_undo, _)) = self.toast {
            let mut toast_row = row![txt(msg).size(12).color(if is_err {
                tokens.danger
            } else {
                tokens.success
            })]
            .spacing(8)
            .align_y(Alignment::Center);

            if has_undo && self.undo_backup_code.is_some() {
                toast_row = toast_row.push(
                    button(
                        row![
                            icon(Icon::Undo, 12.0, tokens.accent),
                            t(self.lang, Key::Undo).size(11).color(tokens.accent),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::UndoBackupCode)
                    .padding(Padding::from([3, 8]))
                    .style(ghost_btn(tokens)),
                );
            }

            workspace = workspace.push(
                container(
                    row![
                        space::horizontal(),
                        container(toast_row)
                            .padding(Padding::from([5, 12]))
                            .style(toast_style(tokens, is_err)),
                    ]
                    .width(Length::Fill),
                )
                .padding(Padding::from([8, 16])),
            );
        }

        workspace = workspace.push(main_content);

        let resize_handle = mouse_area(
            container(
                container(Space::new())
                    .width(Length::Fixed(if self.resizing_sidebar { 2.0 } else { 1.0 }))
                    .height(Length::Fill)
                    .style(resize_handle_style(tokens, self.resizing_sidebar)),
            )
            .width(Length::Fixed(6.0))
            .height(Length::Fill)
            .center_x(Length::Fixed(6.0)),
        )
        .on_press(Message::StartSidebarResize)
        .interaction(mouse::Interaction::ResizingHorizontally);

        container(
            row![
                sidebar,
                resize_handle,
                container(workspace).width(Length::Fill).height(Length::Fill)
            ]
            .height(Length::Fill),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(workspace_bg_style(tokens))
        .into()
    }

    fn topbar_view(&self, tokens: theme::ThemeTokens) -> Element<'_, Message> {
        let lock_secs = self.auto_lock_secs();
        let timer_text = if lock_secs == 0 {
            tr(self.lang, Key::Never).to_string()
        } else {
            let remaining = lock_secs.saturating_sub(self.last_activity.elapsed().as_secs());
            format!("{:02}:{:02}", remaining / 60, remaining % 60)
        };

        let mut top_row = row![
            t(self.lang, self.active_tab_title_key()).size(16),
            space::horizontal(),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if let Some(ref info) = self.update_available {
            top_row = top_row.push(
                button(
                    txt(format!(
                        "{} v{}",
                        tr(self.lang, Key::UpdateAvailable),
                        info.version
                    ))
                    .size(11)
                    .color(tokens.accent_text),
                )
                .on_press(Message::OpenUpdatesTab)
                .padding(Padding::from([4, 10]))
                .style(primary_btn(tokens)),
            );
        }

        top_row = top_row
            .push(txt(timer_text).size(11).color(tokens.text_muted))
            .push(
                button(icon(Icon::Lock, 15.0, tokens.danger))
                    .on_press(Message::LockVault)
                    .padding(Padding::from([6, 8]))
                    .style(ghost_danger_btn(tokens)),
            );

        container(top_row)
            .height(Length::Fixed(46.0))
            .width(Length::Fill)
            .padding(Padding::from([0, 18]))
            .center_y(Length::Fixed(46.0))
            .style(topbar_style(tokens))
            .into()
    }

    fn sidebar_view(&self, tokens: theme::ThemeTokens) -> Element<'_, Message> {
        // 6 primary vault tabs — each with a 100% unique SVG icon. Settings lives in footer below.
        let tabs: [(NavTab, Icon, Key); 6] = [
            (NavTab::Logins, Icon::Key, Key::TabLogins),
            (NavTab::Totp, Icon::ClockOtp, Key::TabTotp),
            (NavTab::Audit, Icon::ShieldCheck, Key::TabAudit),
            (NavTab::Backups, Icon::CloudUpload, Key::TabBackups),
            (NavTab::Wallets, Icon::Wallet, Key::TabWallets),
            (NavTab::Safe, Icon::SafeVault, Key::TabSafe),
        ];

        let rail_width = self.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        let show_labels = rail_width >= SIDEBAR_LABEL_THRESHOLD;

        let top_header: Element<'_, Message> = if show_labels {
            row![
                icon(Icon::Lock, 15.0, tokens.accent),
                txt(tr(self.lang, Key::AppName)).size(14),
                space::horizontal(),
                button(icon(Icon::Sidebar, 15.0, tokens.text_muted))
                    .on_press(Message::ToggleRail)
                    .padding(Padding::from([5, 6]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
            .into()
        } else {
            container(
                button(icon(Icon::Sidebar, 16.0, tokens.text_muted))
                    .on_press(Message::ToggleRail)
                    .padding(Padding::from([6, 8]))
                    .style(ghost_btn(tokens)),
            )
            .width(Length::Fill)
            .center_x(Length::Fill)
            .into()
        };

        let mut nav = column![
            container(top_header).padding(Padding::from([4, 4])),
            Space::new().height(4),
            hairline(tokens),
            Space::new().height(4),
        ]
        .spacing(3);

        for (tab, ic, key) in tabs {
            let active = self.active_tab == tab;
            let ic_color = if active {
                tokens.accent
            } else {
                tokens.text_muted
            };
            let bar_color = if active {
                tokens.accent
            } else {
                Color::TRANSPARENT
            };
            let accent_bar = container(Space::new())
                .width(Length::Fixed(2.0))
                .height(Length::Fixed(18.0))
                .style(accent_bar_style(bar_color));

            let btn_content: Element<'_, Message> = if show_labels {
                row![accent_bar, icon(ic, 16.0, ic_color), t(self.lang, key).size(13)]
                    .spacing(10)
                    .align_y(Alignment::Center)
                    .into()
            } else {
                row![accent_bar, icon(ic, 17.0, ic_color)]
                    .spacing(8)
                    .align_y(Alignment::Center)
                    .into()
            };

            let raw_btn = button(btn_content)
                .on_press(Message::SelectTab(tab))
                .width(Length::Fill)
                .padding(Padding::from([9, 8]))
                .style(nav_rail_btn(tokens, active));

            let nav_item: Element<'_, Message> = if show_labels {
                raw_btn.into()
            } else {
                tooltip(
                    raw_btn,
                    container(t(self.lang, key).size(12))
                        .padding(Padding::from([5, 10]))
                        .style(tooltip_style(tokens)),
                    tooltip::Position::Right,
                )
                .gap(8)
                .into()
            };

            nav = nav.push(nav_item);
        }

        // Separated footer utility slot: Settings (above Lock) + Lock
        let settings_active = self.active_tab == NavTab::Settings;
        let settings_ic_color = if settings_active {
            tokens.accent
        } else {
            tokens.text_muted
        };
        let settings_bar = container(Space::new())
            .width(Length::Fixed(2.0))
            .height(Length::Fixed(18.0))
            .style(accent_bar_style(if settings_active {
                tokens.accent
            } else {
                Color::TRANSPARENT
            }));
        let settings_raw = button(if show_labels {
            Element::from(
                row![
                    settings_bar,
                    icon(Icon::Sliders, 15.0, settings_ic_color),
                    t(self.lang, Key::TabSettings).size(13),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
        } else {
            Element::from(
                row![settings_bar, icon(Icon::Sliders, 16.0, settings_ic_color)]
                    .spacing(8)
                    .align_y(Alignment::Center),
            )
        })
        .on_press(Message::SelectTab(NavTab::Settings))
        .width(Length::Fill)
        .padding(Padding::from([8, 8]))
        .style(nav_rail_btn(tokens, settings_active));

        let settings_btn: Element<'_, Message> = if show_labels {
            settings_raw.into()
        } else {
            tooltip(
                settings_raw,
                container(t(self.lang, Key::TabSettings).size(12))
                    .padding(Padding::from([5, 10]))
                    .style(tooltip_style(tokens)),
                tooltip::Position::Right,
            )
            .gap(8)
            .into()
        };

        let lock_btn: Element<'_, Message> = if show_labels {
            button(
                row![
                    icon(Icon::Lock, 14.0, tokens.danger),
                    t(self.lang, Key::LockVault).size(13),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .on_press(Message::LockVault)
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(ghost_danger_btn(tokens))
            .into()
        } else {
            tooltip(
                container(
                    button(icon(Icon::Lock, 16.0, tokens.danger))
                        .on_press(Message::LockVault)
                        .padding(Padding::from([8, 9]))
                        .style(ghost_danger_btn(tokens)),
                )
                .width(Length::Fill)
                .center_x(Length::Fill),
                container(t(self.lang, Key::LockVault).size(12))
                    .padding(Padding::from([5, 10]))
                    .style(tooltip_style(tokens)),
                tooltip::Position::Right,
            )
            .gap(8)
            .into()
        };

        let footer = column![
            hairline(tokens),
            Space::new().height(4),
            settings_btn,
            lock_btn,
        ]
        .spacing(4);

        container(
            column![nav, container(column![]).height(Length::Fill), footer].height(Length::Fill),
        )
        .width(Length::Fixed(rail_width))
        .height(Length::Fill)
        .padding(Padding::from([10, 8]))
        .style(rail_style(tokens))
        .into()
    }

    fn unlock_view(&self, tokens: theme::ThemeTokens) -> Element<'_, Message> {
        let is_create = self.create_mode;

        let action_key = if self.unlock_busy {
            if is_create {
                Key::Creating
            } else {
                Key::Unlocking
            }
        } else if is_create {
            Key::CreateVault
        } else {
            Key::Unlock
        };

        let submit_btn = if self.unlock_busy {
            button(t(self.lang, action_key).size(14))
                .width(Length::Fill)
                .padding(Padding::from([10, 16]))
                .style(primary_btn(tokens))
        } else {
            button(t(self.lang, action_key).size(14))
                .on_press(Message::SubmitUnlockOrCreate)
                .width(Length::Fill)
                .padding(Padding::from([10, 16]))
                .style(primary_btn(tokens))
        };

        let lang_toggle = row![
            icon(Icon::Globe, 14.0, tokens.text_muted),
            button(txt("EN").size(11))
                .on_press(Message::SetLang(Lang::En))
                .padding(Padding::from([4, 9]))
                .style(if self.lang == Lang::En {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
            button(txt("عربي").size(11))
                .on_press(Message::SetLang(Lang::Ar))
                .padding(Padding::from([4, 9]))
                .style(if self.lang == Lang::Ar {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center);

        let mut card = column![
            row![
                row![
                    icon(Icon::Lock, 19.0, tokens.accent),
                    txt(tr(self.lang, Key::AppName)).size(20),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                space::horizontal(),
                lang_toggle,
            ]
            .align_y(Alignment::Center),
            hairline(tokens),
            row![
                button(t(self.lang, Key::OpenVault).size(12))
                    .on_press(Message::ToggleCreateMode(false))
                    .padding(Padding::from([6, 14]))
                    .style(if !is_create {
                        primary_btn(tokens)
                    } else {
                        secondary_btn(tokens)
                    }),
                button(t(self.lang, Key::NewVault).size(12))
                    .on_press(Message::ToggleCreateMode(true))
                    .padding(Padding::from([6, 14]))
                    .style(if is_create {
                        primary_btn(tokens)
                    } else {
                        secondary_btn(tokens)
                    }),
            ]
            .spacing(8),
            t(self.lang, Key::VaultPath)
                .size(11)
                .color(tokens.text_muted),
            row![
                input("/path/to/vault.enc", &self.vault_path_input, self.lang)
                    .on_input(Message::VaultPathChanged)
                    .padding(9)
                    .style(input_style(tokens))
                    .width(Length::Fill),
                button(t(self.lang, Key::Browse).size(12))
                    .on_press(if is_create {
                        Message::BrowseNewVaultFile
                    } else {
                        Message::BrowseVaultFile
                    })
                    .padding(Padding::from([9, 12]))
                    .style(secondary_btn(tokens)),
            ]
            .spacing(8),
            t(self.lang, Key::MasterPassword)
                .size(11)
                .color(tokens.text_muted),
            row![
                input(
                    tr(self.lang, Key::MasterPassword),
                    &self.master_password,
                    self.lang
                )
                .on_input(Message::MasterPasswordChanged)
                .on_submit(Message::SubmitUnlockOrCreate)
                .secure(!self.pw_vis.unlock_master)
                .padding(9)
                .style(input_style(tokens))
                .width(Length::Fill),
                button(icon(
                    if self.pw_vis.unlock_master {
                        Icon::EyeOff
                    } else {
                        Icon::Eye
                    },
                    14.0,
                    tokens.text_muted,
                ))
                .on_press(Message::TogglePasswordVisibility(
                    PasswordField::UnlockMaster
                ))
                .padding(Padding::from([9, 10]))
                .style(ghost_btn(tokens)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(10);

        if is_create {
            card = card
                .push(
                    t(self.lang, Key::ConfirmPassword)
                        .size(11)
                        .color(tokens.text_muted),
                )
                .push(
                    row![
                        input(
                            tr(self.lang, Key::ConfirmPassword),
                            &self.confirm_password,
                            self.lang,
                        )
                        .on_input(Message::ConfirmPasswordChanged)
                        .on_submit(Message::SubmitUnlockOrCreate)
                        .secure(!self.pw_vis.unlock_confirm)
                        .padding(9)
                        .style(input_style(tokens))
                        .width(Length::Fill),
                        button(icon(
                            if self.pw_vis.unlock_confirm {
                                Icon::EyeOff
                            } else {
                                Icon::Eye
                            },
                            14.0,
                            tokens.text_muted,
                        ))
                        .on_press(Message::TogglePasswordVisibility(
                            PasswordField::UnlockConfirm
                        ))
                        .padding(Padding::from([9, 10]))
                        .style(ghost_btn(tokens)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
        }

        if let Some(ref err) = self.unlock_error {
            card = card.push(txt_block(err, self.lang).size(12).color(tokens.danger));
        }

        card = card.push(submit_btn);

        container(
            container(card)
                .width(Length::Fixed(460.0))
                .padding(24)
                .style(sheet_style(tokens)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .style(workspace_bg_style(tokens))
        .into()
    }
}

fn format_attempts_left(lang: Lang, remaining: u8) -> String {
    match lang {
        Lang::En => {
            let word = if remaining == 1 { "attempt" } else { "attempts" };
            format!("Incorrect password — {remaining} {word} left")
        }
        Lang::Ar => {
            if remaining == 1 {
                "كلمة المرور خاطئة — تبقّت محاولة واحدة".to_string()
            } else {
                format!("كلمة المرور خاطئة — تبقّى {remaining} محاولات")
            }
        }
    }
}

fn current_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn session_completion_guard_rejects_locked_and_stale_sessions() {
        assert!(is_session_completion_valid(true, 3, 3));
        assert!(!is_session_completion_valid(false, 3, 3));
        assert!(!is_session_completion_valid(true, 4, 3));
        assert!(!is_session_completion_valid(false, 4, 3));
    }

    #[test]
    fn auto_lock_detects_sleep_suspend_and_ignores_background_messages() {
        // Monotonic clock stalled during 8-hour laptop suspend, but wall clock advanced
        assert!(should_auto_lock(900, 5, 1_700_000_000, 1_700_028_800));
        // Normal monotonic expiry also locks
        assert!(should_auto_lock(300, 300, 1_700_000_000, 1_700_000_100));
        // Still within timeout on both clocks
        assert!(!should_auto_lock(300, 120, 1_700_000_000, 1_700_000_120));
        // Auto-lock disabled ("Never")
        assert!(!should_auto_lock(0, 99_999, 1_700_000_000, 1_700_099_999));

        // Background async completions and ticks MUST NOT reset idle timer
        assert!(!Message::Tick.is_user_activity());
        assert!(!Message::VaultSaved {
            session_id: 1,
            result: Err("err".into()),
        }
        .is_user_activity());
        assert!(!Message::HibpCompleted {
            session_id: 1,
            result: Ok(Vec::new()),
        }
        .is_user_activity());
        assert!(!Message::UpdateCheckFinished {
            silent: true,
            result: Ok(UpdateCheck::NoReleases),
        }
        .is_user_activity());
        assert!(!Message::PasswordChanged {
            session_id: 1,
            result: Err((false, "err".into())),
        }
        .is_user_activity());

        // Real user interactions DO reset idle timer
        assert!(Message::UserActivity.is_user_activity());
        assert!(Message::SelectTab(NavTab::Settings).is_user_activity());
        assert!(Message::SearchChanged("gh".into()).is_user_activity());
    }

    #[test]
    fn editor_and_wallet_drafts_zeroize_secrets() {
        let mut ed = EditorState::new_empty();
        ed.password = "TopSecretPassword!".into();
        ed.totp_secret = "JBSWY3DPEHPK3PXP".into();
        ed.email = "alice@example.com".into();
        ed.username = "alice".into();
        ed.phone_digits = "1012345678".into();
        ed.zeroize_secrets();
        assert!(ed.password.is_empty());
        assert!(ed.totp_secret.is_empty());
        assert!(ed.email.is_empty());
        assert!(ed.username.is_empty());
        assert!(ed.phone_digits.is_empty());

        let mut wed = WalletEditorState::new_empty();
        wed.fields[1].value = "twelve word seed phrase".into();
        wed.zeroize_secrets();
        assert!(wed.fields.iter().all(|f| f.value.is_empty() && f.name.is_empty()));
    }

    #[test]
    fn restart_exe_path_prefers_captured_and_strips_linux_deleted_suffix() {
        let captured = PathBuf::from("/usr/local/bin/norythmpasswd-gui");
        let deleted = PathBuf::from("/usr/local/bin/norythmpasswd-gui (deleted)");

        assert_eq!(
            resolve_restart_exe_path(Some(&captured), Some(&deleted)),
            Some(captured.clone())
        );
        assert_eq!(
            resolve_restart_exe_path(None, Some(&deleted)),
            Some(captured)
        );
    }

    #[test]
    fn unlock_error_distinguishes_crypto_from_io() {
        let crypto_err = VaultError::Crypto(masterpasswd_core::crypto::CryptoError::DecryptionFailed);
        let (is_auth, msg) = classify_unlock_error(&crypto_err, "Invalid password");
        assert!(is_auth);
        assert_eq!(msg, "Invalid password");

        let io_err = VaultError::Io(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "vault missing",
        ));
        let (is_auth_io, io_msg) = classify_unlock_error(&io_err, "Invalid password");
        assert!(!is_auth_io);
        assert!(io_msg.contains("vault missing"));
    }

    #[test]
    fn service_name_collision_prevents_silent_overwrite() {
        let mut map = HashMap::new();
        map.insert("GitHub".to_string(), VaultEntry::default());
        map.insert("GitLab".to_string(), VaultEntry::default());

        // New entry colliding case-insensitively is blocked
        assert!(has_service_name_collision(&map, None, "github"));
        // New distinct entry is allowed
        assert!(!has_service_name_collision(&map, None, "Bitbucket"));
        // Renaming GitHub -> GitLab collides with existing GitLab
        assert!(has_service_name_collision(&map, Some("GitHub"), "gitlab"));
        // Editing GitHub in place (or changing case GitHub -> github) is allowed
        assert!(!has_service_name_collision(&map, Some("GitHub"), "GitHub"));
        assert!(!has_service_name_collision(&map, Some("GitHub"), "github"));
    }

    #[test]
    fn bundled_app_icon_decodes_cleanly() {
        assert!(
            load_app_icon().is_some(),
            "bundled icon-256.png must decode into a valid iced window icon"
        );
    }

    #[test]
    fn dropped_file_routing_respects_lock_state_and_active_tab() {
        // Locked screen only accepts vault files
        assert_eq!(
            classify_dropped_file(false, NavTab::Logins, std::path::Path::new("my.enc")),
            DropAction::SetVaultPath
        );
        assert_eq!(
            classify_dropped_file(false, NavTab::Logins, std::path::Path::new("codes.txt")),
            DropAction::Ignore
        );

        // Unlocked routing by active tab
        assert_eq!(
            classify_dropped_file(true, NavTab::Backups, std::path::Path::new("vault.npbak")),
            DropAction::SetRestoreFile
        );
        assert_eq!(
            classify_dropped_file(true, NavTab::Safe, std::path::Path::new("passport.pdf")),
            DropAction::AddSafeFile
        );
        assert_eq!(
            classify_dropped_file(true, NavTab::Logins, std::path::Path::new("github.txt")),
            DropAction::ImportBackupCodes
        );
        assert_eq!(
            classify_dropped_file(true, NavTab::Logins, std::path::Path::new("movie.mkv")),
            DropAction::Ignore
        );
    }

    #[tokio::test]
    async fn backup_codes_file_reader_rejects_oversized_files() {
        let dir = std::env::temp_dir().join(format!("mp-drop-cap-{}", std::process::id()));
        let _ = tokio::fs::create_dir_all(&dir).await;
        let big = dir.join("huge.txt");
        let data = vec![b'a'; (MAX_DROPPED_TEXT_BYTES as usize) + 16];
        tokio::fs::write(&big, &data).await.unwrap();
        let err = read_backup_codes_file_bounded(&big)
            .await
            .expect_err("files over 1 MB must be rejected");
        assert!(err.contains("too large"));
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[test]
    fn mask_license_key_hides_middle_segments_and_short_strings() {
        assert_eq!(
            mask_license_key("NORY-ABCD-EFGH-1234"),
            "NORY-••••-••••-1234"
        );
        assert_eq!(mask_license_key("NORY-1234-5678"), "NORY-••••-5678");
        assert_eq!(mask_license_key("ABCDEFGHIJKL"), "ABCD••••IJKL");
        assert_eq!(mask_license_key("short"), "••••••••");
    }

    #[test]
    fn password_visibility_toggles_and_resets_cleanly() {
        let mut vis = PasswordVisibility::default();
        vis.toggle(PasswordField::UnlockMaster);
        vis.toggle(PasswordField::LoginEditor);
        vis.toggle(PasswordField::MasterNew);
        vis.toggle(PasswordField::BackupExport);
        vis.toggle(PasswordField::EmailApp);
        vis.wallet_editor_fields.insert(1);
        assert!(vis.unlock_master);
        assert!(vis.login_editor);
        assert!(vis.master_new);
        assert!(vis.backup_export);
        assert!(vis.email_app);
        assert!(vis.wallet_editor_fields.contains(&1));

        vis.toggle(PasswordField::LoginEditor);
        assert!(!vis.login_editor);

        vis.reset();
        assert!(!vis.unlock_master);
        assert!(!vis.master_new);
        assert!(!vis.backup_export);
        assert!(!vis.email_app);
        assert!(vis.wallet_editor_fields.is_empty());
    }

    #[test]
    fn editor_from_entry_preserves_legacy_unprefixed_phone_without_forcing_country() {
        let mut legacy = VaultEntry::default();
        legacy.phone = "01012345678".to_string();
        let ed_legacy = EditorState::from_entry("Bank", &legacy);
        assert!(ed_legacy.phone_country.is_empty());
        assert_eq!(ed_legacy.phone_digits, "01012345678");

        let mut intl = VaultEntry::default();
        intl.phone = "+49 1512345678".to_string();
        let ed_intl = EditorState::from_entry("DEBank", &intl);
        assert_eq!(ed_intl.phone_country, "DE");
        assert_eq!(ed_intl.phone_digits, "1512345678");
    }

    #[test]
    fn section_filter_is_locale_independent_and_never_leaks_uncategorized_label() {
        assert!(SectionFilter::All.matches_entry_section(""));
        assert!(SectionFilter::All.matches_entry_section("Work"));
        assert_eq!(SectionFilter::All.prefill_section(), None);

        assert!(SectionFilter::Uncategorized.matches_entry_section(""));
        assert!(SectionFilter::Uncategorized.matches_entry_section("   "));
        assert!(!SectionFilter::Uncategorized.matches_entry_section("Work"));
        assert_eq!(SectionFilter::Uncategorized.prefill_section(), None);

        let work = SectionFilter::Named("Work".to_string());
        assert!(work.matches_entry_section("work"));
        assert!(!work.matches_entry_section(""));
        assert_eq!(work.prefill_section(), Some("Work"));
    }
}
