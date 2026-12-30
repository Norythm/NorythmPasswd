use iced::widget::{container, svg};
use iced::{Color, Element, Length, Padding};

use crate::i18n::txt;
use crate::theme::{avatar_color_for, pill_style};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    // Primary Navigation (100% unique per tab)
    Key,         // Logins
    ClockOtp,    // 2FA / TOTP
    ShieldCheck, // Security Audit
    CloudUpload, // Backups
    Wallet,      // Wallets
    SafeVault,   // Digital Safe
    Sliders,     // Settings (footer)
    Lock,        // Lock Vault (footer)

    // Field & Action Icons (zero Unicode emojis/symbols)
    Star,
    StarFilled,
    LinkArrow,
    ChevronDown,
    ChevronRight,
    Edit,
    Refresh,
    Mail,
    User,
    Phone,
    Tag,
    Notes,
    Check,
    Copy,
    Eye,
    EyeOff,
    Plus,
    Trash,
    Search,
    Globe,
    Sidebar,
    Upload,
    Download,
    Undo,
    File,
    Backup,
    Shield,
    AlertCircle,
    HelpCircle,
    Sparkles,
    Close,
    CheckSquare,
    Square,
    Folder,
    LayoutGrid,
    List,
    MoreHorizontal,
}

const SVG_LOCK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="11" width="18" height="11" rx="2"/><path d="M7 11V7a5 5 0 0 1 10 0v4"/></svg>"##;
const SVG_KEY: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="7.5" cy="15.5" r="4.5"/><path d="m21 2-9.6 9.6"/><path d="m15.5 7.5 3 3L22 7l-3-3"/></svg>"##;
const SVG_CLOCK_OTP: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><polyline points="12 7 12 12 15.5 14"/></svg>"##;
const SVG_SHIELD_CHECK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/><polyline points="9 12 11 14 15 10"/></svg>"##;
const SVG_CLOUD_UPLOAD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 14.9A7 7 0 1 1 15.7 8h1.8a4.5 4.5 0 0 1 2.5 8.2"/><polyline points="12 12 12 21"/><polyline points="8 16 12 12 16 16"/></svg>"##;
const SVG_WALLET: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 12V7H5a2 2 0 0 1 0-4h14v4"/><path d="M3 5v14a2 2 0 0 0 2 2h16v-5"/><path d="M18 12a2 2 0 0 0 0 4h4v-4z"/></svg>"##;
const SVG_SAFE_VAULT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="12" cy="12" r="3"/><path d="M12 9v-2"/><path d="M12 17v-2"/><path d="M15 12h2"/><path d="M7 12h2"/></svg>"##;
const SVG_SLIDERS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><line x1="1" y1="14" x2="7" y2="14"/><line x1="9" y1="8" x2="15" y2="8"/><line x1="17" y1="16" x2="23" y2="16"/></svg>"##;
const SVG_SHIELD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 22s8-4 8-10V5l-8-3-8 3v7c0 6 8 10 8 10z"/></svg>"##;
const SVG_FILE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><polyline points="14 2 14 8 20 8"/></svg>"##;
const SVG_BACKUP: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="7 10 12 15 17 10"/><line x1="12" y1="15" x2="12" y2="3"/></svg>"##;
const SVG_STAR: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>"##;
const SVG_STAR_FILLED: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff" stroke="#ffffff" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2 15.09 8.26 22 9.27 17 14.14 18.18 21.02 12 17.77 5.82 21.02 7 14.14 2 9.27 8.91 8.26 12 2"/></svg>"##;
const SVG_LINK_ARROW: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="5" y1="12" x2="19" y2="12"/><polyline points="12 5 19 12 12 19"/></svg>"##;
const SVG_CHEVRON_DOWN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="6 9 12 15 18 9"/></svg>"##;
const SVG_CHEVRON_RIGHT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 6 15 12 9 18"/></svg>"##;
const SVG_ALERT_CIRCLE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg>"##;
const SVG_HELP_CIRCLE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M9.09 9a3 3 0 0 1 5.83 1c0 2-3 3-3 3"/><line x1="12" y1="17" x2="12.01" y2="17"/></svg>"##;
const SVG_SPARKLES: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m12 3-1.9 5.8a2 2 0 0 1-1.3 1.3L3 12l5.8 1.9a2 2 0 0 1 1.3 1.3L12 21l1.9-5.8a2 2 0 0 1 1.3-1.3L21 12l-5.8-1.9a2 2 0 0 1-1.3-1.3Z"/></svg>"##;
const SVG_CLOSE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="18" y1="6" x2="6" y2="18"/><line x1="6" y1="6" x2="18" y2="18"/></svg>"##;
const SVG_CHECK_SQUARE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 11 12 14 22 4"/><path d="M21 12v7a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h11"/></svg>"##;
const SVG_SQUARE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="3"/></svg>"##;
const SVG_FOLDER: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 19a2 2 0 0 1-2 2H4a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h5l2 3h9a2 2 0 0 1 2 2z"/></svg>"##;
const SVG_LAYOUT_GRID: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="7" height="7" rx="1.5"/><rect x="14" y="3" width="7" height="7" rx="1.5"/><rect x="3" y="14" width="7" height="7" rx="1.5"/><rect x="14" y="14" width="7" height="7" rx="1.5"/></svg>"##;
const SVG_LIST: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="8" y1="6" x2="21" y2="6"/><line x1="8" y1="12" x2="21" y2="12"/><line x1="8" y1="18" x2="21" y2="18"/><line x1="3" y1="6" x2="3.01" y2="6"/><line x1="3" y1="12" x2="3.01" y2="12"/><line x1="3" y1="18" x2="3.01" y2="18"/></svg>"##;
const SVG_MORE_HORIZONTAL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="1.2" fill="#ffffff"/><circle cx="19" cy="12" r="1.2" fill="#ffffff"/><circle cx="5" cy="12" r="1.2" fill="#ffffff"/></svg>"##;
const SVG_BRAND_EMBLEM: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" fill="none"><path d="M16 2.5L27 6.8V15.2C27 22.1 22.3 27.6 16 29.8C9.7 27.6 5 22.1 5 15.2V6.8L16 2.5Z" stroke="#ffffff" stroke-width="2.2" stroke-linejoin="round"/><circle cx="16" cy="14" r="3.2" stroke="#ffffff" stroke-width="2.1"/><path d="M16 17.2V22" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round"/></svg>"##;
const SVG_EDIT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 20h9"/><path d="M16.5 3.5a2.12 2.12 0 1 1 3 3L7 19l-4 1 1-4Z"/></svg>"##;
const SVG_REFRESH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="23 4 23 10 17 10"/><path d="M20.49 15a9 9 0 1 1-2.12-9.36L23 10"/></svg>"##;
const SVG_MAIL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2" y="4" width="20" height="16" rx="2"/><path d="m22 7-10 7L2 7"/></svg>"##;
const SVG_USER: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M19 21v-2a4 4 0 0 0-4-4H9a4 4 0 0 0-4 4v2"/><circle cx="12" cy="7" r="4"/></svg>"##;
const SVG_PHONE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M22 16.92v3a2 2 0 0 1-2.18 2 19.79 19.79 0 0 1-8.63-3.07 19.5 19.5 0 0 1-6-6 19.79 19.79 0 0 1-3.07-8.67A2 2 0 0 1 4.11 2h3a2 2 0 0 1 2 1.72c.127.96.361 1.903.7 2.81a2 2 0 0 1-.45 2.11L8.09 9.91a16 16 0 0 0 6 6l1.27-1.27a2 2 0 0 1 2.11-.45c.907.339 1.85.573 2.81.7A2 2 0 0 1 22 16.92z"/></svg>"##;
const SVG_TAG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M20.59 13.41 13.42 20.58a2 2 0 0 1-2.83 0L2 12V2h10l8.59 8.59a2 2 0 0 1 0 2.82z"/><line x1="7" y1="7" x2="7.01" y2="7"/></svg>"##;
const SVG_NOTES: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8z"/><line x1="8" y1="13" x2="16" y2="13"/><line x1="8" y1="17" x2="13" y2="17"/></svg>"##;
const SVG_CHECK: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><polyline points="20 6 9 17 4 12"/></svg>"##;
const SVG_COPY: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"##;
const SVG_EYE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/><circle cx="12" cy="12" r="3"/></svg>"##;
const SVG_EYE_OFF: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M17.94 17.94A10.07 10.07 0 0 1 12 20c-7 0-11-8-11-8a18.45 18.45 0 0 1 5.06-5.94"/><path d="M9.9 4.24A9.12 9.12 0 0 1 12 4c7 0 11 8 11 8a18.5 18.5 0 0 1-2.16 3.19"/><line x1="1" y1="1" x2="23" y2="23"/></svg>"##;
const SVG_PLUS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><line x1="12" y1="5" x2="12" y2="19"/><line x1="5" y1="12" x2="19" y2="12"/></svg>"##;
const SVG_TRASH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="3 6 5 6 21 6"/><path d="M19 6v14a2 2 0 0 1-2 2H7a2 2 0 0 1-2-2V6m3 0V4a2 2 0 0 1 2-2h4a2 2 0 0 1 2 2v2"/></svg>"##;
const SVG_SEARCH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="8"/><line x1="21" y1="21" x2="16.65" y2="16.65"/></svg>"##;
const SVG_GLOBE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="2" y1="12" x2="22" y2="12"/><path d="M12 2a15.3 15.3 0 0 1 4 10 15.3 15.3 0 0 1-4 10 15.3 15.3 0 0 1-4-10 15.3 15.3 0 0 1 4-10z"/></svg>"##;
const SVG_SIDEBAR: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="2"/><line x1="9" y1="3" x2="9" y2="21"/></svg>"##;
const SVG_UPLOAD: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M21 15v4a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2v-4"/><polyline points="17 8 12 3 7 8"/><line x1="12" y1="3" x2="12" y2="15"/></svg>"##;
const SVG_UNDO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polyline points="9 14 4 9 9 4"/><path d="M20 20v-7a4 4 0 0 0-4-4H4"/></svg>"##;

