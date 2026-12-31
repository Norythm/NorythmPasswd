#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod anim;
mod backdrop;
mod brand_icons;
mod clipboard;
mod color_picker;
mod i18n;
mod icon_fetch;
mod icons;
mod paths;
mod theme;
mod views;
mod widgets;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use iced::widget::{
    button, column, container, mouse_area, pick_list, progress_bar, row, scrollable, space, stack,
    text, text_editor, tooltip, Space,
};
use iced::{
    mouse, Alignment, Background, Border, Color, Element, Length, Padding, Size, Subscription, Task,
    Theme,
};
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

use crate::color_picker::{
    color_to_hex, harmonize_palette_from_accent, hsv_to_rgb, random_harmonious_accent, rgb_to_hsv,
    ColorStudioTarget,
};
use crate::i18n::{input, t, tr, txt, txt_block, Key, Lang};
use crate::icons::{
    brand_emblem, combine_phone_dial, handle_phone_digits_input, icon, split_phone_dial_opt, Icon,
};
use crate::paths::{
    AppConfig, ViewMode, INSPECTOR_MAX_W, INSPECTOR_MIN_W, LIST_PANE_MAX_W, LIST_PANE_MIN_W,
};
use crate::theme::{
    accent_bar_style, active_mono_font, active_ui_font_semibold, banner_style,
    borderless_input_style, category_dot_border, detail_row_style, empty_state_badge_style, floating_bulk_bar_style,
    floating_toast_style, ghost_btn, ghost_danger_btn, hero_card_style, input_style, menu_style,
    modal_backdrop_style, nav_rail_btn, pick_list_style, pill_search_container_style,
    popover_card_style, primary_btn, progress_style, rail_style, resize_handle_style,
    resolved_category_color_with_preview, secondary_btn, segmented_bar_style, segmented_tab_btn,
    sidebar_category_btn, sz, tooltip_style, topbar_style, with_alpha, workspace_bg_style,
    AppTheme, CustomColors, FontPreference, UiDensity,
};
use crate::views::{badge, hairline, kbd_hint, pro_badge_btn};
use crate::widgets::{architectural_backdrop, diamond_divider, sidebar_sliding_indicator};

const DEFAULT_AUTO_LOCK_SECS: u64 = 15 * 60;
const TOAST_TTL_SECS: u64 = 5;
const MAX_PASSWORD_ATTEMPTS: u8 = 3;
const MAX_DROPPED_TEXT_BYTES: u64 = 1_048_576;
const MAX_CSV_IMPORT_BYTES: u64 = 8 * 1_048_576;
const SIDEBAR_MIN_W: f32 = 58.0;
const SIDEBAR_MAX_W: f32 = 300.0;
const SIDEBAR_LABEL_THRESHOLD: f32 = 135.0;
pub const SPLIT_PANE_MIN_WIDTH: f32 = 1050.0;
const APP_ICON_PNG: &[u8] = include_bytes!("../assets/icon-256.png");
pub const LOGINS_SEARCH_ID: &str = "logins_search_input";
pub const TOTP_SEARCH_ID: &str = "totp_search_input";
pub const WALLETS_SEARCH_ID: &str = "wallets_search_input";
pub const SAFE_SEARCH_ID: &str = "safe_search_input";

pub fn is_split_pane_width(width: f32) -> bool {
    width >= SPLIT_PANE_MIN_WIDTH
}