fn bytes_for(kind: Icon) -> &'static [u8] {
    match kind {
        Icon::Key => SVG_KEY,
        Icon::ClockOtp => SVG_CLOCK_OTP,
        Icon::ShieldCheck => SVG_SHIELD_CHECK,
        Icon::CloudUpload => SVG_CLOUD_UPLOAD,
        Icon::Wallet => SVG_WALLET,
        Icon::SafeVault => SVG_SAFE_VAULT,
        Icon::Sliders => SVG_SLIDERS,
        Icon::Lock => SVG_LOCK,
        Icon::Star => SVG_STAR,
        Icon::StarFilled => SVG_STAR_FILLED,
        Icon::LinkArrow => SVG_LINK_ARROW,
        Icon::ChevronDown => SVG_CHEVRON_DOWN,
        Icon::ChevronRight => SVG_CHEVRON_RIGHT,
        Icon::Edit => SVG_EDIT,
        Icon::Refresh => SVG_REFRESH,
        Icon::Mail => SVG_MAIL,
        Icon::User => SVG_USER,
        Icon::Phone => SVG_PHONE,
        Icon::Tag => SVG_TAG,
        Icon::Notes => SVG_NOTES,
        Icon::Check => SVG_CHECK,
        Icon::Copy => SVG_COPY,
        Icon::Eye => SVG_EYE,
        Icon::EyeOff => SVG_EYE_OFF,
        Icon::Plus => SVG_PLUS,
        Icon::Trash => SVG_TRASH,
        Icon::Search => SVG_SEARCH,
        Icon::Globe => SVG_GLOBE,
        Icon::Sidebar => SVG_SIDEBAR,
        Icon::Upload => SVG_UPLOAD,
        Icon::Download => SVG_BACKUP,
        Icon::Undo => SVG_UNDO,
        Icon::File => SVG_FILE,
        Icon::Backup => SVG_BACKUP,
        Icon::Shield => SVG_SHIELD,
        Icon::AlertCircle => SVG_ALERT_CIRCLE,
        Icon::HelpCircle => SVG_HELP_CIRCLE,
        Icon::Sparkles => SVG_SPARKLES,
        Icon::Close => SVG_CLOSE,
        Icon::CheckSquare => SVG_CHECK_SQUARE,
        Icon::Square => SVG_SQUARE,
        Icon::Folder => SVG_FOLDER,
        Icon::LayoutGrid => SVG_LAYOUT_GRID,
        Icon::List => SVG_LIST,
        Icon::MoreHorizontal => SVG_MORE_HORIZONTAL,
    }
}

pub fn icon<'a, Message: 'a>(kind: Icon, size: f32, color: Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(bytes_for(kind)))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

/// Crisp vector NorythmPasswd shield-keyhole brand emblem for Unlock Hero & Sidebar header.
pub fn brand_emblem<'a, Message: 'a>(size: f32, color: Color) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(SVG_BRAND_EMBLEM))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

// ------------------------------------------------------------------
// Complete ISO-3166 World Country Calling Codes (~197) + Inline SVG Flags
// ------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountryDial {
    pub code: &'static str,
    pub dial: &'static str,
    pub label: &'static str,
}

impl std::fmt::Display for CountryDial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} · {} ({})", self.code, self.label, self.dial)
    }
}

macro_rules! c {
    ($code:literal, $dial:literal, $label:literal) => {
        CountryDial {
            code: $code,
            dial: $dial,
            label: $label,
        }
    };
}

pub const COUNTRIES: &[CountryDial] = &[
    c!("AF", "+93", "Afghanistan"),
    c!("AL", "+355", "Albania"),
    c!("DZ", "+213", "Algeria"),
    c!("AD", "+376", "Andorra"),
    c!("AO", "+244", "Angola"),
    c!("AG", "+1268", "Antigua and Barbuda"),
    c!("AR", "+54", "Argentina"),
    c!("AM", "+374", "Armenia"),
    c!("AU", "+61", "Australia"),
    c!("AT", "+43", "Austria"),
    c!("AZ", "+994", "Azerbaijan"),
    c!("BS", "+1242", "Bahamas"),
    c!("BH", "+973", "Bahrain"),
    c!("BD", "+880", "Bangladesh"),
    c!("BB", "+1246", "Barbados"),
    c!("BY", "+375", "Belarus"),
    c!("BE", "+32", "Belgium"),
    c!("BZ", "+501", "Belize"),
    c!("BJ", "+229", "Benin"),
    c!("BT", "+975", "Bhutan"),
    c!("BO", "+591", "Bolivia"),
    c!("BA", "+387", "Bosnia and Herzegovina"),
    c!("BW", "+267", "Botswana"),
    c!("BR", "+55", "Brazil"),
    c!("BN", "+673", "Brunei"),
    c!("BG", "+359", "Bulgaria"),
    c!("BF", "+226", "Burkina Faso"),
    c!("BI", "+257", "Burundi"),
    c!("CV", "+238", "Cabo Verde"),
    c!("KH", "+855", "Cambodia"),
    c!("CM", "+237", "Cameroon"),
    c!("CA", "+1", "Canada"),
    c!("CF", "+236", "Central African Republic"),
    c!("TD", "+235", "Chad"),
    c!("CL", "+56", "Chile"),
    c!("CN", "+86", "China"),
    c!("CO", "+57", "Colombia"),
    c!("KM", "+269", "Comoros"),
    c!("CG", "+242", "Congo"),
    c!("CD", "+243", "Congo (DRC)"),
    c!("CR", "+506", "Costa Rica"),
    c!("CI", "+225", "Cote d'Ivoire"),
    c!("HR", "+385", "Croatia"),
    c!("CU", "+53", "Cuba"),
    c!("CY", "+357", "Cyprus"),
    c!("CZ", "+420", "Czechia"),
    c!("DK", "+45", "Denmark"),
    c!("DJ", "+253", "Djibouti"),
    c!("DM", "+1767", "Dominica"),
    c!("DO", "+1809", "Dominican Republic"),
    c!("EC", "+593", "Ecuador"),
    c!("EG", "+20", "Egypt"),
    c!("SV", "+503", "El Salvador"),
    c!("GQ", "+240", "Equatorial Guinea"),
    c!("ER", "+291", "Eritrea"),
    c!("EE", "+372", "Estonia"),
    c!("SZ", "+268", "Eswatini"),
    c!("ET", "+251", "Ethiopia"),
    c!("FJ", "+679", "Fiji"),
    c!("FI", "+358", "Finland"),
    c!("FR", "+33", "France"),
    c!("GA", "+241", "Gabon"),
    c!("GM", "+220", "Gambia"),
    c!("GE", "+995", "Georgia"),
    c!("DE", "+49", "Germany"),
    c!("GH", "+233", "Ghana"),
    c!("GR", "+30", "Greece"),
    c!("GD", "+1473", "Grenada"),
    c!("GT", "+502", "Guatemala"),
    c!("GN", "+224", "Guinea"),
    c!("GW", "+245", "Guinea-Bissau"),
    c!("GY", "+592", "Guyana"),
    c!("HT", "+509", "Haiti"),
    c!("HN", "+504", "Honduras"),
    c!("HK", "+852", "Hong Kong"),
    c!("HU", "+36", "Hungary"),
    c!("IS", "+354", "Iceland"),
    c!("IN", "+91", "India"),
    c!("ID", "+62", "Indonesia"),
    c!("IR", "+98", "Iran"),
    c!("IQ", "+964", "Iraq"),
    c!("IE", "+353", "Ireland"),
    c!("IL", "+972", "Israel"),
    c!("IT", "+39", "Italy"),
    c!("JM", "+1876", "Jamaica"),
    c!("JP", "+81", "Japan"),
    c!("JO", "+962", "Jordan"),
    c!("KZ", "+7", "Kazakhstan"),
    c!("KE", "+254", "Kenya"),
    c!("KI", "+686", "Kiribati"),
    c!("KP", "+850", "North Korea"),
    c!("KR", "+82", "South Korea"),
    c!("KW", "+965", "Kuwait"),
    c!("KG", "+996", "Kyrgyzstan"),
    c!("LA", "+856", "Laos"),
    c!("LV", "+371", "Latvia"),
    c!("LB", "+961", "Lebanon"),
    c!("LS", "+266", "Lesotho"),
    c!("LR", "+231", "Liberia"),
    c!("LY", "+218", "Libya"),
    c!("LI", "+423", "Liechtenstein"),
    c!("LT", "+370", "Lithuania"),
    c!("LU", "+352", "Luxembourg"),
    c!("MO", "+853", "Macau"),
    c!("MG", "+261", "Madagascar"),
    c!("MW", "+265", "Malawi"),
    c!("MY", "+60", "Malaysia"),
    c!("MV", "+960", "Maldives"),
    c!("ML", "+223", "Mali"),
    c!("MT", "+356", "Malta"),
    c!("MH", "+692", "Marshall Islands"),
    c!("MR", "+222", "Mauritania"),
    c!("MU", "+230", "Mauritius"),
    c!("MX", "+52", "Mexico"),
    c!("FM", "+691", "Micronesia"),
    c!("MD", "+373", "Moldova"),
    c!("MC", "+377", "Monaco"),
    c!("MN", "+976", "Mongolia"),
    c!("ME", "+382", "Montenegro"),
    c!("MA", "+212", "Morocco"),
    c!("MZ", "+258", "Mozambique"),
    c!("MM", "+95", "Myanmar"),
    c!("NA", "+264", "Namibia"),
    c!("NR", "+674", "Nauru"),
    c!("NP", "+977", "Nepal"),
    c!("NL", "+31", "Netherlands"),
    c!("NZ", "+64", "New Zealand"),
    c!("NI", "+505", "Nicaragua"),
    c!("NE", "+227", "Niger"),
    c!("NG", "+234", "Nigeria"),
    c!("MK", "+389", "North Macedonia"),
    c!("NO", "+47", "Norway"),
    c!("OM", "+968", "Oman"),
    c!("PK", "+92", "Pakistan"),
    c!("PW", "+680", "Palau"),
    c!("PS", "+970", "Palestine"),
    c!("PA", "+507", "Panama"),
    c!("PG", "+675", "Papua New Guinea"),
    c!("PY", "+595", "Paraguay"),
    c!("PE", "+51", "Peru"),
    c!("PH", "+63", "Philippines"),
    c!("PL", "+48", "Poland"),
    c!("PT", "+351", "Portugal"),
    c!("QA", "+974", "Qatar"),
    c!("RO", "+40", "Romania"),
    c!("RU", "+7", "Russia"),
    c!("RW", "+250", "Rwanda"),
    c!("KN", "+1869", "Saint Kitts and Nevis"),
    c!("LC", "+1758", "Saint Lucia"),
    c!("VC", "+1784", "Saint Vincent"),
    c!("WS", "+685", "Samoa"),
    c!("SM", "+378", "San Marino"),
    c!("ST", "+239", "Sao Tome and Principe"),
    c!("SA", "+966", "Saudi Arabia"),
    c!("SN", "+221", "Senegal"),
    c!("RS", "+381", "Serbia"),
    c!("SC", "+248", "Seychelles"),
    c!("SL", "+232", "Sierra Leone"),
    c!("SG", "+65", "Singapore"),
    c!("SK", "+421", "Slovakia"),
    c!("SI", "+386", "Slovenia"),
    c!("SB", "+677", "Solomon Islands"),
    c!("SO", "+252", "Somalia"),
    c!("ZA", "+27", "South Africa"),
    c!("SS", "+211", "South Sudan"),
    c!("ES", "+34", "Spain"),
    c!("LK", "+94", "Sri Lanka"),
    c!("SD", "+249", "Sudan"),
    c!("SR", "+597", "Suriname"),
    c!("SE", "+46", "Sweden"),
    c!("CH", "+41", "Switzerland"),
    c!("SY", "+963", "Syria"),
    c!("TW", "+886", "Taiwan"),
    c!("TJ", "+992", "Tajikistan"),
    c!("TZ", "+255", "Tanzania"),
    c!("TH", "+66", "Thailand"),
    c!("TL", "+670", "Timor-Leste"),
    c!("TG", "+228", "Togo"),
    c!("TO", "+676", "Tonga"),
    c!("TT", "+1868", "Trinidad and Tobago"),
    c!("TN", "+216", "Tunisia"),
    c!("TR", "+90", "Turkey"),
    c!("TM", "+993", "Turkmenistan"),
    c!("TV", "+688", "Tuvalu"),
    c!("UG", "+256", "Uganda"),
    c!("UA", "+380", "Ukraine"),
    c!("AE", "+971", "United Arab Emirates"),
    c!("GB", "+44", "United Kingdom"),
    c!("US", "+1", "United States"),
    c!("UY", "+598", "Uruguay"),
    c!("UZ", "+998", "Uzbekistan"),
    c!("VU", "+678", "Vanuatu"),
    c!("VA", "+379", "Vatican City"),
    c!("VE", "+58", "Venezuela"),
    c!("VN", "+84", "Vietnam"),
    c!("YE", "+967", "Yemen"),
    c!("ZM", "+260", "Zambia"),
    c!("ZW", "+263", "Zimbabwe"),
];