/// Pure selection stepper for ↑/↓ keyboard list navigation.
pub fn step_selection_index(current: Option<usize>, len: usize, delta: isize) -> Option<usize> {
    if len == 0 {
        return None;
    }
    match current {
        None => {
            if delta >= 0 {
                Some(0)
            } else {
                Some(len - 1)
            }
        }
        Some(idx) => {
            let next = (idx as isize + delta).clamp(0, (len - 1) as isize) as usize;
            Some(next)
        }
    }
}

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
    let initial_font = cfg.font_pref.resolve(cfg.lang);
    theme::init_loaded_fonts(loaded_fonts);
    theme::set_active_font_pref(cfg.font_pref);
    theme::set_active_lang(cfg.lang);
    theme::set_active_density(cfg.ui_density);

    // Always enable transparent surface so toggling Frosted Glass Mode works live without restart
    // (opaque themes paint alpha = 1.0 pixels so they look 100% solid).
    let mut window_settings = iced::window::Settings {
        size: Size::new(1240.0, 780.0),
        icon: load_app_icon(),
        transparent: true,
        blur: cfg.custom_colors.backdrop_blur,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SettingsTab {
    #[default]
    Appearance,
    Security,
    ProLicense,
    Updates,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum SectionFilter {
    #[default]
    All,
    Favorites,
    Uncategorized,
    Named(String),
}

impl SectionFilter {
    pub fn matches_entry(&self, entry: &VaultEntry) -> bool {
        match self {
            Self::Favorites => entry.starred,
            _ => self.matches_entry_section(&entry.section),
        }
    }

    pub fn matches_entry_section(&self, raw_section: &str) -> bool {
        let trimmed = raw_section.trim();
        match self {
            Self::All | Self::Favorites => true,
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
    BulkDeleteLogins,
    DeleteWallet(String),
    DeleteCategory(String),
    DeleteBackupCode(String, usize),
    RemoveTotp(String),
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

/// Memoized derived view data invalidated ONLY when `vault`, `search_query`, `selected_section`,
/// or `lang` changes — never recomputed while typing inside Editor, Notes, Wallets, or Settings.
#[derive(Debug, Clone, Default)]
pub struct DerivedVaultCache {
    pub vault_rev: u64,
    pub all_count: usize,
    pub fav_count: usize,
    pub totp_count: usize,
    pub wallet_count: usize,
    pub safe_count: usize,
    pub categories: Vec<(String, usize, bool)>,
    pub uncat_count: usize,
    pub resolved_brands: HashMap<String, Option<usize>>,

    pub filter_vault_rev: u64,
    pub filter_query: String,
    pub filter_section: SectionFilter,
    pub filter_lang: Lang,
    pub filtered_keys: Vec<String>,
    pub favorite_keys: Vec<String>,
    pub category_groups: Vec<(Option<String>, Vec<String>)>,
}

impl DerivedVaultCache {
    pub fn sync_vault(&mut self, vault_rev: u64, payload: Option<&VaultPayload>) {
        if self.vault_rev == vault_rev && vault_rev != 0 {
            return;
        }
        self.vault_rev = vault_rev;
        self.categories.clear();
        self.resolved_brands.clear();

        let Some(p) = payload else {
            self.all_count = 0;
            self.fav_count = 0;
            self.totp_count = 0;
            self.wallet_count = 0;
            self.safe_count = 0;
            self.uncat_count = 0;
            return;
        };

        self.all_count = p.vault.len();
        self.fav_count = p.favorites_count();
        self.totp_count = p.totp_count();
        self.wallet_count = p.wallets.len();
        self.safe_count = p.safe_files.len();
        self.uncat_count = p.uncategorized_count();

        let cats = p.all_categories();
        self.categories.reserve(cats.len());
        for cat in cats {
            let count = p.category_count(&cat);
            let pinned = p.is_category_pinned(&cat);
            self.categories.push((cat, count, pinned));
        }

        self.resolved_brands.reserve(p.vault.len());
        for (id, entry) in &p.vault {
            let idx =
                brand_icons::resolve_brand_index(entry.display_name(id), entry.icon.as_deref());
            self.resolved_brands.insert(id.clone(), idx);
        }
    }

    pub fn sync_filter(
        &mut self,
        vault_rev: u64,
        payload: Option<&VaultPayload>,
        query: &str,
        section: &SectionFilter,
        lang: Lang,
    ) {
        self.sync_vault(vault_rev, payload);
        if self.filter_vault_rev == vault_rev
            && self.filter_query == query
            && self.filter_section == *section
            && self.filter_lang == lang
            && vault_rev != 0
        {
            return;
        }

        self.filter_vault_rev = vault_rev;
        self.filter_query.clear();
        self.filter_query.push_str(query);
        self.filter_section = section.clone();
        self.filter_lang = lang;
        self.filtered_keys.clear();
        self.favorite_keys.clear();
        self.category_groups.clear();

        let Some(p) = payload else {
            return;
        };

        let uncat_label = tr(lang, Key::Uncategorized);
        let q = query.trim().to_lowercase();
        let mut entries: Vec<(&String, &VaultEntry)> = p
            .vault
            .iter()
            .filter(|(id, entry)| {
                let display_name = entry.display_name(id);
                let entry_sec = if entry.section.trim().is_empty() {
                    uncat_label
                } else {
                    entry.section.trim()
                };
                let matches_sec = section.matches_entry(entry);
                let matches_q = q.is_empty()
                    || display_name.to_lowercase().contains(&q)
                    || entry.email.to_lowercase().contains(&q)
                    || entry.username.to_lowercase().contains(&q)
                    || entry.phone.to_lowercase().contains(&q)
                    || entry.notes.to_lowercase().contains(&q)
                    || entry_sec.to_lowercase().contains(&q)
                    || entry
                        .icon
                        .as_deref()
                        .map(|ic| ic.to_lowercase().contains(&q))
                        .unwrap_or(false);
                matches_sec && matches_q
            })
            .collect();

        entries.sort_by(|a, b| {
            b.1.starred
                .cmp(&a.1.starred)
                .then_with(|| vault::compare_login_entries(a.0, a.1, b.0, b.1))
        });

        self.filtered_keys = entries.iter().map(|(k, _)| (*k).clone()).collect();

        if *section == SectionFilter::All {
            let (favs, others) = views::logins::split_favorite_entries(entries);
            self.favorite_keys = favs.iter().map(|(k, _)| (*k).clone()).collect();

            if !others.is_empty() {
                for (cat, _, _) in &self.categories {
                    let group: Vec<String> = others
                        .iter()
                        .filter(|(_, e)| e.section.trim().eq_ignore_ascii_case(cat))
                        .map(|(k, _)| (*k).clone())
                        .collect();
                    if !group.is_empty() {
                        self.category_groups.push((Some(cat.clone()), group));
                    }
                }
                let uncat_group: Vec<String> = others
                    .iter()
                    .filter(|(_, e)| e.section.trim().is_empty())
                    .map(|(k, _)| (*k).clone())
                    .collect();
                if !uncat_group.is_empty() {
                    self.category_groups.push((None, uncat_group));
                }
            }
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
    pub icon: Option<String>,
    pub icon_input: String,
    pub icon_picker_open: bool,
    pub icon_picker_query: String,
    pub logo_fetching: bool,
    pub logo_fetch_error: Option<String>,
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
            icon: None,
            icon_input: String::new(),
            icon_picker_open: false,
            icon_picker_query: String::new(),
            logo_fetching: false,
            logo_fetch_error: None,
        }
    }

    fn from_entry(id: &str, entry: &VaultEntry) -> Self {
        let (country_opt, digits) = split_phone_dial_opt(&entry.phone);
        let icon_input = entry
            .icon
            .as_deref()
            .map(|raw| {
                raw.strip_prefix(icon_fetch::CACHED_ICON_PREFIX)
                    .unwrap_or(raw)
                    .to_string()
            })
            .unwrap_or_default();
        Self {
            original_service: Some(id.to_string()),
            service: entry.display_name(id).to_string(),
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
            icon: entry.icon.clone(),
            icon_input,
            icon_picker_open: false,
            icon_picker_query: String::new(),
            logo_fetching: false,
            logo_fetch_error: None,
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
    SelectSettingsTab(SettingsTab),
    OpenLicenseTab,
    SetViewMode(ViewMode),
    CloseInspector,
    ToggleRail,
    StartSidebarResize,
    SidebarResizeMove(f32),
    EndSidebarResize,
    StartInspectorResize,
    InspectorResizeMove(f32),
    EndInspectorResize,
    ModifiersChanged(bool),
    LockVault,
    ShortcutLock,
    ShortcutSearch,
    ShortcutNew,
    ShortcutEscape,
    ShortcutNavUp,
    ShortcutNavDown,
    ShortcutCopyPassword,
    ShortcutCopyEmail,
    ShortcutCopyTotp,
    RequestConfirm(PendingConfirm),
    CancelConfirm,
    TogglePasswordVisibility(PasswordField),
    ToggleWalletEditorFieldReveal(usize),
    ToggleRevealLicenseKey,
    Tick,
    AnimTick,
    WindowResized(f32),
    FlushConfigSave,
    BackdropApplied,
    ToggleShortcutsModal,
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
    SetUiDensity(UiDensity),
    ToggleGlassMode(bool),
    GlassOpacityChanged(f32),
    ToggleAutoHarmonize(bool),
    ToggleGradientAccent(bool),
    ApplyGradientPreset(&'static str, &'static str),
    RandomizeStudioColors,
    ToggleAutoFetchLogos(bool),
    SelectColorTarget(ColorStudioTarget),
    ColorStudioSvChanged(f32, f32),
    ColorStudioHueChanged(f32),
    ColorStudioSatChanged(f32),
    ColorStudioValChanged(f32),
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
    ClickLoginRow(String),
    ToggleEntryStarred(String),
    ToggleImportDrawer,
    ToggleBulkQuickAdd,
    BulkQuickAddAction(text_editor::Action),
    SubmitBulkQuickAdd,
    ToggleBulkSelectMode,
    BulkToggleSelect(String),
    BulkSelectAll,
    BulkClearSelection,
    BulkMoveCategory(String),
    BulkSetStarred(bool),
    BulkConfirmDelete,
    ToggleCategoryPinned(String),
    ToggleEditCategoryPopover(String),
    ToggleWorkspaceCategoryEditor(String),
    ToggleFavoritesSectionCollapsed,
    ToggleSidebarAddCategory,
    ToggleCategoryCustomPicker,
    CategoryColorSvChanged(f32, f32),
    CategoryColorHueChanged(f32),
    CommitCategoryColorPreview,
    ResetCategoryColor(String),
    SetCategoryColor(String, String),
    OpenLoginFromAudit(String),
    BackToLoginsList,
    ToggleRevealPassword,
    CopySecret {
        label: String,
        value: String,
        copy_id: Option<String>,
    },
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
    ToggleEditorIconPicker,
    EditorIconInputChanged(String),
    EditorIconQueryChanged(String),
    EditorIconSelected(Option<String>),
    FetchEditorLogo,
    EditorLogoFetched {
        session_id: u64,
        query: String,
        result: Result<String, String>,
    },
    TogglePassgenPanel { for_master: bool },
    PassgenLengthChanged(u32),
    PassgenUppercaseToggled(bool),
    PassgenNumbersToggled(bool),
    PassgenSymbolsToggled(bool),
    PassgenApply { for_master: bool },
    NewCategoryInputChanged(String),
    CreateCategoryFromManager,
    StartRenameCategory(String),
    CategoryRenameInputChanged(String),
    CommitRenameCategory,
    CancelRenameCategory,
    DeleteCategory(String),
    SaveEntry,
    DeleteEntry(String),
    EditEntryFromTotp(String),
    RemoveTotpFromEntry(String),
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
    BackToWalletsList,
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
                | Message::AnimTick
                | Message::WindowResized(_)
                | Message::ModifiersChanged(_)
                | Message::FlushConfigSave
                | Message::BackdropApplied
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
                | Message::EditorLogoFetched { .. }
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
    ui_density: UiDensity,
    view_mode: ViewMode,
    color_target: ColorStudioTarget,
    studio_h: f32,
    studio_s: f32,
    studio_v: f32,
    shortcuts_modal_open: bool,
    sidebar_width: f32,
    resizing_sidebar: bool,
    list_pane_width: f32,
    inspector_width: f32,
    resizing_inspector: bool,
    shift_held: bool,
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
    settings_tab: SettingsTab,
    totp_sub_tab: TotpSubTab,
    vault_snapshot: Option<VaultPayload>,
    vault_rev: u64,
    vault_cache: DerivedVaultCache,
    auto_fetch_logos: bool,
    randomize_nonce: u64,
    pending_auto_fetch: Option<(String, Instant)>,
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
    sidebar_add_cat_open: bool,
    cat_mgr_new_name: String,
    cat_mgr_rename_target: Option<String>,
    cat_mgr_rename_input: String,
    editing_category: Option<String>,
    workspace_cat_editor_open: bool,
    cat_custom_picker_open: bool,
    cat_picker_h: f32,
    cat_picker_s: f32,
    cat_picker_v: f32,
    cat_color_preview: Option<(String, String)>,
    pending_cat_color_commit: Option<(String, String)>,
    favorites_section_collapsed: bool,
    import_drawer_open: bool,
    bulk_quick_add_open: bool,
    bulk_quick_add_content: text_editor::Content,
    bulk_select_mode: bool,
    bulk_selected: HashSet<String>,
    bulk_anchor: Option<String>,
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

    // Timers & Animations
    window_width: f32,
    anim: anim::AnimationState,
    now_unix: u64,
    now_subsec: f64,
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

        let initial_tokens = cfg.theme.tokens(&cfg.custom_colors);
        let (studio_h, studio_s, studio_v) = rgb_to_hsv(initial_tokens.accent);

        let app = Self {
            app_state: AppState::new(),
            lang: cfg.lang,
            current_theme: cfg.theme,
            custom_colors: cfg.custom_colors,
            font_pref: cfg.font_pref,
            ui_density: cfg.ui_density,
            view_mode: cfg.view_mode,
            color_target: ColorStudioTarget::Accent,
            studio_h,
            studio_s,
            studio_v,
            shortcuts_modal_open: false,
            sidebar_width: cfg.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W),
            resizing_sidebar: false,
            list_pane_width: cfg.list_pane_width.clamp(LIST_PANE_MIN_W, LIST_PANE_MAX_W),
            inspector_width: cfg.inspector_width.clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W),
            resizing_inspector: false,
            shift_held: false,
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
            settings_tab: SettingsTab::Appearance,
            totp_sub_tab: TotpSubTab::Live2fa,
            vault_snapshot: None,
            vault_rev: 0,
            vault_cache: DerivedVaultCache::default(),
            auto_fetch_logos: cfg.auto_fetch_logos,
            randomize_nonce: 0,
            pending_auto_fetch: None,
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
            sidebar_add_cat_open: false,
            cat_mgr_new_name: String::new(),
            cat_mgr_rename_target: None,
            cat_mgr_rename_input: String::new(),
            editing_category: None,
            workspace_cat_editor_open: false,
            cat_custom_picker_open: false,
            cat_picker_h: 220.0,
            cat_picker_s: 0.75,
            cat_picker_v: 0.90,
            cat_color_preview: None,
            pending_cat_color_commit: None,
            favorites_section_collapsed: false,
            import_drawer_open: false,
            bulk_quick_add_open: false,
            bulk_quick_add_content: text_editor::Content::new(),
            bulk_select_mode: false,
            bulk_selected: HashSet::new(),
            bulk_anchor: None,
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

            window_width: 1240.0,
            anim: anim::AnimationState::new(),
            now_unix: current_unix_secs(),
            now_subsec: current_unix_secs_f64(),
            last_activity: Instant::now(),
            last_activity_unix: current_unix_secs(),
        };

        let backdrop_task = app.sync_window_backdrop_task();
        let update_task = if cfg.auto_check_updates {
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

        (app, Task::batch([backdrop_task, update_task]))
    }

    fn resolved_tokens(&self) -> theme::ThemeTokens {
        let target = self.current_theme.tokens(&self.custom_colors);
        self.anim.resolve_theme_tokens(target, Instant::now())
    }

    fn invalidate_vault_cache(&mut self) {
        self.vault_rev = self.vault_rev.wrapping_add(1).max(1);
        self.vault_cache.sync_filter(
            self.vault_rev,
            self.vault_snapshot.as_ref(),
            &self.search_query,
            &self.selected_section,
            self.lang,
        );
    }

    fn refresh_filter_cache(&mut self) {
        self.vault_cache.sync_filter(
            self.vault_rev,
            self.vault_snapshot.as_ref(),
            &self.search_query,
            &self.selected_section,
            self.lang,
        );
    }

    fn sync_studio_hsv_from_target(&mut self) {
        let t = self.current_theme.tokens(&self.custom_colors);
        let c = match self.color_target {
            ColorStudioTarget::Accent => t.accent,
            ColorStudioTarget::AccentEnd => t.accent_end,
            ColorStudioTarget::Background => t.bg,
            ColorStudioTarget::Surface => t.surface,
            ColorStudioTarget::Text => t.text,
        };
        let (h, s, v) = rgb_to_hsv(c);
        self.studio_h = h;
        self.studio_s = s;
        self.studio_v = v;
    }

    fn apply_studio_color(&mut self) {
        let picked = hsv_to_rgb(self.studio_h, self.studio_s, self.studio_v);
        let hex = color_to_hex(picked);
        match self.color_target {
            ColorStudioTarget::Accent => {
                self.custom_colors.accent_hex = hex;
                if self.custom_colors.auto_harmonize {
                    let is_light = self.current_theme.is_light_base();
                    let (bg, surf, txt_hex) = harmonize_palette_from_accent(picked, is_light);
                    self.custom_colors.bg_hex = bg;
                    self.custom_colors.surface_hex = surf;
                    self.custom_colors.text_hex = txt_hex;
                }
            }
            ColorStudioTarget::AccentEnd => self.custom_colors.accent_end_hex = hex,
            ColorStudioTarget::Background => self.custom_colors.bg_hex = hex,
            ColorStudioTarget::Surface => self.custom_colors.surface_hex = hex,
            ColorStudioTarget::Text => self.custom_colors.text_hex = hex,
        }
    }

    fn sync_window_backdrop_task(&self) -> Task<Message> {
        let glass_active = self.current_theme.is_glassy() || self.custom_colors.glass_mode;
        let enable_blur = glass_active && self.custom_colors.backdrop_blur;
        let dark_mode = !self.current_theme.tokens(&self.custom_colors).is_light;
        iced::window::oldest().then(move |id_opt| match id_opt {
            Some(id) => iced::window::raw_id::<Message>(id).map(move |raw| {
                backdrop::apply_window_backdrop(raw, enable_blur, dark_mode);
                Message::BackdropApplied
            }),
            None => Task::none(),
        })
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
            ui_density: self.ui_density,
            view_mode: self.view_mode,
            sidebar_width: self.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W),
            list_pane_width: self.list_pane_width.clamp(LIST_PANE_MIN_W, LIST_PANE_MAX_W),
            inspector_width: self.inspector_width.clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W),
            auto_check_updates: self.auto_check_updates,
            auto_fetch_logos: self.auto_fetch_logos,
        };
        paths::save_app_config(&cfg);
    }

    fn active_edited_category(&self) -> Option<String> {
        if let Some(ref cat) = self.editing_category {
            return Some(cat.clone());
        }
        if self.workspace_cat_editor_open {
            if let SectionFilter::Named(ref cat) = self.selected_section {
                return Some(cat.clone());
            }
        }
        None
    }

    fn sync_cat_picker_hsv(&mut self, cat: &str) {
        let tokens = self.current_theme.tokens(&self.custom_colors);
        let saved = self
            .vault_snapshot
            .as_ref()
            .and_then(|v| v.category_color(cat));
        let preview = self
            .cat_color_preview
            .as_ref()
            .map(|(c, h)| (c.as_str(), h.as_str()));
        let col = resolved_category_color_with_preview(cat, saved, preview, tokens.accent);
        let (h, s, v) = rgb_to_hsv(col);
        self.cat_picker_h = h;
        self.cat_picker_s = s;
        self.cat_picker_v = v;
    }

    fn cat_color_preview_ref(&self) -> Option<(&str, &str)> {
        self.cat_color_preview
            .as_ref()
            .map(|(c, h)| (c.as_str(), h.as_str()))
    }

    fn is_inspector_open(&self) -> bool {
        is_inspector_open_for(
            self.active_tab,
            self.selected_service.is_some(),
            self.editor.is_some(),
            self.selected_wallet_id.is_some(),
            self.wallet_editor.is_some(),
        )
    }

    fn show_toast(&mut self, msg: impl Into<String>, is_error: bool) {
        let now = Instant::now();
        self.toast = Some((msg.into(), is_error, false, now));
        self.anim.trigger_toast_enter(now);
    }

    fn show_undo_toast(&mut self, msg: impl Into<String>) {
        let now = Instant::now();
        self.toast = Some((msg.into(), false, true, now));
        self.anim.trigger_toast_enter(now);
    }

    fn has_live_totp_visible(&self) -> bool {
        if !self.app_state.is_unlocked() {
            return false;
        }
        let Some(ref payload) = self.vault_snapshot else {
            return false;
        };
        match self.active_tab {
            NavTab::Totp if self.totp_sub_tab == TotpSubTab::Live2fa => payload
                .vault
                .values()
                .any(|e| !e.totp_secret.trim().is_empty()),
            NavTab::Logins if self.editor.is_none() => self
                .selected_service
                .as_deref()
                .and_then(|s| payload.vault.get(s))
                .map(|e| !e.totp_secret.trim().is_empty())
                .unwrap_or(false),
            _ => false,
        }
    }

    fn filtered_login_names(&self) -> Vec<String> {
        let Some(ref payload) = self.vault_snapshot else {
            return Vec::new();
        };
        let uncat_label = tr(self.lang, Key::Uncategorized);
        let q = self.search_query.trim().to_lowercase();
        let mut entries: Vec<(&String, &VaultEntry)> = payload
            .vault
            .iter()
            .filter(|(id, entry)| {
                let display_name = entry.display_name(id);
                let entry_sec = if entry.section.trim().is_empty() {
                    uncat_label
                } else {
                    entry.section.trim()
                };
                let matches_sec = self.selected_section.matches_entry(entry);
                let matches_q = q.is_empty()
                    || display_name.to_lowercase().contains(&q)
                    || entry.email.to_lowercase().contains(&q)
                    || entry.username.to_lowercase().contains(&q)
                    || entry.phone.to_lowercase().contains(&q)
                    || entry.notes.to_lowercase().contains(&q)
                    || entry_sec.to_lowercase().contains(&q)
                    || entry
                        .icon
                        .as_deref()
                        .map(|ic| ic.to_lowercase().contains(&q))
                        .unwrap_or(false);
                matches_sec && matches_q
            })
            .collect();
        entries.sort_by(|a, b| {
            b.1.starred
                .cmp(&a.1.starred)
                .then_with(|| vault::compare_login_entries(a.0, a.1, b.0, b.1))
        });
        entries.into_iter().map(|(k, _)| k.clone()).collect()
    }

    fn filtered_wallet_ids(&self) -> Vec<String> {
        let Some(ref payload) = self.vault_snapshot else {
            return Vec::new();
        };
        let q = self.wallets_search_query.trim().to_lowercase();
        payload
            .wallets
            .iter()
            .filter(|w| {
                q.is_empty()
                    || w.name.to_lowercase().contains(&q)
                    || w.wallet_type.to_lowercase().contains(&q)
                    || w.fields.iter().any(|f| {
                        f.name.to_lowercase().contains(&q)
                            || (!f.is_secret && f.value.to_lowercase().contains(&q))
                    })
            })
            .map(|w| w.id.clone())
            .collect()
    }

    fn sync_strength_target(&mut self, password: &str) {
        if password.is_empty() {
            self.anim.set_strength_target(0.0);
        } else {
            let s = passgen::evaluate_strength(password);
            let target = match s.tier {
                passgen::StrengthTier::VeryWeak => 0.18,
                passgen::StrengthTier::Weak => 0.36,
                passgen::StrengthTier::Fair => 0.58,
                passgen::StrengthTier::Strong => 0.80,
                passgen::StrengthTier::VeryStrong => 1.0,
            };
            self.anim.set_strength_target(target);
        }
    }

    fn title(&self) -> String {
        tr(self.lang, Key::AppName).to_string()
    }

    fn theme(&self) -> Theme {
        self.current_theme
            .iced_theme_from_tokens(self.resolved_tokens())
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subs: Vec<Subscription<Message>> = Vec::with_capacity(4);
        subs.push(iced::time::every(Duration::from_secs(1)).map(|_| Message::Tick));

        // Zero-idle-cost high-FPS subscription: ONLY active while an animation, clipboard
        // countdown bar, or visible live TOTP countdown is actually in motion.
        let now = Instant::now();
        if self.anim.needs_high_fps(now) {
            subs.push(iced::time::every(Duration::from_millis(16)).map(|_| Message::AnimTick));
        } else if self.has_live_totp_visible() {
            subs.push(iced::time::every(Duration::from_millis(50)).map(|_| Message::AnimTick));
        }

        subs.push(iced::event::listen_with(|event, status, _id| {
            let not_captured = status == iced::event::Status::Ignored;
            match event {
                iced::Event::Window(iced::window::Event::FileDropped(path)) => {
                    Some(Message::FileDropped(path))
                }
                iced::Event::Window(iced::window::Event::Resized(size)) => {
                    Some(Message::WindowResized(size.width))
                }
                iced::Event::Mouse(
                    iced::mouse::Event::ButtonPressed(_)
                    | iced::mouse::Event::WheelScrolled { .. },
                ) => Some(Message::UserActivity),
                iced::Event::Keyboard(iced::keyboard::Event::ModifiersChanged(mods)) => {
                    Some(Message::ModifiersChanged(mods.shift()))
                }
                iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
                    key, modifiers, ..
                }) => {
                    use iced::keyboard::key::Named;
                    use iced::keyboard::Key;

                    if modifiers.command() {
                        if let Key::Character(ref ch) = key {
                            match ch.as_str() {
                                "l" | "L" => return Some(Message::ShortcutLock),
                                "k" | "K" | "f" | "F" => return Some(Message::ShortcutSearch),
                                "n" | "N" => return Some(Message::ShortcutNew),
                                "t" | "T" => return Some(Message::ShortcutCopyTotp),
                                "c" | "C" if modifiers.shift() => {
                                    return Some(Message::ShortcutCopyEmail)
                                }
                                "c" | "C" if not_captured => {
                                    return Some(Message::ShortcutCopyPassword)
                                }
                                _ => {}
                            }
                        }
                    } else if key == Key::Named(Named::Escape) {
                        return Some(Message::ShortcutEscape);
                    } else if not_captured && key == Key::Named(Named::ArrowUp) {
                        return Some(Message::ShortcutNavUp);
                    } else if not_captured && key == Key::Named(Named::ArrowDown) {
                        return Some(Message::ShortcutNavDown);
                    }
                    // Only emit UserActivity when not captured by a text input; captured
                    // keystrokes already trigger input messages which count as user activity
                    // (eliminates 2x redundant full-tree view() rebuilds per keystroke!).
                    if not_captured {
                        Some(Message::UserActivity)
                    } else {
                        None
                    }
                }
                _ => None,
            }
        }));

        if self.resizing_sidebar {
            subs.push(iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::SidebarResizeMove(position.x))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) => Some(Message::EndSidebarResize),
                _ => None,
            }));
        } else if self.resizing_inspector {
            subs.push(iced::event::listen_with(|event, _status, _id| match event {
                iced::Event::Mouse(iced::mouse::Event::CursorMoved { position }) => {
                    Some(Message::InspectorResizeMove(position.x))
                }
                iced::Event::Mouse(iced::mouse::Event::ButtonReleased(
                    iced::mouse::Button::Left,
                )) => Some(Message::EndInspectorResize),
                _ => None,
            }));
        }

        Subscription::batch(subs)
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
        self.resizing_inspector = false;
        self.shift_held = false;
        self.sidebar_add_cat_open = false;
        self.cat_mgr_new_name.clear();
        self.cat_mgr_rename_target = None;
        self.cat_mgr_rename_input.clear();
        self.editing_category = None;
        self.workspace_cat_editor_open = false;
        self.cat_custom_picker_open = false;
        self.cat_color_preview = None;
        self.pending_cat_color_commit = None;
        self.favorites_section_collapsed = false;
        self.import_drawer_open = false;
        self.bulk_quick_add_open = false;
        self.bulk_quick_add_content = text_editor::Content::new();
        self.bulk_select_mode = false;
        self.bulk_selected.clear();
        self.bulk_anchor = None;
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
        self.pending_auto_fetch = None;
        self.invalidate_vault_cache();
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
        self.shortcuts_modal_open = false;
        self.anim.reset();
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
                self.now_subsec = current_unix_secs_f64();
                let now = Instant::now();
                self.anim.step(now);
                if self.anim.take_due_config_save(now) {
                    self.save_preferences();
                }
                if let Some((_, _, has_undo, shown_at)) = self.toast {
                    let ttl = if has_undo { 10 } else { TOAST_TTL_SECS };
                    if shown_at.elapsed() >= Duration::from_secs(ttl) {
                        self.toast = None;
                        self.anim.clear_toast();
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
                // Opt-in debounced (~600ms) auto-fetch while typing a new unmatched service name
                if self.auto_fetch_logos {
                    let due = self
                        .pending_auto_fetch
                        .as_ref()
                        .map(|(_, at)| now.duration_since(*at) >= Duration::from_millis(600))
                        .unwrap_or(false);
                    if due {
                        if let Some((query, _)) = self.pending_auto_fetch.take() {
                            if let Some(ed) = self.editor.as_mut() {
                                let active_q = if !ed.icon_input.trim().is_empty() {
                                    ed.icon_input.trim()
                                } else {
                                    ed.service.trim()
                                };
                                let already_cached = ed
                                    .icon
                                    .as_deref()
                                    .map(|s| s.starts_with(icon_fetch::CACHED_ICON_PREFIX))
                                    .unwrap_or(false);
                                if active_q.eq_ignore_ascii_case(&query)
                                    && !already_cached
                                    && !ed.logo_fetching
                                    && brand_icons::resolve_brand_index(&query, None).is_none()
                                {
                                    ed.logo_fetching = true;
                                    ed.logo_fetch_error = None;
                                    let session_id = self.session_id;
                                    let q_clone = query.clone();
                                    return Task::perform(
                                        async move { icon_fetch::fetch_and_cache_logo(q_clone).await },
                                        move |result| Message::EditorLogoFetched {
                                            session_id,
                                            query,
                                            result,
                                        },
                                    );
                                }
                            }
                        }
                    }
                }
                Task::none()
            }

            Message::AnimTick => {
                self.now_subsec = current_unix_secs_f64();
                self.now_unix = self.now_subsec as u64;
                let now = Instant::now();
                self.anim.step(now);
                if self.anim.take_due_config_save(now) {
                    self.save_preferences();
                }
                Task::none()
            }

            Message::WindowResized(width) => {
                self.window_width = width;
                Task::none()
            }

            Message::FlushConfigSave => {
                self.anim.clear_pending_config_save();
                self.save_preferences();
                Task::none()
            }

            Message::BackdropApplied => Task::none(),

            Message::ToggleShortcutsModal => {
                self.shortcuts_modal_open = !self.shortcuts_modal_open;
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
                match self.active_tab {
                    NavTab::Totp => {
                        iced::widget::operation::focus(iced::widget::Id::new(TOTP_SEARCH_ID))
                    }
                    NavTab::Wallets => {
                        if !is_split_pane_width(self.window_width) {
                            if let Some(mut ed) = self.wallet_editor.take() {
                                ed.zeroize_secrets();
                            }
                            self.selected_wallet_id = None;
                        }
                        iced::widget::operation::focus(iced::widget::Id::new(WALLETS_SEARCH_ID))
                    }
                    NavTab::Safe => {
                        iced::widget::operation::focus(iced::widget::Id::new(SAFE_SEARCH_ID))
                    }
                    _ => {
                        self.active_tab = NavTab::Logins;
                        if !is_split_pane_width(self.window_width) {
                            if let Some(mut ed) = self.editor.take() {
                                ed.zeroize_secrets();
                            }
                            self.pending_editor_save = None;
                            self.selected_service = None;
                        }
                        iced::widget::operation::focus(iced::widget::Id::new(LOGINS_SEARCH_ID))
                    }
                }
            }

            Message::ShortcutNew => {
                if !self.app_state.is_unlocked() {
                    return Task::none();
                }
                match self.active_tab {
                    NavTab::Logins => self.update(Message::StartAddEntry),
                    NavTab::Wallets => self.update(Message::StartAddWallet),
                    _ => Task::none(),
                }
            }

            Message::ShortcutNavUp | Message::ShortcutNavDown => {
                if !self.app_state.is_unlocked() {
                    return Task::none();
                }
                let delta: isize = if matches!(message, Message::ShortcutNavUp) {
                    -1
                } else {
                    1
                };
                match self.active_tab {
                    NavTab::Logins if self.editor.is_none() => {
                        let names = self.filtered_login_names();
                        let cur = self
                            .selected_service
                            .as_deref()
                            .and_then(|s| names.iter().position(|n| n == s));
                        if let Some(next_idx) = step_selection_index(cur, names.len(), delta) {
                            return self.update(Message::SelectService(names[next_idx].clone()));
                        }
                    }
                    NavTab::Wallets if self.wallet_editor.is_none() => {
                        let ids = self.filtered_wallet_ids();
                        let cur = self
                            .selected_wallet_id
                            .as_deref()
                            .and_then(|id| ids.iter().position(|x| x == id));
                        if let Some(next_idx) = step_selection_index(cur, ids.len(), delta) {
                            return self.update(Message::SelectWallet(ids[next_idx].clone()));
                        }
                    }
                    _ => {}
                }
                Task::none()
            }

            Message::ShortcutCopyPassword => {
                if !self.app_state.is_unlocked()
                    || self.active_tab != NavTab::Logins
                    || self.editor.is_some()
                {
                    return Task::none();
                }
                let Some(svc) = self.selected_service.clone() else {
                    return Task::none();
                };
                let (disp, pw) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| {
                        v.vault
                            .get(&svc)
                            .map(|e| (e.display_name(&svc).to_string(), e.password.clone()))
                    })
                    .unwrap_or_default();
                if pw.is_empty() {
                    return Task::none();
                }
                self.update(Message::CopySecret {
                    label: format!("{disp} {}", tr(self.lang, Key::Password)),
                    value: pw,
                    copy_id: Some(format!("detail:pw:{svc}")),
                })
            }

            Message::ShortcutCopyEmail => {
                if !self.app_state.is_unlocked()
                    || self.active_tab != NavTab::Logins
                    || self.editor.is_some()
                {
                    return Task::none();
                }
                let Some(svc) = self.selected_service.clone() else {
                    return Task::none();
                };
                let (disp, val) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| {
                        v.vault.get(&svc).map(|e| {
                            let target = if !e.email.is_empty() {
                                e.email.clone()
                            } else {
                                e.username.clone()
                            };
                            (e.display_name(&svc).to_string(), target)
                        })
                    })
                    .unwrap_or_default();
                if val.is_empty() {
                    return Task::none();
                }
                self.update(Message::CopySecret {
                    label: format!("{disp} {}", tr(self.lang, Key::EmailLabel)),
                    value: val,
                    copy_id: Some(format!("detail:email:{svc}")),
                })
            }

            Message::ShortcutCopyTotp => {
                if !self.app_state.is_unlocked() || self.editor.is_some() {
                    return Task::none();
                }
                let Some(svc) = self.selected_service.clone() else {
                    return Task::none();
                };
                let (disp, secret) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| {
                        v.vault.get(&svc).map(|e| {
                            (
                                e.display_name(&svc).to_string(),
                                e.totp_secret.trim().to_string(),
                            )
                        })
                    })
                    .unwrap_or_default();
                if secret.is_empty() {
                    return Task::none();
                }
                match totp::generate_totp_at(&secret, self.now_unix) {
                    Ok(code) => self.update(Message::CopySecret {
                        label: format!("{disp} 2FA"),
                        value: code.code,
                        copy_id: Some(format!("detail:totp:{svc}")),
                    }),
                    Err(_) => {
                        self.show_toast(tr(self.lang, Key::InvalidSecret), true);
                        Task::none()
                    }
                }
            }

            Message::ShortcutEscape => {
                if self.shortcuts_modal_open {
                    self.shortcuts_modal_open = false;
                    return Task::none();
                }
                if let Some(ed) = self.editor.as_mut() {
                    if ed.icon_picker_open {
                        ed.icon_picker_open = false;
                        ed.icon_picker_query.clear();
                        return Task::none();
                    }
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
                if self.import_drawer_open {
                    self.import_drawer_open = false;
                    self.bulk_quick_add_open = false;
                    self.bulk_quick_add_content = text_editor::Content::new();
                    return Task::none();
                }
                if self.workspace_cat_editor_open {
                    self.workspace_cat_editor_open = false;
                    self.cat_custom_picker_open = false;
                    self.cat_color_preview = None;
                    self.cat_mgr_rename_target = None;
                    self.cat_mgr_rename_input.clear();
                    return Task::none();
                }
                if self.editing_category.is_some() {
                    self.editing_category = None;
                    self.cat_custom_picker_open = false;
                    self.cat_color_preview = None;
                    self.cat_mgr_rename_target = None;
                    self.cat_mgr_rename_input.clear();
                    return Task::none();
                }
                if self.sidebar_add_cat_open {
                    self.sidebar_add_cat_open = false;
                    self.cat_mgr_new_name.clear();
                    return Task::none();
                }
                if self.bulk_select_mode || !self.bulk_selected.is_empty() {
                    self.bulk_select_mode = false;
                    self.bulk_selected.clear();
                    self.bulk_anchor = None;
                    self.pending_confirm = None;
                    self.anim.set_bulk_bar_visible(false, Instant::now());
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
                match self.active_tab {
                    NavTab::Logins if !self.search_query.is_empty() => {
                        self.search_query.clear();
                    }
                    NavTab::Totp if !self.totp_search_query.is_empty() => {
                        self.totp_search_query.clear();
                    }
                    NavTab::Wallets if !self.wallets_search_query.is_empty() => {
                        self.wallets_search_query.clear();
                    }
                    NavTab::Safe if !self.safe_search_query.is_empty() => {
                        self.safe_search_query.clear();
                    }
                    NavTab::Logins | NavTab::Wallets if self.is_inspector_open() => {
                        return self.update(Message::CloseInspector);
                    }
                    _ => {}
                }
                Task::none()
            }

            Message::RequestConfirm(confirm) => {
                self.pending_confirm = Some(confirm);
                self.anim.trigger_confirm_enter(Instant::now());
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
                    236.0
                } else {
                    62.0
                };
                self.save_preferences();
                Task::none()
            }

            Message::SetViewMode(mode) => {
                if self.view_mode != mode {
                    self.view_mode = mode;
                    self.anim.trigger_view_transition(Instant::now());
                    self.save_preferences();
                }
                Task::none()
            }

            Message::SelectSettingsTab(tab) => {
                if self.settings_tab != tab {
                    self.settings_tab = tab;
                    self.anim.trigger_view_transition(Instant::now());
                }
                Task::none()
            }

            Message::OpenLicenseTab => {
                let now = Instant::now();
                self.active_tab = NavTab::Settings;
                self.settings_tab = SettingsTab::ProLicense;
                self.pending_confirm = None;
                self.anim.trigger_view_transition(now);
                Task::none()
            }

            Message::CloseInspector => {
                let now = Instant::now();
                match self.active_tab {
                    NavTab::Logins => {
                        if let Some(mut ed) = self.editor.take() {
                            ed.zeroize_secrets();
                        }
                        self.pending_editor_save = None;
                        self.selected_service = None;
                        self.reveal_password = false;
                        self.backup_codes_input.zeroize();
                    }
                    NavTab::Wallets => {
                        if let Some(mut ed) = self.wallet_editor.take() {
                            ed.zeroize_secrets();
                        }
                        self.pw_vis.wallet_editor_fields.clear();
                        self.selected_wallet_id = None;
                    }
                    _ => {}
                }
                self.pending_confirm = None;
                self.anim.set_inspector_open(false, now);
                Task::none()
            }

            Message::StartSidebarResize => {
                self.resizing_sidebar = true;
                Task::none()
            }

            Message::SidebarResizeMove(x) => {
                if self.resizing_sidebar {
                    let raw_w = if self.lang.is_rtl() {
                        self.window_width - x
                    } else {
                        x
                    };
                    self.sidebar_width = raw_w.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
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

            Message::StartInspectorResize => {
                self.resizing_inspector = true;
                Task::none()
            }

            Message::InspectorResizeMove(x) => {
                if self.resizing_inspector {
                    let raw_w = if self.lang.is_rtl() {
                        x
                    } else {
                        self.window_width - x
                    };
                    self.inspector_width = raw_w.clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W);
                }
                Task::none()
            }

            Message::EndInspectorResize => {
                if self.resizing_inspector {
                    self.resizing_inspector = false;
                    self.save_preferences();
                }
                Task::none()
            }

            Message::ModifiersChanged(shift) => {
                self.shift_held = shift;
                Task::none()
            }

            Message::SetLang(lang) => {
                self.lang = lang;
                theme::set_active_lang(lang);
                self.refresh_filter_cache();
                self.save_preferences();
                Task::none()
            }

            Message::SetTheme(theme) => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.current_theme = theme;
                if theme.is_glassy() {
                    self.custom_colors.glass_mode = true;
                }
                if self.custom_colors.auto_harmonize {
                    if let Some(acc) = theme::parse_hex_color(&self.custom_colors.accent_hex) {
                        let (bg, surf, txt_hex) =
                            harmonize_palette_from_accent(acc, theme.is_light_base());
                        self.custom_colors.bg_hex = bg;
                        self.custom_colors.surface_hex = surf;
                        self.custom_colors.text_hex = txt_hex;
                    }
                }
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.sync_studio_hsv_from_target();
                self.save_preferences();
                self.sync_window_backdrop_task()
            }

            Message::SetFont(pref) => {
                self.font_pref = pref;
                theme::set_active_font_pref(pref);
                self.save_preferences();
                Task::none()
            }

            Message::SetUiDensity(density) => {
                self.ui_density = density;
                theme::set_active_density(density);
                self.save_preferences();
                Task::none()
            }

            Message::ToggleGlassMode(enabled) => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.custom_colors.glass_mode = enabled;
                self.custom_colors.backdrop_blur = enabled;
                if !enabled && self.current_theme.is_glassy() {
                    self.current_theme = AppTheme::Dark;
                }
                self.anim.toggle_switch("glass_mode", enabled, now);
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.save_preferences();
                self.sync_window_backdrop_task()
            }

            Message::GlassOpacityChanged(v) => {
                self.custom_colors.glass_opacity =
                    v.clamp(theme::GLASS_OPACITY_MIN, theme::GLASS_OPACITY_MAX);
                self.anim.schedule_config_save(Instant::now());
                Task::none()
            }

            Message::ToggleAutoHarmonize(enabled) => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.custom_colors.auto_harmonize = enabled;
                self.anim.toggle_switch("auto_harmonize", enabled, now);
                if enabled {
                    let accent = self.current_theme.tokens(&self.custom_colors).accent;
                    self.custom_colors.accent_hex = color_to_hex(accent);
                    let (bg, surf, txt_hex) =
                        harmonize_palette_from_accent(accent, self.current_theme.is_light_base());
                    self.custom_colors.bg_hex = bg;
                    self.custom_colors.surface_hex = surf;
                    self.custom_colors.text_hex = txt_hex;
                }
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.sync_studio_hsv_from_target();
                self.save_preferences();
                Task::none()
            }

            Message::ToggleGradientAccent(enabled) => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.custom_colors.gradient_enabled = enabled;
                if enabled {
                    if self.custom_colors.accent_hex.trim().is_empty() {
                        self.custom_colors.accent_hex = "#6366F1".to_string();
                    }
                    if self.custom_colors.accent_end_hex.trim().is_empty() {
                        self.custom_colors.accent_end_hex = "#06B6D4".to_string();
                    }
                } else if self.color_target == ColorStudioTarget::AccentEnd {
                    self.color_target = ColorStudioTarget::Accent;
                }
                self.anim.toggle_switch("gradient_accent", enabled, now);
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.sync_studio_hsv_from_target();
                self.save_preferences();
                Task::none()
            }

            Message::ApplyGradientPreset(start_hex, end_hex) => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.custom_colors.gradient_enabled = true;
                self.custom_colors.accent_hex = start_hex.to_string();
                self.custom_colors.accent_end_hex = end_hex.to_string();
                if self.custom_colors.auto_harmonize {
                    if let Some(c1) = theme::parse_hex_color(start_hex) {
                        let (bg, surf, txt_hex) =
                            harmonize_palette_from_accent(c1, self.current_theme.is_light_base());
                        self.custom_colors.bg_hex = bg;
                        self.custom_colors.surface_hex = surf;
                        self.custom_colors.text_hex = txt_hex;
                    }
                }
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.sync_studio_hsv_from_target();
                self.save_preferences();
                Task::none()
            }

            Message::RandomizeStudioColors => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.randomize_nonce = self.randomize_nonce.wrapping_add(1);
                let time_ns = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_nanos() as u64)
                    .unwrap_or(0);
                let seed = time_ns ^ self.randomize_nonce.wrapping_mul(0x517C_C1B7_2722_0A95);
                let (c1, c2) = random_harmonious_accent(self.current_theme.is_light_base(), seed);
                self.custom_colors.accent_hex = color_to_hex(c1);
                self.custom_colors.accent_end_hex = color_to_hex(c2);
                if self.custom_colors.auto_harmonize {
                    let (bg, surf, txt_hex) =
                        harmonize_palette_from_accent(c1, self.current_theme.is_light_base());
                    self.custom_colors.bg_hex = bg;
                    self.custom_colors.surface_hex = surf;
                    self.custom_colors.text_hex = txt_hex;
                }
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.sync_studio_hsv_from_target();
                self.save_preferences();
                Task::none()
            }

            Message::ToggleAutoFetchLogos(enabled) => {
                self.auto_fetch_logos = enabled;
                if !enabled {
                    self.pending_auto_fetch = None;
                }
                self.anim
                    .toggle_switch("auto_fetch_logos", enabled, Instant::now());
                self.save_preferences();
                Task::none()
            }

            Message::SelectColorTarget(target) => {
                self.color_target = target;
                self.sync_studio_hsv_from_target();
                Task::none()
            }

            Message::ColorStudioSvChanged(s, v) => {
                self.studio_s = s.clamp(0.0, 1.0);
                self.studio_v = v.clamp(0.0, 1.0);
                self.apply_studio_color();
                self.anim.schedule_config_save(Instant::now());
                Task::none()
            }

            Message::ColorStudioHueChanged(h) => {
                self.studio_h = h.rem_euclid(360.0);
                self.apply_studio_color();
                self.anim.schedule_config_save(Instant::now());
                Task::none()
            }

            Message::ColorStudioSatChanged(s) => {
                self.studio_s = s.clamp(0.0, 1.0);
                self.apply_studio_color();
                self.anim.schedule_config_save(Instant::now());
                Task::none()
            }

            Message::ColorStudioValChanged(v) => {
                self.studio_v = v.clamp(0.0, 1.0);
                self.apply_studio_color();
                self.anim.schedule_config_save(Instant::now());
                Task::none()
            }

            Message::ResetCustomColors => {
                let now = Instant::now();
                let prev = self.resolved_tokens();
                self.custom_colors = CustomColors {
                    glass_mode: self.current_theme.is_glassy(),
                    ..CustomColors::default()
                };
                let next = self.current_theme.tokens(&self.custom_colors);
                self.anim.morph_theme(prev, next, now);
                self.sync_studio_hsv_from_target();
                self.save_preferences();
                self.sync_window_backdrop_task()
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
                self.vault_snapshot = Some(loaded.payload);
                self.invalidate_vault_cache();
                self.refresh_audit();
                let now = Instant::now();
                self.last_activity = now;
                self.last_activity_unix = current_unix_secs();
                self.anim.trigger_view_transition(now);
                // Start on full-width responsive Card Grid; clicking an account opens Docked Inspector
                self.selected_service = None;
                self.anim.set_inspector_open(false, now);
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
                let now = Instant::now();
                self.active_tab = tab;
                self.workspace_cat_editor_open = false;
                self.cat_custom_picker_open = false;
                self.pending_confirm = None;
                self.anim.trigger_view_transition(now);
                if let Some(slot) = vault_nav_slot(tab, &self.selected_section) {
                    self.anim.slide_nav_to(slot, now);
                }
                self.anim.set_inspector_open(self.is_inspector_open(), now);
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
                self.refresh_filter_cache();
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
                let now = Instant::now();
                let tab_changed = self.active_tab != NavTab::Logins;
                self.active_tab = NavTab::Logins;
                self.selected_section = sec;
                self.refresh_filter_cache();
                self.workspace_cat_editor_open = false;
                self.cat_custom_picker_open = false;
                self.pending_confirm = None;
                if let Some(slot) = vault_nav_slot(self.active_tab, &self.selected_section) {
                    self.anim.slide_nav_to(slot, now);
                }
                self.anim.set_inspector_open(self.is_inspector_open(), now);
                if tab_changed {
                    self.anim.trigger_view_transition(now);
                }
                Task::none()
            }

            Message::SelectService(name) => {
                let now = Instant::now();
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                if self.selected_service.as_deref() != Some(name.as_str()) {
                    self.anim.trigger_inspector_switch(now);
                }
                self.selected_service = Some(name);
                self.anim.set_inspector_open(true, now);
                self.reveal_password = false;
                self.pending_confirm = None;
                self.backup_codes_input.zeroize();
                Task::none()
            }

            Message::ClickLoginRow(name) => {
                if self.shift_held {
                    self.bulk_select_mode = true;
                    return self.update(Message::BulkToggleSelect(name));
                }
                self.bulk_anchor = Some(name.clone());
                self.update(Message::SelectService(name))
            }

            Message::ToggleImportDrawer => {
                self.import_drawer_open = !self.import_drawer_open;
                if self.import_drawer_open {
                    self.anim.trigger_popover_enter(Instant::now());
                } else {
                    self.bulk_quick_add_open = false;
                    self.bulk_quick_add_content = text_editor::Content::new();
                }
                Task::none()
            }

            Message::ToggleBulkQuickAdd => {
                self.bulk_quick_add_open = !self.bulk_quick_add_open;
                if !self.bulk_quick_add_open {
                    self.bulk_quick_add_content = text_editor::Content::new();
                }
                Task::none()
            }

            Message::BulkQuickAddAction(action) => {
                self.bulk_quick_add_content.perform(action);
                Task::none()
            }

            Message::SubmitBulkQuickAdd => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let raw = Zeroizing::new(self.bulk_quick_add_content.text());
                let parsed = vault::parse_bulk_quick_add(&raw);
                if parsed.is_empty() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let default_sec = self.selected_section.prefill_section().unwrap_or("");
                let now_iso = audit::Utc::now().to_rfc3339();
                let (added, skipped) =
                    next_payload.apply_bulk_quick_add(parsed, default_sec, &now_iso);
                self.bulk_quick_add_content = text_editor::Content::new();
                self.bulk_quick_add_open = false;
                self.import_drawer_open = false;
                let msg = match self.lang {
                    Lang::En => format!("Bulk added: +{added} logins ({skipped} skipped)"),
                    Lang::Ar => format!("تمت الإضافة: +{added} حسابات (تم تخطي {skipped})"),
                };
                self.show_toast(msg, added == 0);
                if added > 0 {
                    self.persist_payload(next_payload)
                } else {
                    Task::none()
                }
            }

            Message::ToggleBulkSelectMode => {
                let now = Instant::now();
                self.bulk_select_mode = !self.bulk_select_mode;
                if !self.bulk_select_mode {
                    self.bulk_selected.clear();
                    self.bulk_anchor = None;
                    if matches!(self.pending_confirm, Some(PendingConfirm::BulkDeleteLogins)) {
                        self.pending_confirm = None;
                    }
                    self.anim.set_bulk_bar_visible(false, now);
                }
                Task::none()
            }

            Message::BulkToggleSelect(name) => {
                let now = Instant::now();
                if self.shift_held {
                    let visible = self.filtered_login_names();
                    if let (Some(anchor), Some(target_idx)) = (
                        self.bulk_anchor
                            .as_deref()
                            .and_then(|a| visible.iter().position(|n| n == a)),
                        visible.iter().position(|n| n == &name),
                    ) {
                        let (lo, hi) = if anchor <= target_idx {
                            (anchor, target_idx)
                        } else {
                            (target_idx, anchor)
                        };
                        for item in &visible[lo..=hi] {
                            self.bulk_selected.insert(item.clone());
                        }
                    } else {
                        self.bulk_selected.insert(name.clone());
                    }
                } else if !self.bulk_selected.remove(&name) {
                    self.bulk_selected.insert(name.clone());
                }
                self.bulk_anchor = Some(name);
                if matches!(self.pending_confirm, Some(PendingConfirm::BulkDeleteLogins)) {
                    self.pending_confirm = None;
                }
                self.anim
                    .set_bulk_bar_visible(!self.bulk_selected.is_empty(), now);
                Task::none()
            }

            Message::BulkSelectAll => {
                let now = Instant::now();
                for name in self.filtered_login_names() {
                    self.bulk_selected.insert(name);
                }
                self.anim
                    .set_bulk_bar_visible(!self.bulk_selected.is_empty(), now);
                Task::none()
            }

            Message::BulkClearSelection => {
                let now = Instant::now();
                self.bulk_selected.clear();
                self.bulk_anchor = None;
                self.bulk_select_mode = false;
                if matches!(self.pending_confirm, Some(PendingConfirm::BulkDeleteLogins)) {
                    self.pending_confirm = None;
                }
                self.anim.set_bulk_bar_visible(false, now);
                Task::none()
            }

            Message::BulkMoveCategory(cat) => {
                if self.vault_write_busy() || self.bulk_selected.is_empty() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let targets: Vec<String> = self.bulk_selected.iter().cloned().collect();
                let now_iso = audit::Utc::now().to_rfc3339();
                let moved = next_payload.bulk_move_category(&targets, &cat, &now_iso);
                self.bulk_selected.clear();
                self.bulk_select_mode = false;
                self.anim.set_bulk_bar_visible(false, Instant::now());
                if moved > 0 {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::BulkSetStarred(starred) => {
                if self.vault_write_busy() || self.bulk_selected.is_empty() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let targets: Vec<String> = self.bulk_selected.iter().cloned().collect();
                let now_iso = audit::Utc::now().to_rfc3339();
                let updated = next_payload.bulk_set_starred(&targets, starred, &now_iso);
                self.bulk_selected.clear();
                self.bulk_select_mode = false;
                self.anim.set_bulk_bar_visible(false, Instant::now());
                if updated > 0 {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::BulkConfirmDelete => {
                self.pending_confirm = None;
                if self.vault_write_busy() || self.bulk_selected.is_empty() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                let targets: Vec<String> = self.bulk_selected.iter().cloned().collect();
                if let Some(ref sel) = self.selected_service {
                    if self.bulk_selected.contains(sel) {
                        self.selected_service = None;
                        self.anim.set_inspector_open(false, Instant::now());
                    }
                }
                let removed = next_payload.bulk_delete_entries(&targets);
                self.bulk_selected.clear();
                self.bulk_anchor = None;
                self.bulk_select_mode = false;
                self.anim.set_bulk_bar_visible(false, Instant::now());
                if removed > 0 {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::ToggleCategoryPinned(cat) => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                next_payload.toggle_category_pinned(&cat);
                self.persist_payload(next_payload)
            }

            Message::ToggleSidebarAddCategory => {
                self.sidebar_add_cat_open = !self.sidebar_add_cat_open;
                self.cat_mgr_new_name.clear();
                if self.sidebar_add_cat_open {
                    self.editing_category = None;
                    self.anim.trigger_popover_enter(Instant::now());
                }
                Task::none()
            }

            Message::ToggleEditCategoryPopover(cat) => {
                if self
                    .editing_category
                    .as_deref()
                    .map(|c| c.eq_ignore_ascii_case(&cat))
                    .unwrap_or(false)
                {
                    self.editing_category = None;
                    self.cat_custom_picker_open = false;
                    self.cat_color_preview = None;
                    self.cat_mgr_rename_target = None;
                    self.cat_mgr_rename_input.clear();
                } else {
                    self.sidebar_add_cat_open = false;
                    self.workspace_cat_editor_open = false;
                    self.cat_custom_picker_open = false;
                    self.cat_color_preview = None;
                    self.cat_mgr_rename_target = Some(cat.clone());
                    self.cat_mgr_rename_input = cat.clone();
                    self.sync_cat_picker_hsv(&cat);
                    self.editing_category = Some(cat);
                    self.anim.trigger_popover_enter(Instant::now());
                }
                Task::none()
            }

            Message::ToggleWorkspaceCategoryEditor(cat) => {
                if self.workspace_cat_editor_open {
                    self.workspace_cat_editor_open = false;
                    self.cat_custom_picker_open = false;
                    self.cat_color_preview = None;
                    self.cat_mgr_rename_target = None;
                    self.cat_mgr_rename_input.clear();
                } else {
                    self.editing_category = None;
                    self.sidebar_add_cat_open = false;
                    self.import_drawer_open = false;
                    self.cat_custom_picker_open = false;
                    self.cat_color_preview = None;
                    self.cat_mgr_rename_target = Some(cat.clone());
                    self.cat_mgr_rename_input = cat.clone();
                    self.sync_cat_picker_hsv(&cat);
                    self.workspace_cat_editor_open = true;
                    self.anim.trigger_popover_enter(Instant::now());
                }
                Task::none()
            }

            Message::ToggleFavoritesSectionCollapsed => {
                self.favorites_section_collapsed = !self.favorites_section_collapsed;
                Task::none()
            }

            Message::ToggleCategoryCustomPicker => {
                self.cat_custom_picker_open = !self.cat_custom_picker_open;
                if self.cat_custom_picker_open {
                    if let Some(cat) = self.active_edited_category() {
                        self.sync_cat_picker_hsv(&cat);
                    }
                    self.anim.trigger_popover_enter(Instant::now());
                }
                Task::none()
            }

            Message::CategoryColorSvChanged(s, v) => {
                self.cat_picker_s = s.clamp(0.0, 1.0);
                self.cat_picker_v = v.clamp(0.0, 1.0);
                if let Some(cat) = self.active_edited_category() {
                    let hex = color_to_hex(hsv_to_rgb(
                        self.cat_picker_h,
                        self.cat_picker_s,
                        self.cat_picker_v,
                    ));
                    self.cat_color_preview = Some((cat, hex));
                }
                Task::none()
            }

            Message::CategoryColorHueChanged(h) => {
                self.cat_picker_h = h.rem_euclid(360.0);
                if let Some(cat) = self.active_edited_category() {
                    let hex = color_to_hex(hsv_to_rgb(
                        self.cat_picker_h,
                        self.cat_picker_s,
                        self.cat_picker_v,
                    ));
                    self.cat_color_preview = Some((cat, hex));
                }
                Task::none()
            }

            Message::CommitCategoryColorPreview => {
                let Some((cat, hex)) = self.cat_color_preview.clone() else {
                    return Task::none();
                };
                if self.vault_write_busy() {
                    self.pending_cat_color_commit = Some((cat, hex));
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                self.pending_cat_color_commit = None;
                if next_payload.set_category_color(&cat, &hex) {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::ResetCategoryColor(cat) => {
                self.cat_color_preview = None;
                self.pending_cat_color_commit = None;
                let tokens = self.current_theme.tokens(&self.custom_colors);
                let auto_c = theme::resolved_category_color(&cat, None, tokens.accent);
                let (h, s, v) = rgb_to_hsv(auto_c);
                self.cat_picker_h = h;
                self.cat_picker_s = s;
                self.cat_picker_v = v;
                if self.vault_write_busy() {
                    self.pending_cat_color_commit = Some((cat, String::new()));
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if next_payload.set_category_color(&cat, "") {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::SetCategoryColor(cat, hex) => {
                if let Some(c) = theme::parse_hex_color(&hex) {
                    let (h, s, v) = rgb_to_hsv(c);
                    self.cat_picker_h = h;
                    self.cat_picker_s = s;
                    self.cat_picker_v = v;
                }
                self.cat_color_preview = Some((cat.clone(), hex.clone()));
                if self.vault_write_busy() {
                    self.pending_cat_color_commit = Some((cat, hex));
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                self.pending_cat_color_commit = None;
                if next_payload.set_category_color(&cat, &hex) {
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::ToggleEntryStarred(service) => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if let Some(entry) = next_payload.vault.get_mut(&service) {
                    entry.starred = !entry.starred;
                    entry.last_modified = audit::Utc::now().to_rfc3339();
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }

            Message::OpenLoginFromAudit(name) => {
                let now = Instant::now();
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
                self.anim.slide_nav_to(0, now);
                self.anim.set_inspector_open(true, now);
                self.anim.trigger_inspector_switch(now);
                Task::none()
            }

            Message::BackToLoginsList => self.update(Message::CloseInspector),

            Message::ToggleRevealPassword => {
                self.reveal_password = !self.reveal_password;
                Task::none()
            }

            Message::CopySecret {
                label,
                value,
                copy_id,
            } => {
                if value.is_empty() {
                    return Task::none();
                }
                match clipboard::copy_sensitive(value) {
                    Ok(()) => {
                        let now = Instant::now();
                        let display_label = if label.trim().is_empty() {
                            tr(self.lang, Key::CopiedShort).to_string()
                        } else {
                            label
                        };
                        self.anim.mark_copied(
                            copy_id,
                            display_label,
                            clipboard::CLIPBOARD_CLEAR_SECS,
                            now,
                        );
                        self.show_toast(tr(self.lang, Key::ToastCopied), false);
                    }
                    Err(e) => {
                        self.anim.clear_clipboard_countdown();
                        self.show_toast(e, true);
                    }
                }
                Task::none()
            }

            Message::StartAddEntry => {
                let now = Instant::now();
                let mut ed = EditorState::new_empty();
                if let Some(sec) = self.selected_section.prefill_section() {
                    ed.section = sec.to_string();
                }
                self.pending_editor_save = None;
                self.pending_confirm = None;
                self.pw_vis.login_editor = false;
                self.editor = Some(ed);
                self.anim.set_inspector_open(true, now);
                self.anim.trigger_inspector_switch(now);
                Task::none()
            }

            Message::StartEditEntry(service) => {
                if let Some(entry) = self
                    .vault_snapshot
                    .as_ref()
                    .and_then(|v| v.vault.get(&service))
                {
                    let now = Instant::now();
                    let pw_clone = entry.password.clone();
                    self.pending_editor_save = None;
                    self.pending_confirm = None;
                    self.pw_vis.login_editor = false;
                    self.editor = Some(EditorState::from_entry(&service, entry));
                    self.sync_strength_target(&pw_clone);
                    self.anim.set_inspector_open(true, now);
                    self.anim.trigger_inspector_switch(now);
                }
                Task::none()
            }

            Message::CancelEdit => {
                let now = Instant::now();
                self.pending_editor_save = None;
                self.pending_confirm = None;
                self.pw_vis.login_editor = false;
                if let Some(mut ed) = self.editor.take() {
                    ed.zeroize_secrets();
                }
                self.anim.set_inspector_open(self.selected_service.is_some(), now);
                Task::none()
            }

            Message::EditorServiceChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.service = v.clone();
                    if ed.icon_input.trim().is_empty() {
                        ed.logo_fetch_error = None;
                        if self.auto_fetch_logos
                            && ed.icon.is_none()
                            && brand_icons::resolve_brand_index(&v, None).is_none()
                            && icon_fetch::normalize_domain_candidate(&v).is_some()
                        {
                            self.pending_auto_fetch = Some((v.trim().to_string(), Instant::now()));
                        } else {
                            self.pending_auto_fetch = None;
                        }
                    }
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
                self.sync_strength_target(&v);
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
            Message::ToggleEditorIconPicker => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.icon_picker_open = !ed.icon_picker_open;
                    if !ed.icon_picker_open {
                        ed.icon_picker_query.clear();
                    }
                }
                Task::none()
            }
            Message::EditorIconInputChanged(v) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.icon_input = v.clone();
                    ed.logo_fetch_error = None;
                    let trimmed = v.trim();
                    if trimmed.is_empty() {
                        ed.icon = None;
                        self.pending_auto_fetch = None;
                    } else if trimmed.starts_with(icon_fetch::CACHED_ICON_PREFIX)
                        || brand_icons::resolve_brand_index("", Some(trimmed)).is_some()
                    {
                        ed.icon = Some(trimmed.to_string());
                        self.pending_auto_fetch = None;
                    } else if let Some(slug) = icon_fetch::normalize_domain_candidate(trimmed) {
                        if icon_fetch::cached_logo_handle(&slug).is_some() {
                            ed.icon =
                                Some(format!("{}{slug}", icon_fetch::CACHED_ICON_PREFIX));
                            self.pending_auto_fetch = None;
                        } else {
                            ed.icon = Some(trimmed.to_string());
                            if self.auto_fetch_logos {
                                self.pending_auto_fetch =
                                    Some((trimmed.to_string(), Instant::now()));
                            } else {
                                self.pending_auto_fetch = None;
                            }
                        }
                    } else {
                        ed.icon = Some(trimmed.to_string());
                        self.pending_auto_fetch = None;
                    }
                }
                Task::none()
            }
            Message::EditorIconQueryChanged(q) => {
                if let Some(ed) = self.editor.as_mut() {
                    ed.icon_picker_query = q;
                }
                Task::none()
            }
            Message::EditorIconSelected(icon_id) => {
                if let Some(ed) = self.editor.as_mut() {
                    let cleaned = icon_id.filter(|s| !s.trim().is_empty());
                    ed.icon_input = cleaned
                        .as_deref()
                        .map(|raw| {
                            raw.strip_prefix(icon_fetch::CACHED_ICON_PREFIX)
                                .unwrap_or(raw)
                                .to_string()
                        })
                        .unwrap_or_default();
                    ed.icon = cleaned;
                    ed.icon_picker_open = false;
                    ed.icon_picker_query.clear();
                    ed.logo_fetch_error = None;
                }
                self.pending_auto_fetch = None;
                Task::none()
            }
            Message::FetchEditorLogo => {
                if !self.app_state.is_unlocked() {
                    return Task::none();
                }
                let query = match self.editor.as_mut() {
                    Some(ed) if !ed.logo_fetching => {
                        let candidate = if !ed.icon_input.trim().is_empty() {
                            ed.icon_input.trim().to_string()
                        } else {
                            ed.service.trim().to_string()
                        };
                        if candidate.is_empty() {
                            return Task::none();
                        }
                        ed.logo_fetching = true;
                        ed.logo_fetch_error = None;
                        candidate
                    }
                    _ => return Task::none(),
                };
                self.pending_auto_fetch = None;
                let session_id = self.session_id;
                let q_clone = query.clone();
                Task::perform(
                    async move { icon_fetch::fetch_and_cache_logo(q_clone).await },
                    move |result| Message::EditorLogoFetched {
                        session_id,
                        query,
                        result,
                    },
                )
            }
            Message::EditorLogoFetched {
                session_id,
                query,
                result,
            } => {
                if !self.is_active_session(session_id) {
                    return Task::none();
                }
                if let Some(ed) = self.editor.as_mut() {
                    ed.logo_fetching = false;
                    let matches_input = ed.icon_input.trim().eq_ignore_ascii_case(&query)
                        || (ed.icon_input.trim().is_empty()
                            && ed.service.trim().eq_ignore_ascii_case(&query));
                    if matches_input {
                        match result {
                            Ok(cached_id) => {
                                ed.icon_input = cached_id
                                    .strip_prefix(icon_fetch::CACHED_ICON_PREFIX)
                                    .unwrap_or(&cached_id)
                                    .to_string();
                                ed.icon = Some(cached_id);
                                ed.logo_fetch_error = None;
                            }
                            Err(err) => {
                                ed.logo_fetch_error = Some(err);
                            }
                        }
                    }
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
                    self.sync_strength_target(&pw);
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

            Message::NewCategoryInputChanged(v) => {
                self.cat_mgr_new_name = v;
                Task::none()
            }
            Message::CreateCategoryFromManager => {
                if self.vault_write_busy() {
                    return Task::none();
                }
                let name = std::mem::take(&mut self.cat_mgr_new_name);
                self.sidebar_add_cat_open = false;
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
                    let trimmed = new_name.trim().to_string();
                    if matches!(
                        &self.selected_section,
                        SectionFilter::Named(s) if s.eq_ignore_ascii_case(&old)
                    ) {
                        self.selected_section = SectionFilter::Named(trimmed.clone());
                    }
                    if self
                        .editing_category
                        .as_deref()
                        .map(|c| c.eq_ignore_ascii_case(&old))
                        .unwrap_or(false)
                    {
                        self.editing_category = Some(trimmed.clone());
                        self.cat_mgr_rename_target = Some(trimmed.clone());
                        self.cat_mgr_rename_input = trimmed.clone();
                    }
                    if self.workspace_cat_editor_open {
                        self.cat_mgr_rename_target = Some(trimmed.clone());
                        self.cat_mgr_rename_input = trimmed;
                        self.workspace_cat_editor_open = false;
                    }
                    return self.persist_payload(next_payload);
                }
                Task::none()
            }
            Message::CancelRenameCategory => {
                self.cat_mgr_rename_target = None;
                self.cat_mgr_rename_input.clear();
                self.editing_category = None;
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
                    if self
                        .editing_category
                        .as_deref()
                        .map(|c| c.eq_ignore_ascii_case(&name))
                        .unwrap_or(false)
                    {
                        self.editing_category = None;
                        self.cat_mgr_rename_target = None;
                        self.cat_mgr_rename_input.clear();
                    }
                    self.workspace_cat_editor_open = false;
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

                let notes_text = ed.notes_content.text().trim_end_matches('\n').to_string();
                let phone_combined = combine_phone_dial(&ed.phone_country, &ed.phone_digits);
                let section_trimmed = ed.section.trim().to_string();
                if !section_trimmed.is_empty() {
                    next_payload.add_category(&section_trimmed);
                }

                let mut entry = ed
                    .original_service
                    .as_deref()
                    .and_then(|old_id| next_payload.vault.get(old_id).cloned())
                    .unwrap_or_default();

                entry.name = service_name.clone();
                entry.email = email_trimmed;
                entry.username = ed.username.trim().to_string();
                entry.password = ed.password.clone();
                entry.section = section_trimmed;
                entry.totp_secret = ed.totp_secret.trim().to_string();
                entry.phone = phone_combined;
                entry.notes = notes_text;
                entry.starred = ed.starred;
                entry.icon = ed
                    .icon
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                entry.last_modified = audit::Utc::now().to_rfc3339();

                // Keep internal ID stable when editing, or allocate a unique ID for duplicate names.
                let saved_id = next_payload.upsert_login(
                    ed.original_service.as_deref(),
                    &service_name,
                    entry,
                );
                // Keep editor draft alive until VaultSaved(Ok) confirms persistence.
                self.pending_editor_save = Some(saved_id);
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
                    self.anim.set_inspector_open(false, Instant::now());
                }
                self.persist_payload(next_payload)
            }
            Message::EditEntryFromTotp(service) => {
                let now = Instant::now();
                self.active_tab = NavTab::Logins;
                self.selected_section = SectionFilter::All;
                self.selected_service = Some(service.clone());
                self.anim.slide_nav_to(0, now);
                self.update(Message::StartEditEntry(service))
            }
            Message::RemoveTotpFromEntry(service) => {
                self.pending_confirm = None;
                if self.vault_write_busy() {
                    return Task::none();
                }
                let Some(mut next_payload) = self.vault_snapshot.clone() else {
                    return Task::none();
                };
                if let Some(entry) = next_payload.vault.get_mut(&service) {
                    if !entry.totp_secret.is_empty() {
                        entry.totp_secret.zeroize();
                        entry.last_modified = audit::Utc::now().to_rfc3339();
                        return self.persist_payload(next_payload);
                    }
                }
                Task::none()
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
                self.anim.mark_copied(
                    Some(format!("bcode:{service}:{index}")),
                    format!("{service} {}", tr(self.lang, Key::BackupCodes)),
                    clipboard::CLIPBOARD_CLEAR_SECS,
                    Instant::now(),
                );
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
                        self.vault_snapshot = Some(saved_payload);
                        self.invalidate_vault_cache();
                        // Clear live preview once persisted to snapshot (unless user started another drag)
                        if let Some((ref p_cat, ref p_hex)) = self.cat_color_preview {
                            let persisted_match = self
                                .vault_snapshot
                                .as_ref()
                                .and_then(|v| v.category_color(p_cat))
                                .unwrap_or("")
                                .eq_ignore_ascii_case(p_hex);
                            if persisted_match {
                                self.cat_color_preview = None;
                            }
                        }
                        self.refresh_audit();
                        if !matches!(self.toast, Some((_, _, true, _))) {
                            self.show_toast(tr(self.lang, Key::ToastSaved), false);
                        }
                        // Flush any queued category color commit that arrived while vault_write_busy()
                        if let Some((queued_cat, queued_hex)) = self.pending_cat_color_commit.take()
                        {
                            if let Some(mut next_payload) = self.vault_snapshot.clone() {
                                if next_payload.set_category_color(&queued_cat, &queued_hex) {
                                    return self.persist_payload(next_payload);
                                }
                            }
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
                self.anim
                    .toggle_switch("restore_overwrite", v, Instant::now());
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
                        self.vault_snapshot = Some(merged_payload);
                        self.invalidate_vault_cache();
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
                self.anim
                    .toggle_switch("email_save_in_vault", v, Instant::now());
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
                self.anim
                    .toggle_switch("email_restore_overwrite", v, Instant::now());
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
                let now = Instant::now();
                if let Some(mut ed) = self.wallet_editor.take() {
                    ed.zeroize_secrets();
                }
                self.pw_vis.wallet_editor_fields.clear();
                self.pending_confirm = None;
                self.selected_wallet_id = Some(id);
                self.anim.set_inspector_open(true, now);
                self.anim.trigger_inspector_switch(now);
                Task::none()
            }

            Message::BackToWalletsList => self.update(Message::CloseInspector),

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
                let now = Instant::now();
                self.pending_confirm = None;
                self.pw_vis.wallet_editor_fields.clear();
                self.wallet_editor = Some(WalletEditorState::new_empty());
                self.anim.set_inspector_open(true, now);
                self.anim.trigger_inspector_switch(now);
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
                    let now = Instant::now();
                    self.pending_confirm = None;
                    self.pw_vis.wallet_editor_fields.clear();
                    self.wallet_editor = Some(WalletEditorState::from_wallet(w));
                    self.anim.set_inspector_open(true, now);
                    self.anim.trigger_inspector_switch(now);
                }
                Task::none()
            }

            Message::CancelWalletEdit => {
                let now = Instant::now();
                self.pending_confirm = None;
                self.pw_vis.wallet_editor_fields.clear();
                if let Some(mut ed) = self.wallet_editor.take() {
                    ed.zeroize_secrets();
                }
                self.anim
                    .set_inspector_open(self.selected_wallet_id.is_some(), now);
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
                    self.anim.set_inspector_open(false, Instant::now());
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
                        self.vault_snapshot = Some(saved_payload);
                        self.invalidate_vault_cache();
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
                        self.vault_snapshot = Some(saved_payload);
                        self.invalidate_vault_cache();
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
                self.sync_strength_target(&v);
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
                            self.vault_snapshot = Some(loaded.payload);
                            self.invalidate_vault_cache();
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
                let now = Instant::now();
                self.active_tab = NavTab::Settings;
                self.settings_tab = SettingsTab::Updates;
                self.anim.trigger_view_transition(now);
                Task::none()
            }

            Message::ToggleAutoCheckUpdates(enabled) => {
                self.auto_check_updates = enabled;
                self.anim
                    .toggle_switch("auto_updates", enabled, Instant::now());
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
        let tokens = self.resolved_tokens();
        if !self.app_state.is_unlocked() {
            return self.unlock_view(tokens);
        }

        let sidebar = self.sidebar_view(tokens);
        let topbar = self.topbar_view(tokens);
        let now = Instant::now();
        let active_copied = self.anim.copied_id(now);
        let slide_offset = self.anim.view_slide_offset(now);
        let inspector_slide = self.anim.inspector_slide_offset(now);
        let inspector_progress = self.anim.inspector_progress(now);
        let rail_w = self.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        let workspace_width = (self.window_width - rail_w - 6.0).max(400.0);

        let main_content: Element<'_, Message> = match self.active_tab {
            NavTab::Logins => {
                if let Some(ref payload) = self.vault_snapshot {
                    views::logins::logins_view(
                        payload,
                        &self.vault_cache,
                        &self.selected_section,
                        self.selected_service.as_deref(),
                        self.view_mode,
                        self.reveal_password,
                        self.pw_vis.login_editor,
                        self.editor.as_ref(),
                        &self.passgen,
                        views::logins::ImportDrawerView {
                            open: self.import_drawer_open,
                            bulk_add_open: self.bulk_quick_add_open,
                            bulk_add_content: &self.bulk_quick_add_content,
                            popover_slide: self.anim.popover_slide_offset(now),
                        },
                        views::logins::WorkspaceCategoryEditorView {
                            open: self.workspace_cat_editor_open,
                            rename_input: &self.cat_mgr_rename_input,
                            color_picker: views::logins::CategoryColorPickerView {
                                custom_open: self.cat_custom_picker_open,
                                hue: self.cat_picker_h,
                                sat: self.cat_picker_s,
                                val: self.cat_picker_v,
                                live_preview: self.cat_color_preview_ref(),
                            },
                            popover_slide: self.anim.popover_slide_offset(now),
                        },
                        views::logins::BulkSelectView {
                            active: self.bulk_select_mode,
                            selected: &self.bulk_selected,
                        },
                        self.favorites_section_collapsed,
                        &self.backup_codes_input,
                        self.pending_codes_import.as_ref(),
                        self.pending_confirm.as_ref(),
                        self.now_unix,
                        self.now_subsec,
                        self.anim.strength_displayed(),
                        active_copied,
                        slide_offset,
                        inspector_slide,
                        inspector_progress,
                        self.inspector_width.clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W),
                        self.resizing_inspector,
                        workspace_width,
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
                        self.cat_color_preview_ref(),
                        self.now_unix,
                        self.now_subsec,
                        active_copied,
                        slide_offset,
                        workspace_width,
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
                self.vault_snapshot.as_ref(),
                self.is_pro_enabled(ProFeature::HibpScanner),
                self.hibp_running,
                self.hibp_results.as_deref(),
                self.hibp_error.as_deref(),
                slide_offset,
                workspace_width,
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
                views::backups::BackupsSwitchProgress {
                    restore_overwrite: self.anim.switch_progress(
                        "restore_overwrite",
                        self.restore_overwrite,
                        now,
                    ),
                    email_save_in_vault: self.anim.switch_progress(
                        "email_save_in_vault",
                        self.email_save_in_vault,
                        now,
                    ),
                    email_restore_overwrite: self.anim.switch_progress(
                        "email_restore_overwrite",
                        self.email_restore_overwrite,
                        now,
                    ),
                },
                slide_offset,
                workspace_width,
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
                        self.view_mode,
                        &self.revealed_wallet_fields,
                        &self.pw_vis.wallet_editor_fields,
                        self.wallet_editor.as_ref(),
                        self.pending_confirm.as_ref(),
                        active_copied,
                        slide_offset,
                        inspector_slide,
                        inspector_progress,
                        self.inspector_width.clamp(INSPECTOR_MIN_W, INSPECTOR_MAX_W),
                        self.resizing_inspector,
                        workspace_width,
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
                        slide_offset,
                        workspace_width,
                        self.lang,
                        tokens,
                    )
                } else {
                    txt("").into()
                }
            }
            NavTab::Settings => views::settings::settings_view(
                self.settings_tab,
                self.lang,
                self.current_theme,
                &self.custom_colors,
                self.font_pref,
                self.ui_density,
                views::settings::ColorStudioViewData {
                    target: self.color_target,
                    hue: self.studio_h,
                    sat: self.studio_s,
                    val: self.studio_v,
                    sw_glass_mode: self.anim.switch_progress(
                        "glass_mode",
                        self.custom_colors.glass_mode,
                        now,
                    ),
                    sw_auto_harmonize: self.anim.switch_progress(
                        "auto_harmonize",
                        self.custom_colors.auto_harmonize,
                        now,
                    ),
                    sw_gradient_accent: self.anim.switch_progress(
                        "gradient_accent",
                        self.custom_colors.gradient_enabled,
                        now,
                    ),
                    sw_auto_updates: self.anim.switch_progress(
                        "auto_updates",
                        self.auto_check_updates,
                        now,
                    ),
                    auto_fetch_logos: self.auto_fetch_logos,
                    sw_auto_fetch_logos: self.anim.switch_progress(
                        "auto_fetch_logos",
                        self.auto_fetch_logos,
                        now,
                    ),
                },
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
                self.anim.strength_displayed(),
                active_copied,
                slide_offset,
                workspace_width >= 880.0,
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

        let workspace = column![topbar, hairline(tokens), main_content].height(Length::Fill);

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

        // True mirrored Arabic RTL: Sidebar on Right, List in Center, Detail on Left!
        let shell_row = if self.lang.is_rtl() {
            row![
                container(workspace).width(Length::Fill).height(Length::Fill),
                resize_handle,
                sidebar,
            ]
            .height(Length::Fill)
        } else {
            row![
                sidebar,
                resize_handle,
                container(workspace).width(Length::Fill).height(Length::Fill),
            ]
            .height(Length::Fill)
        };

        let base_shell: Element<'_, Message> = container(shell_row)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(workspace_bg_style(tokens))
            .into();

        let mut layers: Vec<Element<'_, Message>> = vec![base_shell];
        if let Some(bulk_bar) = self.floating_bulk_bar_overlay(tokens) {
            layers.push(bulk_bar);
        }
        if self.shortcuts_modal_open {
            layers.push(self.shortcuts_modal_overlay(tokens));
        }
        if let Some(toast_overlay) = self.floating_toast_overlay(tokens) {
            layers.push(toast_overlay);
        }

        if layers.len() == 1 {
            layers.pop().unwrap()
        } else {
            stack(layers)
                .width(Length::Fill)
                .height(Length::Fill)
                .into()
        }
    }

    /// Sleek floating bottom bulk-action bar sliding up with a critically damped spring.
    fn floating_bulk_bar_overlay(&self, tokens: theme::ThemeTokens) -> Option<Element<'_, Message>> {
        if self.active_tab != NavTab::Logins {
            return None;
        }
        let now = Instant::now();
        let progress = self.anim.bulk_bar_progress(now);
        let count = self.bulk_selected.len();
        if count == 0 && progress <= 0.01 {
            return None;
        }
        let shown_count = count.max(1);
        let uncat_label = tr(self.lang, Key::Uncategorized).to_string();
        let mut move_options: Vec<String> = self
            .vault_snapshot
            .as_ref()
            .map(|v| v.all_categories())
            .unwrap_or_default();
        move_options.push(uncat_label.clone());
        let uncat_for_cb = uncat_label;

        let move_picker = pick_list(move_options, None::<String>, move |picked| {
            if picked == uncat_for_cb {
                Message::BulkMoveCategory(String::new())
            } else {
                Message::BulkMoveCategory(picked)
            }
        })
        .placeholder(tr(self.lang, Key::MoveToCategory))
        .text_size(12)
        .text_shaping(text::Shaping::Advanced)
        .padding(Padding::from([6, 10]))
        .width(Length::Fixed(140.0))
        .style(pick_list_style(tokens))
        .menu_style(menu_style(tokens));

        let confirming_delete =
            matches!(self.pending_confirm, Some(PendingConfirm::BulkDeleteLogins));

        let mut bar_row = row![
            badge(
                format!("{shown_count} {}", tr(self.lang, Key::SelectedCount)),
                tokens.accent,
            ),
            move_picker,
            button(
                row![
                    icon(Icon::StarFilled, 12.0, tokens.warning),
                    t(self.lang, Key::StarSelected).size(sz(11.5)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .on_press(Message::BulkSetStarred(true))
            .padding(Padding::from([6, 10]))
            .style(secondary_btn(tokens)),
            button(
                row![
                    icon(Icon::Star, 12.0, tokens.text_muted),
                    t(self.lang, Key::UnstarSelected).size(sz(11.5)),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .on_press(Message::BulkSetStarred(false))
            .padding(Padding::from([6, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center);

        if confirming_delete {
            bar_row = bar_row
                .push(
                    button(
                        txt(format!(
                            "{} ({shown_count})",
                            tr(self.lang, Key::ConfirmDelete)
                        ))
                        .size(sz(11.5)),
                    )
                    .on_press(Message::BulkConfirmDelete)
                    .padding(Padding::from([6, 12]))
                    .style(ghost_danger_btn(tokens)),
                )
                .push(
                    button(t(self.lang, Key::Cancel).size(sz(11.5)))
                        .on_press(Message::CancelConfirm)
                        .padding(Padding::from([6, 9]))
                        .style(ghost_btn(tokens)),
                );
        } else {
            bar_row = bar_row.push(
                button(
                    row![
                        icon(Icon::Trash, 13.0, tokens.danger),
                        t(self.lang, Key::DeleteSelected).size(sz(11.5)),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::RequestConfirm(PendingConfirm::BulkDeleteLogins))
                .padding(Padding::from([6, 10]))
                .style(ghost_danger_btn(tokens)),
            );
        }

        bar_row = bar_row.push(
            button(icon(Icon::Close, 13.0, tokens.text_muted))
                .on_press(Message::BulkClearSelection)
                .padding(Padding::from([5, 7]))
                .style(ghost_btn(tokens)),
        );

        let bar = container(bar_row)
            .padding(Padding::from([10, 14]))
            .style(floating_bulk_bar_style(tokens, progress));

        Some(
            container(
                column![
                    space::vertical(),
                    container(bar).width(Length::Fill).center_x(Length::Fill),
                ]
                .height(Length::Fill),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(Padding {
                top: 0.0,
                right: 20.0,
                bottom: (22.0 * progress).max(2.0),
                left: 20.0,
            })
            .into(),
        )
    }

    /// Clean centered Keyboard Shortcuts popover modal toggled from the `?` button in Topbar.
    fn shortcuts_modal_overlay(&self, tokens: theme::ThemeTokens) -> Element<'_, Message> {
        let bold = active_ui_font_semibold();
        let items: [(&str, Key); 8] = [
            ("Ctrl+K / Ctrl+F", Key::ShortcutDescSearch),
            ("↑ / ↓", Key::ShortcutDescNav),
            ("Ctrl+C", Key::ShortcutDescCopyPw),
            ("Ctrl+Shift+C", Key::ShortcutDescCopyEmail),
            ("Ctrl+T", Key::ShortcutDescCopyTotp),
            ("Ctrl+N", Key::ShortcutDescNew),
            ("Ctrl+L", Key::ShortcutDescLock),
            ("Esc", Key::ShortcutDescEsc),
        ];

        let mut rows = column![
            row![
                icon(Icon::HelpCircle, 16.0, tokens.accent),
                t(self.lang, Key::ShortcutsModalTitle)
                    .size(sz(16.0))
                    .font(bold),
                space::horizontal(),
                button(icon(Icon::Close, 14.0, tokens.text_muted))
                    .on_press(Message::ToggleShortcutsModal)
                    .padding(Padding::from([5, 7]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            hairline(tokens),
        ]
        .spacing(8);

        for (combo, desc_key) in items {
            let r = if self.lang.is_rtl() {
                row![
                    kbd_hint(combo, tokens),
                    space::horizontal(),
                    t(self.lang, desc_key).size(sz(12.5)),
                ]
            } else {
                row![
                    t(self.lang, desc_key).size(sz(12.5)),
                    space::horizontal(),
                    kbd_hint(combo, tokens),
                ]
            }
            .spacing(12)
            .align_y(Alignment::Center);

            rows = rows.push(
                container(r)
                    .padding(Padding::from([8, 12]))
                    .width(Length::Fill)
                    .style(detail_row_style(tokens)),
            );
        }

        let card = container(rows)
            .width(Length::Fixed(460.0))
            .padding(Padding::from([20, 22]))
            .style(hero_card_style(tokens));

        mouse_area(
            container(card)
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill)
                .style(modal_backdrop_style(tokens)),
        )
        .on_press(Message::ToggleShortcutsModal)
        .into()
    }

    /// Floating bottom-right toast pill with active draining 20s clipboard countdown bar.
    fn floating_toast_overlay(&self, tokens: theme::ThemeTokens) -> Option<Element<'_, Message>> {
        let now = Instant::now();
        let countdown = self.anim.clipboard_countdown_state(now);

        let (msg_text, is_err, has_undo) = match self.toast {
            Some((ref msg, is_err, has_undo, _)) => (Some(msg.clone()), is_err, has_undo),
            None => (None, false, false),
        };

        if msg_text.is_none() && countdown.is_none() {
            return None;
        }

        let enter = self.anim.toast_progress(now);
        let accent = if is_err {
            tokens.danger
        } else {
            tokens.success
        };
        let leading_icon = if is_err {
            Icon::AlertCircle
        } else {
            Icon::Check
        };

        let mut card_col = column![].spacing(7);

        // Always surface error toasts (or non-copy status messages) on top so validation errors
        // are never masked by an active 20s clipboard countdown.
        if let Some(msg) = msg_text {
            let is_copy_msg =
                msg == tr(self.lang, Key::ToastCopied) || msg == tr(self.lang, Key::ToastCodeUsed);
            if is_err || countdown.is_none() || !is_copy_msg {
                let mut toast_row = row![
                    icon(leading_icon, 14.0, accent),
                    txt(msg).size(12).color(if is_err {
                        tokens.danger
                    } else {
                        tokens.text
                    }),
                ]
                .spacing(8)
                .align_y(Alignment::Center);

                if has_undo && countdown.is_none() && self.undo_backup_code.is_some() {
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
                card_col = card_col.push(toast_row);
            }
        }

        if let Some((label, ratio, rem_secs)) = countdown {
            let line = match self.lang {
                Lang::En => format!(
                    "{label} {} · {} {rem_secs}{}",
                    tr(self.lang, Key::CopiedShort).to_lowercase(),
                    tr(self.lang, Key::ClearsIn),
                    tr(self.lang, Key::SecondsLeft),
                ),
                Lang::Ar => format!(
                    "{} {label} · {} {rem_secs}{}",
                    tr(self.lang, Key::CopiedShort),
                    tr(self.lang, Key::ClearsIn),
                    tr(self.lang, Key::SecondsLeft),
                ),
            };
            let mut top_line = row![
                icon(Icon::Check, 14.0, tokens.success),
                txt(line).size(12).color(tokens.text),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if has_undo && self.undo_backup_code.is_some() {
                top_line = top_line.push(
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

            let bar_color = if rem_secs <= 4 {
                tokens.warning
            } else {
                tokens.success
            };

            card_col = card_col.push(top_line).push(
                progress_bar(0.0..=1.0, ratio)
                    .girth(2.5)
                    .style(progress_style(tokens, bar_color)),
            );
        }

        let bottom_offset = ((1.0 - enter) * 10.0).round() as u16;
        let toast_pill = container(card_col)
            .padding(Padding::from([10, 14]))
            .max_width(360.0)
            .style(floating_toast_style(tokens, is_err, enter));

        let bottom_row = if self.lang.is_rtl() {
            row![toast_pill, space::horizontal()].width(Length::Fill)
        } else {
            row![space::horizontal(), toast_pill].width(Length::Fill)
        };

        Some(
            container(column![space::vertical(), bottom_row].height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding {
                    top: 0.0,
                    right: 20.0,
                    bottom: (18 + bottom_offset) as f32,
                    left: 20.0,
                })
                .into(),
        )
    }

    /// Unified Full-Width Top Command Bar: Pill Search | View/Action Cluster | Lock Utility.
    fn topbar_view(&self, tokens: theme::ThemeTokens) -> Element<'_, Message> {
        let lock_secs = self.auto_lock_secs();
        let timer_text = if lock_secs == 0 {
            tr(self.lang, Key::Never).to_string()
        } else {
            let remaining = lock_secs.saturating_sub(self.last_activity.elapsed().as_secs());
            format!("{:02}:{:02}", remaining / 60, remaining % 60)
        };
        let bold = active_ui_font_semibold();

        // 1. Left/Center: Pill Search Bar (on searchable tabs) or Clean Section Title
        let pill_search = |id: &'static str,
                           val: &str,
                           on_change: fn(String) -> Message|
         -> Element<'_, Message> {
            let mut inner = row![
                icon(Icon::Search, 14.0, tokens.text_muted),
                input(tr(self.lang, Key::SearchPlaceholder), val, self.lang)
                    .id(iced::widget::Id::new(id))
                    .on_input(on_change)
                    .padding(Padding::from([6, 4]))
                    .size(sz(13.0))
                    .style(borderless_input_style(tokens))
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if !val.is_empty() {
                inner = inner.push(
                    button(icon(Icon::Close, 12.0, tokens.text_muted))
                        .on_press(on_change(String::new()))
                        .padding(Padding::from([4, 6]))
                        .style(ghost_btn(tokens)),
                );
            } else {
                inner = inner.push(kbd_hint("Ctrl+K", tokens));
            }

            container(inner)
                .padding(Padding::from([5, 14]))
                .width(Length::Fill)
                .max_width(480.0)
                .style(pill_search_container_style(tokens))
                .into()
        };

        let left_slot: Element<'_, Message> = match self.active_tab {
            NavTab::Logins => pill_search(LOGINS_SEARCH_ID, &self.search_query, Message::SearchChanged),
            NavTab::Totp => pill_search(
                TOTP_SEARCH_ID,
                &self.totp_search_query,
                Message::TotpSearchChanged,
            ),
            NavTab::Wallets => pill_search(
                WALLETS_SEARCH_ID,
                &self.wallets_search_query,
                Message::WalletsSearchChanged,
            ),
            NavTab::Safe => pill_search(
                SAFE_SEARCH_ID,
                &self.safe_search_query,
                Message::SafeSearchChanged,
            ),
            _ => t(self.lang, self.active_tab_title_key())
                .size(sz(16.0))
                .font(bold)
                .into(),
        };

        // 2. Context-aware compact action cluster (Grid/List, Select, Import, + New)
        let view_mode_toggle = || -> Element<'_, Message> {
            let is_grid = self.view_mode == ViewMode::Grid;
            let grid_btn = tooltip(
                button(icon(
                    Icon::LayoutGrid,
                    13.5,
                    if is_grid {
                        tokens.accent_text
                    } else {
                        tokens.text_muted
                    },
                ))
                .on_press(Message::SetViewMode(ViewMode::Grid))
                .padding(Padding::from([7, 9]))
                .style(segmented_tab_btn(tokens, is_grid)),
                container(t(self.lang, Key::GridView).size(11.5))
                    .padding(Padding::from([4, 9]))
                    .style(tooltip_style(tokens)),
                tooltip::Position::Bottom,
            )
            .gap(6);

            let list_btn = tooltip(
                button(icon(
                    Icon::List,
                    13.5,
                    if !is_grid {
                        tokens.accent_text
                    } else {
                        tokens.text_muted
                    },
                ))
                .on_press(Message::SetViewMode(ViewMode::List))
                .padding(Padding::from([7, 9]))
                .style(segmented_tab_btn(tokens, !is_grid)),
                container(t(self.lang, Key::ListView).size(11.5))
                    .padding(Padding::from([4, 9]))
                    .style(tooltip_style(tokens)),
                tooltip::Position::Bottom,
            )
            .gap(6);

            container(
                row![grid_btn, list_btn]
                    .spacing(3)
                    .align_y(Alignment::Center),
            )
            .padding(Padding::from([3, 3]))
            .style(segmented_bar_style(tokens))
            .into()
        };

        let mut action_cluster = row![].spacing(7).align_y(Alignment::Center);
        match self.active_tab {
            NavTab::Logins => {
                action_cluster = action_cluster
                    .push(view_mode_toggle())
                    .push(
                        button(
                            row![
                                icon(
                                    if self.bulk_select_mode {
                                        Icon::CheckSquare
                                    } else {
                                        Icon::Square
                                    },
                                    13.0,
                                    if self.bulk_select_mode {
                                        tokens.accent_text
                                    } else {
                                        tokens.text_muted
                                    },
                                ),
                                t(self.lang, Key::SelectMode).size(sz(11.5)),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::ToggleBulkSelectMode)
                        .padding(Padding::from([8, 13]))
                        .style(if self.bulk_select_mode {
                            primary_btn(tokens)
                        } else {
                            secondary_btn(tokens)
                        }),
                    )
                    .push(
                        button(
                            row![
                                icon(
                                    Icon::Upload,
                                    13.0,
                                    if self.import_drawer_open {
                                        tokens.accent_text
                                    } else {
                                        tokens.text_muted
                                    },
                                ),
                                t(self.lang, Key::Import).size(sz(12.0)),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::ToggleImportDrawer)
                        .padding(Padding::from([8, 13]))
                        .style(if self.import_drawer_open {
                            primary_btn(tokens)
                        } else {
                            secondary_btn(tokens)
                        }),
                    )
                    .push(
                        button(
                            row![
                                icon(Icon::Plus, 13.5, tokens.accent_text),
                                t(self.lang, Key::NewItem).size(sz(12.5)).font(bold),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::StartAddEntry)
                        .padding(Padding::from([8, 16]))
                        .style(primary_btn(tokens)),
                    );
            }
            NavTab::Wallets => {
                action_cluster = action_cluster.push(view_mode_toggle());
                if self.is_pro_enabled(ProFeature::Wallets) {
                    action_cluster = action_cluster.push(
                        button(
                            row![
                                icon(Icon::Plus, 13.5, tokens.accent_text),
                                t(self.lang, Key::NewItem).size(sz(12.5)).font(bold),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::StartAddWallet)
                        .padding(Padding::from([8, 16]))
                        .style(primary_btn(tokens)),
                    );
                } else {
                    action_cluster = action_cluster.push(pro_badge_btn(self.lang, tokens));
                }
            }
            NavTab::Totp => {
                let is_live = self.totp_sub_tab == TotpSubTab::Live2fa;
                let seg = container(
                    row![
                        button(t(self.lang, Key::Live2fa).size(sz(12.0)).font(bold))
                            .on_press(Message::SelectTotpSubTab(TotpSubTab::Live2fa))
                            .padding(Padding::from([7, 12]))
                            .style(segmented_tab_btn(tokens, is_live)),
                        button(t(self.lang, Key::BackupCodes).size(sz(12.0)).font(bold))
                            .on_press(Message::SelectTotpSubTab(TotpSubTab::BackupCodes))
                            .padding(Padding::from([7, 12]))
                            .style(segmented_tab_btn(tokens, !is_live)),
                    ]
                    .spacing(3),
                )
                .padding(Padding::from([3, 3]))
                .style(segmented_bar_style(tokens));

                action_cluster = action_cluster.push(seg).push(
                    button(
                        row![
                            icon(Icon::Upload, 13.0, tokens.text_muted),
                            t(self.lang, Key::ImportTxt).size(sz(12.0)),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::PickBackupCodesTxt)
                    .padding(Padding::from([8, 13]))
                    .style(secondary_btn(tokens)),
                );
            }
            NavTab::Safe => {
                if !self.is_pro_enabled(ProFeature::DigitalSafe) {
                    action_cluster = action_cluster.push(pro_badge_btn(self.lang, tokens));
                } else if self.safe_busy {
                    action_cluster = action_cluster.push(
                        button(t(self.lang, Key::Saving).size(sz(12.5)).font(bold))
                            .padding(Padding::from([8, 16]))
                            .style(primary_btn(tokens)),
                    );
                } else {
                    action_cluster = action_cluster.push(
                        button(
                            row![
                                icon(Icon::Plus, 13.5, tokens.accent_text),
                                t(self.lang, Key::AddFile).size(sz(12.5)).font(bold),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::PickSafeFileToAdd)
                        .padding(Padding::from([8, 16]))
                        .style(primary_btn(tokens)),
                    );
                }
            }
            _ => {}
        }

        // 3. Top-right utility corner (Update pill, ? shortcuts, Auto-lock timer, Lock button)
        let help_btn = tooltip(
            button(icon(Icon::HelpCircle, 15.0, tokens.text_muted))
                .on_press(Message::ToggleShortcutsModal)
                .padding(Padding::from([5, 7]))
                .style(ghost_btn(tokens)),
            container(t(self.lang, Key::ShortcutsModalTitle).size(12))
                .padding(Padding::from([5, 10]))
                .style(tooltip_style(tokens)),
            tooltip::Position::Bottom,
        )
        .gap(6);

        let timer_pill = container(
            row![
                icon(Icon::ClockOtp, 12.0, tokens.text_muted),
                txt(timer_text)
                    .size(sz(11.0))
                    .font(active_mono_font())
                    .color(tokens.text_muted),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([4, 9]))
        .style(theme::kbd_badge_style(tokens));

        let lock_btn = tooltip(
            button(
                row![
                    icon(Icon::Lock, 14.0, tokens.danger),
                    kbd_hint("Ctrl+L", tokens),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::LockVault)
            .padding(Padding::from([5, 8]))
            .style(ghost_danger_btn(tokens)),
            container(t(self.lang, Key::LockVault).size(12))
                .padding(Padding::from([5, 10]))
                .style(tooltip_style(tokens)),
            tooltip::Position::Bottom,
        )
        .gap(6);

        let update_opt: Option<Element<'_, Message>> = self.update_available.as_ref().map(|info| {
            button(
                txt(format!(
                    "{} v{}",
                    tr(self.lang, Key::UpdateAvailable),
                    info.version
                ))
                .size(sz(11.0))
                .color(tokens.accent_text),
            )
            .on_press(Message::OpenUpdatesTab)
            .padding(Padding::from([4, 10]))
            .style(primary_btn(tokens))
            .into()
        });

        let mut utility_row = row![].spacing(6).align_y(Alignment::Center);
        if let Some(u) = update_opt {
            utility_row = utility_row.push(u);
        }
        utility_row = utility_row.push(help_btn).push(timer_pill).push(lock_btn);

        let top_row = if self.lang.is_rtl() {
            row![utility_row, action_cluster, space::horizontal(), left_slot]
                .spacing(12)
                .align_y(Alignment::Center)
        } else {
            row![left_slot, space::horizontal(), action_cluster, utility_row]
                .spacing(12)
                .align_y(Alignment::Center)
        };

        container(top_row)
            .height(Length::Fixed(60.0))
            .width(Length::Fill)
            .padding(Padding::from([0, 20]))
            .center_y(Length::Fixed(60.0))
            .style(topbar_style(tokens))
            .into()
    }

    /// Redesigned Two-Section Left Sidebar:
    /// 1. VAULT (`All Logins`, `★ Favorites`, `2FA / TOTP`, `Wallets`, `Digital Safe`, `Audit`, `Backups`)
    /// 2. CATEGORIES (scrollable with `+`, favorite star sorting, custom colors, counts, inline editor)
    fn sidebar_view(&self, tokens: theme::ThemeTokens) -> Element<'_, Message> {
        let rail_width = self.sidebar_width.clamp(SIDEBAR_MIN_W, SIDEBAR_MAX_W);
        let show_labels = rail_width >= SIDEBAR_LABEL_THRESHOLD;
        let is_rtl = self.lang.is_rtl();
        let tip_pos = if is_rtl {
            tooltip::Position::Left
        } else {
            tooltip::Position::Right
        };
        let bold = active_ui_font_semibold();

        let top_header: Element<'_, Message> = if show_labels {
            let collapse_btn = tooltip(
                button(icon(Icon::Sidebar, 15.0, tokens.text_muted))
                    .on_press(Message::ToggleRail)
                    .padding(Padding::from([5, 6]))
                    .style(ghost_btn(tokens)),
                container(t(self.lang, Key::CollapseSidebar).size(11.5))
                    .padding(Padding::from([4, 9]))
                    .style(tooltip_style(tokens)),
                tip_pos,
            )
            .gap(6);

            if is_rtl {
                row![
                    collapse_btn,
                    space::horizontal(),
                    txt(tr(self.lang, Key::AppName)).size(sz(14.0)).font(bold),
                    brand_emblem(19.0, tokens.accent),
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            } else {
                row![
                    brand_emblem(19.0, tokens.accent),
                    txt(tr(self.lang, Key::AppName)).size(sz(14.0)).font(bold),
                    space::horizontal(),
                    collapse_btn,
                ]
                .spacing(8)
                .align_y(Alignment::Center)
                .into()
            }
        } else {
            // Collapsed icon-rail ALWAYS shows a clear, visible Expand Sidebar button at the top
            let expand_btn = tooltip(
                button(
                    container(icon(Icon::Sidebar, 16.0, tokens.accent))
                        .width(Length::Fill)
                        .center_x(Length::Fill),
                )
                .on_press(Message::ToggleRail)
                .width(Length::Fill)
                .padding(Padding::from([7, 6]))
                .style(secondary_btn(tokens)),
                container(t(self.lang, Key::ExpandSidebar).size(12))
                    .padding(Padding::from([5, 10]))
                    .style(tooltip_style(tokens)),
                tip_pos,
            )
            .gap(8);

            column![
                container(
                    button(brand_emblem(20.0, tokens.accent))
                        .on_press(Message::ToggleRail)
                        .padding(Padding::from([4, 6]))
                        .style(ghost_btn(tokens)),
                )
                .width(Length::Fill)
                .center_x(Length::Fill),
                expand_btn,
            ]
            .spacing(6)
            .width(Length::Fill)
            .into()
        };

        // Memoized counts for VAULT items from `DerivedVaultCache` (zero per-keystroke vault scans!)
        let all_count = self.vault_cache.all_count;
        let fav_count = self.vault_cache.fav_count;
        let totp_count = self.vault_cache.totp_count;
        let wallet_count = self.vault_cache.wallet_count;
        let safe_count = self.vault_cache.safe_count;

        let audit_badge = self.audit_report.as_ref().map(|r| format!("{}", r.score));

        struct VaultNavItem {
            icon: Icon,
            label_key: Key,
            active: bool,
            icon_tint: Option<Color>,
            count_text: Option<String>,
            msg: Message,
        }

        let vault_items = vec![
            VaultNavItem {
                icon: Icon::Key,
                label_key: Key::AllLogins,
                active: self.active_tab == NavTab::Logins
                    && self.selected_section == SectionFilter::All,
                icon_tint: None,
                count_text: Some(all_count.to_string()),
                msg: Message::SelectSection(SectionFilter::All),
            },
            VaultNavItem {
                icon: Icon::StarFilled,
                label_key: Key::FavoritesFilter,
                active: self.active_tab == NavTab::Logins
                    && self.selected_section == SectionFilter::Favorites,
                icon_tint: Some(tokens.warning),
                count_text: (fav_count > 0).then(|| fav_count.to_string()),
                msg: Message::SelectSection(SectionFilter::Favorites),
            },
            VaultNavItem {
                icon: Icon::ClockOtp,
                label_key: Key::TabTotp,
                active: self.active_tab == NavTab::Totp,
                icon_tint: None,
                count_text: (totp_count > 0).then(|| totp_count.to_string()),
                msg: Message::SelectTab(NavTab::Totp),
            },
            VaultNavItem {
                icon: Icon::Wallet,
                label_key: Key::TabWallets,
                active: self.active_tab == NavTab::Wallets,
                icon_tint: None,
                count_text: (wallet_count > 0).then(|| wallet_count.to_string()),
                msg: Message::SelectTab(NavTab::Wallets),
            },
            VaultNavItem {
                icon: Icon::SafeVault,
                label_key: Key::TabSafe,
                active: self.active_tab == NavTab::Safe,
                icon_tint: None,
                count_text: (safe_count > 0).then(|| safe_count.to_string()),
                msg: Message::SelectTab(NavTab::Safe),
            },
            VaultNavItem {
                icon: Icon::ShieldCheck,
                label_key: Key::TabAudit,
                active: self.active_tab == NavTab::Audit,
                icon_tint: None,
                count_text: audit_badge,
                msg: Message::SelectTab(NavTab::Audit),
            },
            VaultNavItem {
                icon: Icon::CloudUpload,
                label_key: Key::TabBackups,
                active: self.active_tab == NavTab::Backups,
                icon_tint: None,
                count_text: None,
                msg: Message::SelectTab(NavTab::Backups),
            },
        ];

        // Smoothly sliding vertical active-tab indicator bar (GPU Canvas) for 7 VAULT items
        const ROW_H: f32 = 34.0;
        const ROW_GAP: f32 = 3.0;
        let stride = ROW_H + ROW_GAP;
        let total_nav_h =
            vault_items.len() as f32 * ROW_H + (vault_items.len() - 1) as f32 * ROW_GAP;
        let nav_pos = self.anim.nav_position(Instant::now());
        let pill_h = 18.0;
        let pill_y = nav_pos * stride + (ROW_H - pill_h) * 0.5;
        let show_primary_pill = vault_nav_slot(self.active_tab, &self.selected_section).is_some();

        let indicator_strip = sidebar_sliding_indicator(
            pill_y,
            pill_h,
            total_nav_h,
            show_primary_pill,
            tokens,
        );

        let mut nav_buttons = column![].spacing(ROW_GAP as u32).width(Length::Fill);
        for item in vault_items {
            let ic_color = if item.active {
                item.icon_tint.unwrap_or(tokens.accent)
            } else {
                item.icon_tint
                    .map(|c| with_alpha(c, 0.78))
                    .unwrap_or(tokens.text_muted)
            };

            let btn_content: Element<'_, Message> = if show_labels {
                let count_el: Option<Element<'_, Message>> = item.count_text.map(|c| {
                    txt(c)
                        .size(sz(10.5))
                        .font(active_mono_font())
                        .color(if item.active {
                            tokens.text
                        } else {
                            tokens.text_muted
                        })
                        .into()
                });
                if is_rtl {
                    let mut r = row![].spacing(8).align_y(Alignment::Center);
                    if let Some(c) = count_el {
                        r = r.push(c);
                    }
                    r.push(space::horizontal())
                        .push(t(self.lang, item.label_key).size(sz(12.5)))
                        .push(icon(item.icon, 15.0, ic_color))
                        .into()
                } else {
                    let mut r = row![
                        icon(item.icon, 15.0, ic_color),
                        t(self.lang, item.label_key).size(sz(12.5)),
                        space::horizontal(),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center);
                    if let Some(c) = count_el {
                        r = r.push(c);
                    }
                    r.into()
                }
            } else {
                container(icon(item.icon, 16.5, ic_color))
                    .width(Length::Fill)
                    .center_x(Length::Fill)
                    .into()
            };

            let raw_btn = button(btn_content)
                .on_press(item.msg)
                .width(Length::Fill)
                .height(Length::Fixed(ROW_H))
                .padding(Padding::from([0, 9]))
                .style(nav_rail_btn(tokens, item.active));

            let nav_el: Element<'_, Message> = if show_labels {
                raw_btn.into()
            } else {
                tooltip(
                    raw_btn,
                    container(t(self.lang, item.label_key).size(12))
                        .padding(Padding::from([5, 10]))
                        .style(tooltip_style(tokens)),
                    tip_pos,
                )
                .gap(8)
                .into()
            };

            nav_buttons = nav_buttons.push(nav_el);
        }

        let nav_with_slider = if is_rtl {
            row![nav_buttons, indicator_strip].spacing(3)
        } else {
            row![indicator_strip, nav_buttons].spacing(3)
        };

        let mut vault_section = column![
            container(top_header).padding(Padding::from([3, 4])),
            Space::new().height(3),
            hairline(tokens),
        ]
        .spacing(4);

        if show_labels {
            vault_section = vault_section.push(
                container(
                    t(self.lang, Key::SidebarVaultSection)
                        .size(10.0)
                        .font(bold)
                        .color(tokens.text_muted),
                )
                .padding(Padding::from([6, 10])),
            );
        } else {
            vault_section = vault_section.push(Space::new().height(4));
        }
        vault_section = vault_section.push(nav_with_slider);

        // Section 2: CATEGORIES (scrollable, fills remaining height — zero bottom void!)
        let mut cat_list = column![].spacing(3).width(Length::Fill);
        if let Some(ref payload) = self.vault_snapshot {
            if show_labels && self.sidebar_add_cat_open {
                cat_list = cat_list.push(
                    container(
                        row![
                            input(
                                tr(self.lang, Key::NewCategoryPlaceholder),
                                &self.cat_mgr_new_name,
                                self.lang
                            )
                            .on_input(Message::NewCategoryInputChanged)
                            .on_submit(Message::CreateCategoryFromManager)
                            .padding(Padding::from([5, 8]))
                            .size(12)
                            .style(input_style(tokens))
                            .width(Length::Fill),
                            button(icon(Icon::Check, 13.0, tokens.accent_text))
                                .on_press(Message::CreateCategoryFromManager)
                                .padding(Padding::from([6, 7]))
                                .style(primary_btn(tokens)),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .padding(Padding::from([4, 4]))
                    .width(Length::Fill),
                );
            }

            if self.vault_cache.categories.is_empty() && show_labels && !self.sidebar_add_cat_open {
                cat_list = cat_list.push(
                    container(
                        t(self.lang, Key::NoCategoriesYet)
                            .size(11)
                            .color(tokens.text_muted),
                    )
                    .padding(Padding::from([6, 10])),
                );
            }

            for (cat, count, pinned) in &self.vault_cache.categories {
                let count = *count;
                let pinned = *pinned;
                let cat_c = resolved_category_color_with_preview(
                    cat,
                    payload.category_color(cat),
                    self.cat_color_preview_ref(),
                    tokens.accent,
                );
                let dot_b = if pinned {
                    tokens.warning
                } else {
                    category_dot_border(cat_c, tokens)
                };
                let is_active = self.active_tab == NavTab::Logins
                    && matches!(
                        &self.selected_section,
                        SectionFilter::Named(n) if n.eq_ignore_ascii_case(cat)
                    );
                let is_editing = self
                    .editing_category
                    .as_deref()
                    .map(|c| c.eq_ignore_ascii_case(cat))
                    .unwrap_or(false);

                let color_dot = container(Space::new())
                    .width(Length::Fixed(8.5))
                    .height(Length::Fixed(8.5))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(cat_c)),
                        border: Border {
                            color: dot_b,
                            width: if pinned { 1.5 } else { 1.0 },
                            radius: 999.0.into(),
                        },
                        ..Default::default()
                    });

                if show_labels {
                    let active_bar = container(Space::new())
                        .width(Length::Fixed(3.0))
                        .height(Length::Fixed(16.0))
                        .style(accent_bar_style(if is_active {
                            cat_c
                        } else {
                            Color::TRANSPARENT
                        }));

                    let cat_btn_inner = if is_rtl {
                        let mut r = row![
                            txt(count.to_string())
                                .size(sz(10.5))
                                .font(active_mono_font())
                                .color(if is_active { tokens.text } else { tokens.text_muted }),
                            space::horizontal(),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center);
                        if pinned {
                            r = r.push(icon(Icon::StarFilled, 11.0, tokens.warning));
                        }
                        r.push(txt(cat.clone()).size(sz(12.5)))
                            .push(color_dot)
                            .push(active_bar)
                    } else {
                        let mut r = row![active_bar, color_dot, txt(cat.clone()).size(sz(12.5))]
                            .spacing(6)
                            .align_y(Alignment::Center);
                        if pinned {
                            r = r.push(icon(Icon::StarFilled, 11.0, tokens.warning));
                        }
                        r.push(space::horizontal()).push(
                            txt(count.to_string())
                                .size(sz(10.5))
                                .font(active_mono_font())
                                .color(if is_active { tokens.text } else { tokens.text_muted }),
                        )
                    };

                    let select_btn = button(cat_btn_inner)
                        .on_press(Message::SelectSection(SectionFilter::Named(cat.clone())))
                        .width(Length::Fill)
                        .padding(Padding::from([6, 8]))
                        .style(sidebar_category_btn(tokens, cat_c, is_active));

                    let edit_btn = button(icon(
                        Icon::MoreHorizontal,
                        13.0,
                        if is_editing {
                            cat_c
                        } else {
                            tokens.text_muted
                        },
                    ))
                    .on_press(Message::ToggleEditCategoryPopover(cat.clone()))
                    .padding(Padding::from([5, 5]))
                    .style(ghost_btn(tokens));

                    let cat_row = if is_rtl {
                        row![edit_btn, select_btn]
                            .spacing(2)
                            .align_y(Alignment::Center)
                    } else {
                        row![select_btn, edit_btn]
                            .spacing(2)
                            .align_y(Alignment::Center)
                    };
                    cat_list = cat_list.push(cat_row);

                    // Inline Category Editor Popover: ★ Star/Unstar | 12 Swatches + Custom Hex | Rename | Delete (2-step)
                    if is_editing {
                        cat_list = cat_list.push(self.sidebar_category_editor_popover(
                            cat,
                            pinned,
                            cat_c,
                            tokens,
                        ));
                    }
                } else {
                    let rail_marker: Element<'_, Message> = if pinned {
                        row![color_dot, icon(Icon::StarFilled, 9.5, tokens.warning)]
                            .spacing(3)
                            .align_y(Alignment::Center)
                            .into()
                    } else {
                        color_dot.into()
                    };
                    let dot_btn = button(
                        container(rail_marker)
                            .width(Length::Fill)
                            .center_x(Length::Fill),
                    )
                    .on_press(Message::SelectSection(SectionFilter::Named(cat.clone())))
                    .width(Length::Fill)
                    .padding(Padding::from([7, 4]))
                    .style(sidebar_category_btn(tokens, cat_c, is_active));

                    let tip_label = if pinned {
                        format!("★ {cat} ({count})")
                    } else {
                        format!("{cat} ({count})")
                    };
                    cat_list = cat_list.push(
                        tooltip(
                            dot_btn,
                            container(txt(tip_label).size(12))
                                .padding(Padding::from([5, 10]))
                                .style(tooltip_style(tokens)),
                            tip_pos,
                        )
                        .gap(8),
                    );
                }
            }

            // Uncategorized filter row when present (from memoized cache)
            let uncat_count = self.vault_cache.uncat_count;
            if uncat_count > 0 && show_labels {
                let uncat_active = self.active_tab == NavTab::Logins
                    && self.selected_section == SectionFilter::Uncategorized;
                let uncat_inner = if is_rtl {
                    row![
                        txt(uncat_count.to_string())
                            .size(sz(10.5))
                            .font(active_mono_font())
                            .color(tokens.text_muted),
                        space::horizontal(),
                        t(self.lang, Key::Uncategorized)
                            .size(sz(12.0))
                            .color(tokens.text_muted),
                        icon(Icon::Folder, 12.0, tokens.text_muted),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center)
                } else {
                    row![
                        icon(Icon::Folder, 12.0, tokens.text_muted),
                        t(self.lang, Key::Uncategorized)
                            .size(sz(12.0))
                            .color(tokens.text_muted),
                        space::horizontal(),
                        txt(uncat_count.to_string())
                            .size(sz(10.5))
                            .color(tokens.text_muted),
                    ]
                    .spacing(7)
                    .align_y(Alignment::Center)
                };
                cat_list = cat_list.push(
                    button(uncat_inner)
                        .on_press(Message::SelectSection(SectionFilter::Uncategorized))
                        .width(Length::Fill)
                        .padding(Padding::from([6, 10]))
                        .style(sidebar_category_btn(tokens, tokens.text_muted, uncat_active)),
                );
            }
        }

        let categories_header: Element<'_, Message> = if show_labels {
            let add_cat_btn = button(icon(
                if self.sidebar_add_cat_open {
                    Icon::Close
                } else {
                    Icon::Plus
                },
                13.0,
                tokens.text_muted,
            ))
            .on_press(Message::ToggleSidebarAddCategory)
            .padding(Padding::from([3, 5]))
            .style(ghost_btn(tokens));

            container(
                if is_rtl {
                    row![
                        add_cat_btn,
                        space::horizontal(),
                        t(self.lang, Key::SidebarCategoriesSection)
                            .size(10.0)
                            .font(bold)
                            .color(tokens.text_muted),
                    ]
                } else {
                    row![
                        t(self.lang, Key::SidebarCategoriesSection)
                            .size(10.0)
                            .font(bold)
                            .color(tokens.text_muted),
                        space::horizontal(),
                        add_cat_btn,
                    ]
                }
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .into()
        } else {
            Space::new().height(4).into()
        };

        let categories_section = column![
            hairline(tokens),
            categories_header,
            scrollable(container(cat_list).padding(Padding::from([2, 2])))
                .height(Length::Fill)
                .width(Length::Fill),
        ]
        .spacing(2)
        .height(Length::Fill);

        // Footer: Settings button cleanly anchored at the bottom
        let settings_active = self.active_tab == NavTab::Settings;
        let settings_ic_color = if settings_active {
            tokens.accent
        } else {
            tokens.text_muted
        };
        let settings_bar = container(Space::new())
            .width(Length::Fixed(3.0))
            .height(Length::Fixed(18.0))
            .style(accent_bar_style(if settings_active {
                tokens.accent
            } else {
                Color::TRANSPARENT
            }));
        let settings_raw = button(if show_labels {
            if is_rtl {
                Element::from(
                    row![
                        space::horizontal(),
                        t(self.lang, Key::TabSettings).size(sz(12.5)),
                        icon(Icon::Sliders, 15.0, settings_ic_color),
                        settings_bar,
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
            } else {
                Element::from(
                    row![
                        settings_bar,
                        icon(Icon::Sliders, 15.0, settings_ic_color),
                        t(self.lang, Key::TabSettings).size(sz(12.5)),
                    ]
                    .spacing(9)
                    .align_y(Alignment::Center),
                )
            }
        } else {
            Element::from(
                container(icon(Icon::Sliders, 16.0, settings_ic_color))
                    .width(Length::Fill)
                    .center_x(Length::Fill),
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
                tip_pos,
            )
            .gap(8)
            .into()
        };

        let footer = column![hairline(tokens), Space::new().height(3), settings_btn].spacing(3);

        container(
            column![vault_section, Space::new().height(6), categories_section, footer]
                .height(Length::Fill),
        )
        .width(Length::Fixed(rail_width))
        .height(Length::Fill)
        .padding(Padding::from([10, 8]))
        .style(rail_style(tokens))
        .into()
    }

    /// Inline sidebar category popover/editor: Star/Unstar, 16 Instant Swatches + Expandable GPU
    /// Custom Color Picker + Auto Color Reset, Rename, and 2-step Delete.
    fn sidebar_category_editor_popover<'a>(
        &'a self,
        cat: &str,
        pinned: bool,
        active_color: Color,
        tokens: theme::ThemeTokens,
    ) -> Element<'a, Message> {
        let cat_owned = cat.to_string();
        let is_confirming_del = matches!(
            &self.pending_confirm,
            Some(PendingConfirm::DeleteCategory(c)) if c.eq_ignore_ascii_case(cat)
        );

        let star_btn = button(
            row![
                icon(
                    if pinned {
                        Icon::StarFilled
                    } else {
                        Icon::Star
                    },
                    12.5,
                    if pinned {
                        tokens.warning
                    } else {
                        tokens.text_muted
                    },
                ),
                t(
                    self.lang,
                    if pinned {
                        Key::UnstarCategory
                    } else {
                        Key::StarCategory
                    },
                )
                .size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleCategoryPinned(cat_owned.clone()))
        .padding(Padding::from([5, 8]))
        .style(secondary_btn(tokens));

        let now = Instant::now();
        let picker_view = views::logins::CategoryColorPickerView {
            custom_open: self.cat_custom_picker_open,
            hue: self.cat_picker_h,
            sat: self.cat_picker_s,
            val: self.cat_picker_v,
            live_preview: self.cat_color_preview_ref(),
        };
        let color_block = views::logins::category_color_picker_block(
            cat,
            active_color,
            &picker_view,
            true,
            self.anim.copied_id(now),
            self.lang,
            tokens,
        );

        // Inline Rename
        let rename_row = row![
            input(
                tr(self.lang, Key::RenameCategory),
                &self.cat_mgr_rename_input,
                self.lang
            )
            .on_input(Message::CategoryRenameInputChanged)
            .on_submit(Message::CommitRenameCategory)
            .size(11.5)
            .padding(Padding::from([5, 7]))
            .style(input_style(tokens))
            .width(Length::Fill),
            button(t(self.lang, Key::Save).size(10.5))
                .on_press(Message::CommitRenameCategory)
                .padding(Padding::from([5, 8]))
                .style(primary_btn(tokens)),
        ]
        .spacing(4)
        .align_y(Alignment::Center);

        // 2-step Delete confirmation
        let delete_row: Element<'a, Message> = if is_confirming_del {
            row![
                button(t(self.lang, Key::ConfirmDelete).size(10.5))
                    .on_press(Message::DeleteCategory(cat_owned.clone()))
                    .padding(Padding::from([5, 8]))
                    .style(ghost_danger_btn(tokens)),
                space::horizontal(),
                button(t(self.lang, Key::Cancel).size(10.5))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([5, 8]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(4)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                button(
                    row![
                        icon(Icon::Trash, 12.0, tokens.danger),
                        t(self.lang, Key::DeleteSelected).size(11),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::RequestConfirm(PendingConfirm::DeleteCategory(
                    cat_owned.clone(),
                )))
                .padding(Padding::from([5, 8]))
                .style(ghost_danger_btn(tokens)),
                space::horizontal(),
            ]
            .into()
        };

        let pop_slide = self.anim.popover_slide_offset(now);
        container(
            column![
                row![
                    star_btn,
                    space::horizontal(),
                    button(icon(Icon::Close, 12.0, tokens.text_muted))
                        .on_press(Message::ToggleEditCategoryPopover(cat_owned))
                        .padding(Padding::from([3, 5]))
                        .style(ghost_btn(tokens)),
                ]
                .align_y(Alignment::Center),
                color_block,
                hairline(tokens),
                rename_row,
                delete_row,
            ]
            .spacing(7),
        )
        .padding(Padding {
            top: 8.0 + pop_slide,
            right: 8.0,
            bottom: 8.0,
            left: 8.0,
        })
        .width(Length::Fill)
        .style(popover_card_style(tokens))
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

        let bold = active_ui_font_semibold();
        let is_rtl = self.lang.is_rtl();

        let submit_icon = icon(
            if is_create { Icon::ShieldCheck } else { Icon::Lock },
            15.0,
            tokens.accent_text,
        );
        let submit_label = t(self.lang, action_key).size(14.5).font(bold);
        let submit_content = if is_rtl {
            row![submit_label, submit_icon]
        } else {
            row![submit_icon, submit_label]
        }
        .spacing(8)
        .align_y(Alignment::Center);

        let submit_inner = container(submit_content)
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill);

        let submit_btn = if self.unlock_busy {
            button(submit_inner)
                .width(Length::Fill)
                .height(Length::Fixed(48.0))
                .padding(Padding::from([0, 16]))
                .style(primary_btn(tokens))
        } else {
            button(submit_inner)
                .on_press(Message::SubmitUnlockOrCreate)
                .width(Length::Fill)
                .height(Length::Fixed(48.0))
                .padding(Padding::from([0, 16]))
                .style(primary_btn(tokens))
        };

        let lang_toggle = container(
            row![
                button(txt("EN").size(11).font(bold))
                    .on_press(Message::SetLang(Lang::En))
                    .padding(Padding::from([5, 10]))
                    .style(segmented_tab_btn(tokens, self.lang == Lang::En)),
                button(txt("عربي").size(11).font(bold))
                    .on_press(Message::SetLang(Lang::Ar))
                    .padding(Padding::from([5, 10]))
                    .style(segmented_tab_btn(tokens, self.lang == Lang::Ar)),
            ]
            .spacing(2)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([3, 3]))
        .style(segmented_bar_style(tokens));

        let top_bar: Element<'_, Message> = if is_rtl {
            row![lang_toggle, space::horizontal()]
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .into()
        } else {
            row![space::horizontal(), lang_toggle]
                .width(Length::Fill)
                .align_y(Alignment::Center)
                .into()
        };

        let emblem_badge = container(brand_emblem(22.0, tokens.text))
            .width(Length::Fixed(48.0))
            .height(Length::Fixed(48.0))
            .center_x(Length::Fixed(48.0))
            .center_y(Length::Fixed(48.0))
            .style(empty_state_badge_style(tokens));

        // Leave `txt` as natural shrink width inside a full-width centered container so
        // both English (LTR) and Arabic (RTL) subtitles center cleanly without cosmic-text drift.
        let subtitle_block = container(
            txt(tr(self.lang, Key::UnlockHeroSubtitle))
                .size(12.5)
                .color(tokens.text_muted),
        )
        .width(Length::Fill)
        .center_x(Length::Fill);

        let hero_header = column![
            top_bar,
            column![
                emblem_badge,
                Space::new().height(2),
                txt(tr(self.lang, Key::AppName))
                    .size(26)
                    .font(bold)
                    .color(tokens.text),
                diamond_divider(tokens),
                subtitle_block,
            ]
            .spacing(8)
            .align_x(Alignment::Center)
            .width(Length::Fill),
        ]
        .spacing(10)
        .width(Length::Fill);

        let open_vault_btn = button(
            container(t(self.lang, Key::OpenVault).size(13).font(bold))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .on_press(Message::ToggleCreateMode(false))
        .width(Length::Fill)
        .height(Length::Fixed(40.0))
        .padding(Padding::from([0, 12]))
        .style(segmented_tab_btn(tokens, !is_create));

        let new_vault_btn = button(
            container(t(self.lang, Key::NewVault).size(13).font(bold))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
        )
        .on_press(Message::ToggleCreateMode(true))
        .width(Length::Fill)
        .height(Length::Fixed(40.0))
        .padding(Padding::from([0, 12]))
        .style(segmented_tab_btn(tokens, is_create));

        let mode_switcher = container(
            if is_rtl {
                row![new_vault_btn, open_vault_btn]
            } else {
                row![open_vault_btn, new_vault_btn]
            }
            .spacing(4)
            .width(Length::Fill),
        )
        .padding(Padding::from([4, 4]))
        .width(Length::Fill)
        .style(segmented_bar_style(tokens));

        let vault_path_input = input("/path/to/vault.enc", &self.vault_path_input, self.lang)
            .on_input(Message::VaultPathChanged)
            .size(14.0)
            .padding(Padding::from([14, 14]))
            .style(input_style(tokens))
            .width(Length::Fill);
        let browse_btn = button(
            container(t(self.lang, Key::Browse).size(12.5).font(bold))
                .height(Length::Fill)
                .center_y(Length::Fill),
        )
        .on_press(if is_create {
            Message::BrowseNewVaultFile
        } else {
            Message::BrowseVaultFile
        })
        .height(Length::Fixed(48.0))
        .padding(Padding::from([0, 16]))
        .style(secondary_btn(tokens));
        let vault_path_row = if is_rtl {
            row![browse_btn, vault_path_input]
        } else {
            row![vault_path_input, browse_btn]
        }
        .spacing(8)
        .width(Length::Fill)
        .align_y(Alignment::Center);

        let master_pw_input = input(
            tr(self.lang, Key::MasterPassword),
            &self.master_password,
            self.lang,
        )
        .on_input(Message::MasterPasswordChanged)
        .on_submit(Message::SubmitUnlockOrCreate)
        .secure(!self.pw_vis.unlock_master)
        .size(14.0)
        .padding(Padding::from([14, 14]))
        .style(input_style(tokens))
        .width(Length::Fill);
        let master_eye_btn = button(
            container(icon(
                if self.pw_vis.unlock_master {
                    Icon::EyeOff
                } else {
                    Icon::Eye
                },
                15.0,
                tokens.text_muted,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .center_x(Length::Fill)
            .center_y(Length::Fill),
        )
        .on_press(Message::TogglePasswordVisibility(
            PasswordField::UnlockMaster,
        ))
        .width(Length::Fixed(48.0))
        .height(Length::Fixed(48.0))
        .padding(0)
        .style(secondary_btn(tokens));
        let master_pw_row = if is_rtl {
            row![master_eye_btn, master_pw_input]
        } else {
            row![master_pw_input, master_eye_btn]
        }
        .spacing(8)
        .width(Length::Fill)
        .align_y(Alignment::Center);

        let mut card = column![
            hero_header,
            Space::new().height(4),
            mode_switcher,
            Space::new().height(2),
            txt_block(tr(self.lang, Key::VaultPath), self.lang)
                .size(12.0)
                .font(bold)
                .color(tokens.text_muted),
            vault_path_row,
            txt_block(tr(self.lang, Key::MasterPassword), self.lang)
                .size(12.0)
                .font(bold)
                .color(tokens.text_muted),
            master_pw_row,
        ]
        .spacing(10)
        .width(Length::Fill)
        .align_x(self.lang.col_align());

        if is_create {
            if !self.master_password.is_empty() {
                let s = passgen::evaluate_strength(&self.master_password);
                let (s_color, s_ratio) = views::logins::strength_visual(s.tier, tokens);
                let s_bar = progress_bar(0.0..=1.0, s_ratio)
                    .girth(3.5)
                    .style(progress_style(tokens, s_color));
                let s_txt = txt(format!(
                    "{} · {:.0}b",
                    views::logins::strength_tier_label(s.tier, self.lang),
                    s.entropy_bits
                ))
                .size(11.5)
                .color(s_color);
                card = card.push(
                    if is_rtl {
                        row![s_txt, s_bar]
                    } else {
                        row![s_bar, s_txt]
                    }
                    .spacing(8)
                    .width(Length::Fill)
                    .align_y(Alignment::Center),
                );
            }

            let confirm_input = input(
                tr(self.lang, Key::ConfirmPassword),
                &self.confirm_password,
                self.lang,
            )
            .on_input(Message::ConfirmPasswordChanged)
            .on_submit(Message::SubmitUnlockOrCreate)
            .secure(!self.pw_vis.unlock_confirm)
            .size(14.0)
            .padding(Padding::from([14, 14]))
            .style(input_style(tokens))
            .width(Length::Fill);
            let confirm_eye_btn = button(
                container(icon(
                    if self.pw_vis.unlock_confirm {
                        Icon::EyeOff
                    } else {
                        Icon::Eye
                    },
                    15.0,
                    tokens.text_muted,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .center_x(Length::Fill)
                .center_y(Length::Fill),
            )
            .on_press(Message::TogglePasswordVisibility(
                PasswordField::UnlockConfirm,
            ))
            .width(Length::Fixed(48.0))
            .height(Length::Fixed(48.0))
            .padding(0)
            .style(secondary_btn(tokens));
            let confirm_row = if is_rtl {
                row![confirm_eye_btn, confirm_input]
            } else {
                row![confirm_input, confirm_eye_btn]
            }
            .spacing(8)
            .width(Length::Fill)
            .align_y(Alignment::Center);

            card = card
                .push(
                    txt_block(tr(self.lang, Key::ConfirmPassword), self.lang)
                        .size(12.0)
                        .font(bold)
                        .color(tokens.text_muted),
                )
                .push(confirm_row);
            if !self.confirm_password.is_empty() && self.master_password != self.confirm_password {
                card = card.push(
                    txt_block(tr(self.lang, Key::ErrPasswordMismatch), self.lang)
                        .size(11.5)
                        .color(tokens.danger),
                );
            }
        }

        if let Some(ref err) = self.unlock_error {
            let err_icon = icon(Icon::AlertCircle, 14.0, tokens.danger);
            let err_txt = txt_block(err, self.lang).size(12).color(tokens.danger);
            card = card.push(
                container(
                    if is_rtl {
                        row![err_txt, err_icon]
                    } else {
                        row![err_icon, err_txt]
                    }
                    .spacing(8)
                    .width(Length::Fill)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([10, 14]))
                .width(Length::Fill)
                .style(banner_style(tokens, tokens.danger)),
            );
        }

        card = card.push(Space::new().height(6)).push(submit_btn);

        let base_bg = container(Space::new())
            .width(Length::Fill)
            .height(Length::Fill)
            .style(workspace_bg_style(tokens));

        let foreground = container(
            container(card)
                .width(Length::Fixed(484.0))
                .padding(Padding::from([30, 34]))
                .style(hero_card_style(tokens)),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill);

        stack(vec![
            base_bg.into(),
            architectural_backdrop(tokens),
            foreground.into(),
        ])
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
    }
}

fn vault_nav_slot(tab: NavTab, section: &SectionFilter) -> Option<usize> {
    match (tab, section) {
        (NavTab::Logins, SectionFilter::All) => Some(0),
        (NavTab::Logins, SectionFilter::Favorites) => Some(1),
        (NavTab::Totp, _) => Some(2),
        (NavTab::Wallets, _) => Some(3),
        (NavTab::Safe, _) => Some(4),
        (NavTab::Audit, _) => Some(5),
        (NavTab::Backups, _) => Some(6),
        _ => None,
    }
}

pub fn is_inspector_open_for(
    tab: NavTab,
    has_selected_service: bool,
    has_login_editor: bool,
    has_selected_wallet: bool,
    has_wallet_editor: bool,
) -> bool {
    match tab {
        NavTab::Logins => has_selected_service || has_login_editor,
        NavTab::Wallets => has_selected_wallet || has_wallet_editor,
        _ => false,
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

fn current_unix_secs_f64() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs_f64()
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

        // Background async completions, animation ticks, and window resizes MUST NOT reset idle timer
        assert!(!Message::Tick.is_user_activity());
        assert!(!Message::AnimTick.is_user_activity());
        assert!(!Message::WindowResized(1280.0).is_user_activity());
        assert!(!Message::FlushConfigSave.is_user_activity());
        assert!(!Message::BackdropApplied.is_user_activity());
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
    fn duplicate_display_names_save_independently_with_stable_ids() {
        let mut payload = VaultPayload::default();

        let mut chess_main = VaultEntry::default();
        chess_main.section = "Chess".to_string();
        chess_main.icon = Some("chess".to_string());
        chess_main.email = "chess@example.com".to_string();
        let id1 = payload.upsert_login(None, "Main", chess_main);

        let mut discord_main = VaultEntry::default();
        discord_main.section = "Discords".to_string();
        discord_main.icon = Some("discord".to_string());
        discord_main.email = "discord@example.com".to_string();
        let id2 = payload.upsert_login(None, "Main", discord_main);

        assert_ne!(id1, id2);
        assert_eq!(payload.vault.len(), 2);
        assert_eq!(payload.login_display_name(&id1), "Main");
        assert_eq!(payload.login_display_name(&id2), "Main");

        // DerivedVaultCache resolves each account's own icon independently by internal ID
        let mut cache = DerivedVaultCache::default();
        cache.sync_filter(1, Some(&payload), "", &SectionFilter::All, Lang::En);
        assert_eq!(cache.filtered_keys.len(), 2);
        let chess_idx = brand_icons::resolve_brand_index("Main", Some("chess"));
        let discord_idx = brand_icons::resolve_brand_index("Main", Some("discord"));
        assert_ne!(chess_idx, discord_idx);
        assert_eq!(cache.resolved_brands.get(&id1).copied().flatten(), chess_idx);
        assert_eq!(cache.resolved_brands.get(&id2).copied().flatten(), discord_idx);

        // Editing id2 keeps its internal ID stable even when renamed to another duplicate
        let mut ed = EditorState::from_entry(&id2, &payload.vault[&id2]);
        assert_eq!(ed.service, "Main");
        assert_eq!(ed.icon_input, "discord");
        ed.email = "updated@example.com".to_string();
        let mut updated = payload.vault[&id2].clone();
        updated.email = ed.email.clone();
        let id2_after = payload.upsert_login(ed.original_service.as_deref(), &ed.service, updated);
        assert_eq!(id2_after, id2);
        assert_eq!(payload.vault.len(), 2);
        assert_eq!(payload.vault[&id1].email, "chess@example.com");
        assert_eq!(payload.vault[&id2].email, "updated@example.com");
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

    #[test]
    fn split_pane_breakpoint_and_keyboard_navigation_stepper() {
        assert!(!is_split_pane_width(900.0));
        assert!(!is_split_pane_width(1049.5));
        assert!(is_split_pane_width(1050.0));
        assert!(is_split_pane_width(1920.0));

        assert_eq!(step_selection_index(None, 0, 1), None);
        assert_eq!(step_selection_index(None, 4, 1), Some(0));
        assert_eq!(step_selection_index(None, 4, -1), Some(3));
        assert_eq!(step_selection_index(Some(0), 4, -1), Some(0));
        assert_eq!(step_selection_index(Some(0), 4, 1), Some(1));
        assert_eq!(step_selection_index(Some(3), 4, 1), Some(3));
    }

    #[test]
    fn inspector_open_close_state_and_responsive_grid_columns() {
        // Closed initially when nothing is selected and no editor is open
        assert!(!is_inspector_open_for(NavTab::Logins, false, false, false, false));
        // Opens when selecting an account OR opening the editor
        assert!(is_inspector_open_for(NavTab::Logins, true, false, false, false));
        assert!(is_inspector_open_for(NavTab::Logins, false, true, false, false));
        // Wallets inspector tracks wallet selection/editor independently
        assert!(!is_inspector_open_for(NavTab::Wallets, true, true, false, false));
        assert!(is_inspector_open_for(NavTab::Wallets, false, false, true, false));
        assert!(is_inspector_open_for(NavTab::Wallets, false, false, false, true));
        // Non-inspector tabs never open the inspector
        assert!(!is_inspector_open_for(NavTab::Audit, true, true, true, true));
        assert!(!is_inspector_open_for(NavTab::Settings, true, true, true, true));

        // Responsive card grid columns scale cleanly across window widths
        assert_eq!(views::logins::grid_columns_for_width(400.0), 1);
        assert_eq!(views::logins::grid_columns_for_width(600.0), 2);
        assert_eq!(views::logins::grid_columns_for_width(820.0), 3);
        assert_eq!(views::logins::grid_columns_for_width(1200.0), 4);

        // Sidebar VAULT nav slots map cleanly (0..=6) and clear when a named category is active
        assert_eq!(vault_nav_slot(NavTab::Logins, &SectionFilter::All), Some(0));
        assert_eq!(vault_nav_slot(NavTab::Logins, &SectionFilter::Favorites), Some(1));
        assert_eq!(vault_nav_slot(NavTab::Totp, &SectionFilter::All), Some(2));
        assert_eq!(vault_nav_slot(NavTab::Wallets, &SectionFilter::All), Some(3));
        assert_eq!(vault_nav_slot(NavTab::Safe, &SectionFilter::All), Some(4));
        assert_eq!(vault_nav_slot(NavTab::Audit, &SectionFilter::All), Some(5));
        assert_eq!(vault_nav_slot(NavTab::Backups, &SectionFilter::All), Some(6));
        assert_eq!(
            vault_nav_slot(NavTab::Logins, &SectionFilter::Named("Work".into())),
            None
        );
        assert_eq!(vault_nav_slot(NavTab::Settings, &SectionFilter::All), None);

        // Category color resolution prefers saved hex and falls back deterministically
        let fallback = theme::rgb(100, 100, 100);
        let red = theme::resolved_category_color("Work", Some("#EF4444"), fallback);
        assert_eq!(red, theme::parse_hex_color("#EF4444").unwrap());
        let auto1 = theme::resolved_category_color("Finance", None, fallback);
        let auto2 = theme::resolved_category_color("finance", None, fallback);
        assert_eq!(auto1, auto2);
        assert_ne!(auto1, fallback);
    }

    #[test]
    fn cross_category_favorites_split_sorts_both_sections_naturally() {
        let mut vault_map: HashMap<String, VaultEntry> = HashMap::new();
        let make = |sec: &str, starred: bool| {
            let mut e = VaultEntry::default();
            e.section = sec.to_string();
            e.starred = starred;
            e
        };
        vault_map.insert("Zebra".into(), make("Work", true));
        vault_map.insert("1Password".into(), make("Personal", true));
        vault_map.insert("alpha".into(), make("Chess", true));
        vault_map.insert("10Mail".into(), make("Work", false));
        vault_map.insert("2Bank".into(), make("Finance", false));
        vault_map.insert("Discord".into(), make("Social", false));
        vault_map.insert("bitbucket".into(), make("Work", false));

        let all_refs: Vec<(&String, &VaultEntry)> = vault_map.iter().collect();
        let (favs, others) = views::logins::split_favorite_entries(all_refs);

        let fav_names: Vec<&str> = favs.iter().map(|(k, _)| k.as_str()).collect();
        let other_names: Vec<&str> = others.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(fav_names, vec!["1Password", "alpha", "Zebra"]);
        assert_eq!(other_names, vec!["2Bank", "10Mail", "bitbucket", "Discord"]);
    }

    #[test]
    fn derived_vault_cache_memoizes_and_invalidates_only_on_relevant_changes() {
        let mut payload = VaultPayload::default();
        let mut gh = VaultEntry::default();
        gh.section = "Dev".into();
        gh.starred = true;
        payload.vault.insert("GitHub".into(), gh);

        let mut guns = VaultEntry::default();
        guns.section = "Social".into();
        payload.vault.insert("Guns.lol".into(), guns);

        let mut cache = DerivedVaultCache::default();
        cache.sync_filter(1, Some(&payload), "", &SectionFilter::All, Lang::En);
        assert_eq!(cache.all_count, 2);
        assert_eq!(cache.fav_count, 1);
        assert_eq!(cache.filtered_keys, vec!["GitHub", "Guns.lol"]);
        assert_eq!(cache.favorite_keys, vec!["GitHub"]);
        assert!(cache.resolved_brands.get("GitHub").copied().flatten().is_some());
        assert_eq!(cache.resolved_brands.get("Guns.lol").copied().flatten(), None);

        // Same rev/query/section/lang is an O(1) no-op even if payload is mutated without bumping rev
        cache.sync_filter(1, Some(&payload), "", &SectionFilter::All, Lang::En);
        assert_eq!(cache.filtered_keys.len(), 2);

        // Changing query updates filtered_keys without recomputing vault stats
        cache.sync_filter(1, Some(&payload), "guns", &SectionFilter::All, Lang::En);
        assert_eq!(cache.filtered_keys, vec!["Guns.lol"]);

        // Bumping vault_rev invalidates and recomputes vault-level counts & brands
        payload.vault.insert("Discord".into(), VaultEntry::default());
        cache.sync_filter(2, Some(&payload), "", &SectionFilter::All, Lang::En);
        assert_eq!(cache.all_count, 3);
        assert!(cache.resolved_brands.get("Discord").copied().flatten().is_some());
    }
}