pub fn country_by_code(code: &str) -> &'static CountryDial {
    COUNTRIES
        .iter()
        .find(|c| c.code.eq_ignore_ascii_case(code))
        .unwrap_or_else(|| {
            COUNTRIES
                .iter()
                .find(|c| c.code == "EG")
                .unwrap_or(&COUNTRIES[0])
        })
}

/// Filter countries by ISO code (`"eg"`, `"de"`), name (`"egypt"`, `"morocco"`), or dial (`"+20"`, `"212"`).
pub fn filter_countries(query: &str) -> Vec<&'static CountryDial> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return COUNTRIES.iter().collect();
    }
    let q_digits = q.trim_start_matches('+');
    let mut exact: Vec<&'static CountryDial> = Vec::new();
    let mut starts: Vec<&'static CountryDial> = Vec::new();
    let mut contains: Vec<&'static CountryDial> = Vec::new();

    for country in COUNTRIES {
        let code_l = country.code.to_lowercase();
        let name_l = country.label.to_lowercase();
        let dial_digits = country.dial.trim_start_matches('+');

        if code_l == q || country.dial == q || (!q_digits.is_empty() && dial_digits == q_digits) {
            exact.push(country);
        } else if name_l.starts_with(&q)
            || code_l.starts_with(&q)
            || (!q_digits.is_empty() && dial_digits.starts_with(q_digits))
        {
            starts.push(country);
        } else if name_l.contains(&q) || country.dial.contains(&q) {
            contains.push(country);
        }
    }

    exact.extend(starts);
    exact.extend(contains);
    exact
}

/// Convert Arabic-Indic (`٠-٩`) and Extended Arabic-Indic (`۰-۹`) digits to ASCII `0-9`.
pub fn normalize_phone_digits(raw: &str) -> String {
    raw.chars()
        .filter_map(|ch| match ch {
            '0'..='9' => Some(ch),
            '\u{0660}'..='\u{0669}' => {
                Some(char::from(b'0' + (ch as u32 - 0x0660) as u8))
            }
            '\u{06F0}'..='\u{06F9}' => {
                Some(char::from(b'0' + (ch as u32 - 0x06F0) as u8))
            }
            _ => None,
        })
        .collect()
}

fn normalize_phone_with_plus(raw: &str) -> String {
    let trimmed = raw.trim();
    let has_plus = trimmed.starts_with('+');
    let digits = normalize_phone_digits(trimmed);
    if has_plus {
        format!("+{digits}")
    } else {
        digits
    }
}

/// Split a stored phone string into `(Option<CountryDial>, digits_only)` using longest dial-code
/// prefix match. Legacy numbers without a leading `+` return `None` so no country code is forced.
pub fn split_phone_dial_opt(raw: &str) -> (Option<&'static CountryDial>, String) {
    let norm = normalize_phone_with_plus(raw);
    if norm.is_empty() {
        return (None, String::new());
    }
    if norm.starts_with('+') {
        let mut best: Option<&'static CountryDial> = None;
        for c in COUNTRIES {
            if norm.starts_with(c.dial) {
                let better = match best {
                    None => true,
                    Some(b) => {
                        c.dial.len() > b.dial.len()
                            || (c.dial.len() == b.dial.len() && c.code == "US")
                    }
                };
                if better {
                    best = Some(c);
                }
            }
        }
        if let Some(country) = best {
            let rest = &norm[country.dial.len()..];
            return (Some(country), normalize_phone_digits(rest));
        }
    }
    (None, normalize_phone_digits(&norm))
}

/// Handle interactive phone typing or pasting:
/// - Converts Arabic-Indic digits (`٠-٩`) to ASCII digits.
/// - If user pastes an international number starting with `+` or `00...`, auto-selects the
///   matching country and strips its dial code so the prefix is never duplicated.
pub fn handle_phone_digits_input(current_country: &str, raw_input: &str) -> (String, String) {
    let trimmed = raw_input.trim();
    if trimmed.starts_with('+') {
        let (matched, digits) = split_phone_dial_opt(trimmed);
        if let Some(country) = matched {
            return (country.code.to_string(), digits);
        }
    } else if let Some(after_00) = normalize_phone_digits(trimmed).strip_prefix("00") {
        if after_00.len() >= 6 {
            let candidate = format!("+{after_00}");
            let (matched, digits) = split_phone_dial_opt(&candidate);
            if let Some(country) = matched {
                return (country.code.to_string(), digits);
            }
        }
    }
    (current_country.to_string(), normalize_phone_digits(raw_input))
}

pub fn combine_phone_dial(country_code: &str, digits: &str) -> String {
    let clean = normalize_phone_digits(digits);
    if clean.is_empty() {
        String::new()
    } else if country_code.trim().is_empty() {
        clean
    } else {
        let c = country_by_code(country_code);
        format!("{} {clean}", c.dial)
    }
}

// Custom full-color SVG flags for top/regional countries
const FLAG_EG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#CE1126"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#111111"/><circle cx="10.5" cy="7.5" r="1.4" fill="#C09300"/></svg>"##;
const FLAG_US: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#FFFFFF"/><rect y="0" width="21" height="2.2" fill="#B22234"/><rect y="4.3" width="21" height="2.2" fill="#B22234"/><rect y="8.6" width="21" height="2.2" fill="#B22234"/><rect y="12.8" width="21" height="2.2" fill="#B22234"/><rect width="9" height="8.6" fill="#3C3B6E"/></svg>"##;
const FLAG_GB: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#012169"/><path d="M0 0 L21 15 M21 0 L0 15" stroke="#FFFFFF" stroke-width="2.6"/><path d="M0 0 L21 15 M21 0 L0 15" stroke="#C8102E" stroke-width="1.2"/><rect x="8.5" width="4" height="15" fill="#FFFFFF"/><rect y="5.5" width="21" height="4" fill="#FFFFFF"/><rect x="9.3" width="2.4" height="15" fill="#C8102E"/><rect y="6.3" width="21" height="2.4" fill="#C8102E"/></svg>"##;
const FLAG_DE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#111111"/><rect y="5" width="21" height="5" fill="#DD0000"/><rect y="10" width="21" height="5" fill="#FFCE00"/></svg>"##;
const FLAG_SA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#006C35"/><rect x="4" y="5.5" width="13" height="1.8" rx="0.9" fill="#FFFFFF"/><rect x="5" y="9.2" width="11" height="1.2" rx="0.6" fill="#FFFFFF"/></svg>"##;
const FLAG_AE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect x="5.5" width="15.5" height="5" fill="#00732F"/><rect x="5.5" y="5" width="15.5" height="5" fill="#FFFFFF"/><rect x="5.5" y="10" width="15.5" height="5" fill="#111111"/><rect width="5.5" height="15" fill="#FF0000"/></svg>"##;
const FLAG_MA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#C1272D"/><polygon points="10.5,4 12.6,10.5 7,6.6 14,6.6 8.4,10.5" fill="none" stroke="#006233" stroke-width="1.1"/></svg>"##;
const FLAG_JO: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#111111"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#007A3D"/><polygon points="0,0 10,7.5 0,15" fill="#CE1126"/><circle cx="3.2" cy="7.5" r="1.1" fill="#FFFFFF"/></svg>"##;
const FLAG_KW: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#007A3D"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#CE1126"/><polygon points="0,0 6,5 6,10 0,15" fill="#111111"/></svg>"##;
const FLAG_QA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#8D1B3D"/><polygon points="0,0 7,0 5.5,2.5 7,5 5.5,7.5 7,10 5.5,12.5 7,15 0,15" fill="#FFFFFF"/></svg>"##;
const FLAG_LB: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="3.8" fill="#ED1C24"/><rect y="3.8" width="21" height="7.4" fill="#FFFFFF"/><rect y="11.2" width="21" height="3.8" fill="#ED1C24"/><polygon points="10.5,4.5 13.5,10.2 7.5,10.2" fill="#00A651"/></svg>"##;
const FLAG_IQ: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#CE1126"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#111111"/><rect x="6.5" y="6.8" width="8" height="1.4" rx="0.6" fill="#007A3D"/></svg>"##;
const FLAG_DZ: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="10.5" height="15" fill="#006233"/><rect x="10.5" width="10.5" height="15" fill="#FFFFFF"/><circle cx="10.5" cy="7.5" r="3.4" fill="#D21034"/><circle cx="11.6" cy="7.5" r="2.7" fill="#FFFFFF"/><circle cx="12.2" cy="7.5" r="1.1" fill="#D21034"/></svg>"##;
const FLAG_TN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#E70013"/><circle cx="10.5" cy="7.5" r="4" fill="#FFFFFF"/><circle cx="10.5" cy="7.5" r="2.6" fill="#E70013"/><circle cx="11.4" cy="7.5" r="2" fill="#FFFFFF"/><circle cx="11.8" cy="7.5" r="0.9" fill="#E70013"/></svg>"##;
const FLAG_PS: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#111111"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#007A3D"/><polygon points="0,0 9.5,7.5 0,15" fill="#CE1126"/></svg>"##;
const FLAG_FR: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="7" height="15" fill="#002395"/><rect x="7" width="7" height="15" fill="#FFFFFF"/><rect x="14" width="7" height="15" fill="#ED2939"/></svg>"##;
const FLAG_TR: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#E30A17"/><circle cx="9" cy="7.5" r="3.6" fill="#FFFFFF"/><circle cx="10.1" cy="7.5" r="2.8" fill="#E30A17"/><circle cx="13.5" cy="7.5" r="1.2" fill="#FFFFFF"/></svg>"##;
const FLAG_CA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="5.5" height="15" fill="#FF0000"/><rect x="5.5" width="10" height="15" fill="#FFFFFF"/><rect x="15.5" width="5.5" height="15" fill="#FF0000"/><polygon points="10.5,4 12.2,7.5 10.5,11 8.8,7.5" fill="#FF0000"/></svg>"##;
const FLAG_AU: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#00008B"/><rect width="9" height="7" fill="#012169"/><rect x="3.8" width="1.4" height="7" fill="#FFFFFF"/><rect y="2.8" width="9" height="1.4" fill="#FFFFFF"/><rect x="4.1" width="0.8" height="7" fill="#C8102E"/><rect y="3.1" width="9" height="0.8" fill="#C8102E"/><circle cx="15.5" cy="5" r="1.1" fill="#FFFFFF"/><circle cx="16.5" cy="10.5" r="1.3" fill="#FFFFFF"/><circle cx="13" cy="8.5" r="0.9" fill="#FFFFFF"/></svg>"##;
const FLAG_NL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#AE1C28"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#21468B"/></svg>"##;
const FLAG_ES: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="3.8" fill="#AA151B"/><rect y="3.8" width="21" height="7.4" fill="#F1BF00"/><rect y="11.2" width="21" height="3.8" fill="#AA151B"/></svg>"##;
const FLAG_IT: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="7" height="15" fill="#009246"/><rect x="7" width="7" height="15" fill="#FFFFFF"/><rect x="14" width="7" height="15" fill="#CE2B37"/></svg>"##;
const FLAG_PL: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="7.5" fill="#FFFFFF"/><rect y="7.5" width="21" height="7.5" fill="#DC143C"/></svg>"##;
const FLAG_SE: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#006AA7"/><rect x="6" width="3" height="15" fill="#FECC00"/><rect y="6" width="21" height="3" fill="#FECC00"/></svg>"##;
const FLAG_CH: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#FF0000"/><rect x="9" y="3.5" width="3" height="8" fill="#FFFFFF"/><rect x="6.5" y="6" width="8" height="3" fill="#FFFFFF"/></svg>"##;
const FLAG_UA: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="7.5" fill="#0057B7"/><rect y="7.5" width="21" height="7.5" fill="#FFD700"/></svg>"##;
const FLAG_RU: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#FFFFFF"/><rect y="5" width="21" height="5" fill="#0039A6"/><rect y="10" width="21" height="5" fill="#D52B1E"/></svg>"##;
const FLAG_IN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="5" fill="#FF9933"/><rect y="5" width="21" height="5" fill="#FFFFFF"/><rect y="10" width="21" height="5" fill="#138808"/><circle cx="10.5" cy="7.5" r="1.6" fill="none" stroke="#000080" stroke-width="0.9"/></svg>"##;
const FLAG_JP: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#FFFFFF"/><circle cx="10.5" cy="7.5" r="4" fill="#BC002D"/></svg>"##;
const FLAG_KR: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#FFFFFF"/><circle cx="10.5" cy="7.5" r="3.6" fill="#C60C30"/><path d="M6.9 7.5 A3.6 3.6 0 0 0 14.1 7.5 Z" fill="#003478"/></svg>"##;
const FLAG_CN: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#DE2910"/><circle cx="5" cy="4.5" r="2.1" fill="#FFDE00"/><circle cx="8.8" cy="2.6" r="0.6" fill="#FFDE00"/><circle cx="9.6" cy="4.4" r="0.6" fill="#FFDE00"/><circle cx="8.8" cy="6.4" r="0.6" fill="#FFDE00"/></svg>"##;
const FLAG_BR: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 21 15"><rect width="21" height="15" fill="#009B3A"/><polygon points="10.5,2 19,7.5 10.5,13 2,7.5" fill="#FFDF00"/><circle cx="10.5" cy="7.5" r="2.7" fill="#002776"/></svg>"##;

fn custom_flag_bytes(code: &str) -> Option<&'static [u8]> {
    match code {
        "EG" => Some(FLAG_EG),
        "US" => Some(FLAG_US),
        "GB" => Some(FLAG_GB),
        "DE" => Some(FLAG_DE),
        "SA" => Some(FLAG_SA),
        "AE" => Some(FLAG_AE),
        "MA" => Some(FLAG_MA),
        "JO" => Some(FLAG_JO),
        "KW" => Some(FLAG_KW),
        "QA" => Some(FLAG_QA),
        "LB" => Some(FLAG_LB),
        "IQ" => Some(FLAG_IQ),
        "DZ" => Some(FLAG_DZ),
        "TN" => Some(FLAG_TN),
        "PS" => Some(FLAG_PS),
        "FR" => Some(FLAG_FR),
        "TR" => Some(FLAG_TR),
        "CA" => Some(FLAG_CA),
        "AU" => Some(FLAG_AU),
        "NL" => Some(FLAG_NL),
        "ES" => Some(FLAG_ES),
        "IT" => Some(FLAG_IT),
        "PL" => Some(FLAG_PL),
        "SE" => Some(FLAG_SE),
        "CH" => Some(FLAG_CH),
        "UA" => Some(FLAG_UA),
        "RU" => Some(FLAG_RU),
        "IN" => Some(FLAG_IN),
        "JP" => Some(FLAG_JP),
        "KR" => Some(FLAG_KR),
        "CN" => Some(FLAG_CN),
        "BR" => Some(FLAG_BR),
        _ => None,
    }
}

/// Render a full-color inline SVG flag for top/regional countries, or a crisp geometric ISO badge
/// fallback for all remaining world countries (zero Unicode emojis).
pub fn flag_icon<'a, Message: 'a>(country_code: &str, width: f32) -> Element<'a, Message> {
    let height = (width * 15.0 / 21.0).round();
    if let Some(bytes) = custom_flag_bytes(country_code) {
        svg(svg::Handle::from_memory(bytes))
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .style(|_theme, _status| svg::Style { color: None })
            .into()
    } else {
        let color = avatar_color_for(country_code);
        container(txt(country_code.to_string()).size(9).color(color))
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .center_x(Length::Fixed(width))
            .center_y(Length::Fixed(height))
            .padding(Padding::from([0, 2]))
            .style(pill_style(color))
            .into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn world_country_table_has_full_coverage_and_fast_filtering() {
        assert!(COUNTRIES.len() >= 195, "got {} countries", COUNTRIES.len());

        let eg = filter_countries("egypt");
        assert_eq!(eg[0].code, "EG");
        assert_eq!(eg[0].dial, "+20");

        let de = filter_countries("de");
        assert_eq!(de[0].code, "DE");

        let ma = filter_countries("+212");
        assert_eq!(ma[0].code, "MA");

        let (parsed_ma, digits) = split_phone_dial_opt("+212 612-345-678");
        assert_eq!(parsed_ma.unwrap().code, "MA");
        assert_eq!(digits, "612345678");

        // Pasting full international phone auto-strips dial code without duplicating "+20 20..."
        let (cc, local) = handle_phone_digits_input("EG", "+20 101-234-5678");
        assert_eq!(cc, "EG");
        assert_eq!(local, "1012345678");
        assert_eq!(combine_phone_dial(&cc, &local), "+20 1012345678");

        // Arabic-Indic numerals are converted cleanly to ASCII digits
        assert_eq!(normalize_phone_digits("٠١٠١٢٣٤٥٦٧٨"), "01012345678");
        let (cc_ar, local_ar) = handle_phone_digits_input("SA", "+٩٦٦ ٥٠١٢٣٤٥٦٧");
        assert_eq!(cc_ar, "SA");
        assert_eq!(local_ar, "501234567");

        // Legacy unprefixed numbers do not force "+20"
        let (legacy_cc, legacy_digits) = split_phone_dial_opt("01012345678");
        assert!(legacy_cc.is_none());
        assert_eq!(legacy_digits, "01012345678");
        assert_eq!(combine_phone_dial("", &legacy_digits), "01012345678");
    }
}
