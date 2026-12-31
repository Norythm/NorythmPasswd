use std::sync::OnceLock;

use iced::widget::svg;
use iced::{Color, Element, Length};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(usize)]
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

const ALL_ICONS: &[Icon] = &[
    Icon::Key,
    Icon::ClockOtp,
    Icon::ShieldCheck,
    Icon::CloudUpload,
    Icon::Wallet,
    Icon::SafeVault,
    Icon::Sliders,
    Icon::Lock,
    Icon::Star,
    Icon::StarFilled,
    Icon::LinkArrow,
    Icon::ChevronDown,
    Icon::ChevronRight,
    Icon::Edit,
    Icon::Refresh,
    Icon::Mail,
    Icon::User,
    Icon::Phone,
    Icon::Tag,
    Icon::Notes,
    Icon::Check,
    Icon::Copy,
    Icon::Eye,
    Icon::EyeOff,
    Icon::Plus,
    Icon::Trash,
    Icon::Search,
    Icon::Globe,
    Icon::Sidebar,
    Icon::Upload,
    Icon::Download,
    Icon::Undo,
    Icon::File,
    Icon::Backup,
    Icon::Shield,
    Icon::AlertCircle,
    Icon::HelpCircle,
    Icon::Sparkles,
    Icon::Close,
    Icon::CheckSquare,
    Icon::Square,
    Icon::Folder,
    Icon::LayoutGrid,
    Icon::List,
    Icon::MoreHorizontal,
];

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

static ICON_HANDLES: OnceLock<Vec<svg::Handle>> = OnceLock::new();
static BRAND_EMBLEM_HANDLE: OnceLock<svg::Handle> = OnceLock::new();
static FLAG_HANDLES: OnceLock<Vec<svg::Handle>> = OnceLock::new();

fn cached_icon_handle(kind: Icon) -> svg::Handle {
    let handles = ICON_HANDLES.get_or_init(|| {
        ALL_ICONS
            .iter()
            .map(|&k| svg::Handle::from_memory(bytes_for(k)))
            .collect()
    });
    handles[kind as usize].clone()
}

pub fn icon<'a, Message: 'a>(kind: Icon, size: f32, color: Color) -> Element<'a, Message> {
    svg(cached_icon_handle(kind))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

/// Crisp vector NorythmPasswd shield-keyhole brand emblem for Unlock Hero & Sidebar header.
pub fn brand_emblem<'a, Message: 'a>(size: f32, color: Color) -> Element<'a, Message> {
    let handle = BRAND_EMBLEM_HANDLE
        .get_or_init(|| svg::Handle::from_memory(SVG_BRAND_EMBLEM))
        .clone();
    svg(handle)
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
    pub flag_svg: &'static [u8],
}

impl std::fmt::Display for CountryDial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} · {} ({})", self.code, self.label, self.dial)
    }
}

macro_rules! c {
    ($code:literal, $iso:literal, $dial:literal, $label:literal) => {
        CountryDial {
            code: $code,
            dial: $dial,
            label: $label,
            flag_svg: include_bytes!(concat!("../assets/flags/", $iso, ".svg")),
        }
    };
}

pub const COUNTRIES: &[CountryDial] = &[
    c!("AF", "af", "+93", "Afghanistan"),
    c!("AL", "al", "+355", "Albania"),
    c!("DZ", "dz", "+213", "Algeria"),
    c!("AD", "ad", "+376", "Andorra"),
    c!("AO", "ao", "+244", "Angola"),
    c!("AG", "ag", "+1268", "Antigua and Barbuda"),
    c!("AR", "ar", "+54", "Argentina"),
    c!("AM", "am", "+374", "Armenia"),
    c!("AU", "au", "+61", "Australia"),
    c!("AT", "at", "+43", "Austria"),
    c!("AZ", "az", "+994", "Azerbaijan"),
    c!("BS", "bs", "+1242", "Bahamas"),
    c!("BH", "bh", "+973", "Bahrain"),
    c!("BD", "bd", "+880", "Bangladesh"),
    c!("BB", "bb", "+1246", "Barbados"),
    c!("BY", "by", "+375", "Belarus"),
    c!("BE", "be", "+32", "Belgium"),
    c!("BZ", "bz", "+501", "Belize"),
    c!("BJ", "bj", "+229", "Benin"),
    c!("BT", "bt", "+975", "Bhutan"),
    c!("BO", "bo", "+591", "Bolivia"),
    c!("BA", "ba", "+387", "Bosnia and Herzegovina"),
    c!("BW", "bw", "+267", "Botswana"),
    c!("BR", "br", "+55", "Brazil"),
    c!("BN", "bn", "+673", "Brunei"),
    c!("BG", "bg", "+359", "Bulgaria"),
    c!("BF", "bf", "+226", "Burkina Faso"),
    c!("BI", "bi", "+257", "Burundi"),
    c!("CV", "cv", "+238", "Cabo Verde"),
    c!("KH", "kh", "+855", "Cambodia"),
    c!("CM", "cm", "+237", "Cameroon"),
    c!("CA", "ca", "+1", "Canada"),
    c!("CF", "cf", "+236", "Central African Republic"),
    c!("TD", "td", "+235", "Chad"),
    c!("CL", "cl", "+56", "Chile"),
    c!("CN", "cn", "+86", "China"),
    c!("CO", "co", "+57", "Colombia"),
    c!("KM", "km", "+269", "Comoros"),
    c!("CG", "cg", "+242", "Congo"),
    c!("CD", "cd", "+243", "Congo (DRC)"),
    c!("CR", "cr", "+506", "Costa Rica"),
    c!("CI", "ci", "+225", "Cote d'Ivoire"),
    c!("HR", "hr", "+385", "Croatia"),
    c!("CU", "cu", "+53", "Cuba"),
    c!("CY", "cy", "+357", "Cyprus"),
    c!("CZ", "cz", "+420", "Czechia"),
    c!("DK", "dk", "+45", "Denmark"),
    c!("DJ", "dj", "+253", "Djibouti"),
    c!("DM", "dm", "+1767", "Dominica"),
    c!("DO", "do", "+1809", "Dominican Republic"),
    c!("EC", "ec", "+593", "Ecuador"),
    c!("EG", "eg", "+20", "Egypt"),
    c!("SV", "sv", "+503", "El Salvador"),
    c!("GQ", "gq", "+240", "Equatorial Guinea"),
    c!("ER", "er", "+291", "Eritrea"),
    c!("EE", "ee", "+372", "Estonia"),
    c!("SZ", "sz", "+268", "Eswatini"),
    c!("ET", "et", "+251", "Ethiopia"),
    c!("FJ", "fj", "+679", "Fiji"),
    c!("FI", "fi", "+358", "Finland"),
    c!("FR", "fr", "+33", "France"),
    c!("GA", "ga", "+241", "Gabon"),
    c!("GM", "gm", "+220", "Gambia"),
    c!("GE", "ge", "+995", "Georgia"),
    c!("DE", "de", "+49", "Germany"),
    c!("GH", "gh", "+233", "Ghana"),
    c!("GR", "gr", "+30", "Greece"),
    c!("GD", "gd", "+1473", "Grenada"),
    c!("GT", "gt", "+502", "Guatemala"),
    c!("GN", "gn", "+224", "Guinea"),
    c!("GW", "gw", "+245", "Guinea-Bissau"),
    c!("GY", "gy", "+592", "Guyana"),
    c!("HT", "ht", "+509", "Haiti"),
    c!("HN", "hn", "+504", "Honduras"),
    c!("HK", "hk", "+852", "Hong Kong"),
    c!("HU", "hu", "+36", "Hungary"),
    c!("IS", "is", "+354", "Iceland"),
    c!("IN", "in", "+91", "India"),
    c!("ID", "id", "+62", "Indonesia"),
    c!("IR", "ir", "+98", "Iran"),
    c!("IQ", "iq", "+964", "Iraq"),
    c!("IE", "ie", "+353", "Ireland"),
    c!("IL", "il", "+972", "Israel"),
    c!("IT", "it", "+39", "Italy"),
    c!("JM", "jm", "+1876", "Jamaica"),
    c!("JP", "jp", "+81", "Japan"),
    c!("JO", "jo", "+962", "Jordan"),
    c!("KZ", "kz", "+7", "Kazakhstan"),
    c!("KE", "ke", "+254", "Kenya"),
    c!("KI", "ki", "+686", "Kiribati"),
    c!("KP", "kp", "+850", "North Korea"),
    c!("KR", "kr", "+82", "South Korea"),
    c!("KW", "kw", "+965", "Kuwait"),
    c!("KG", "kg", "+996", "Kyrgyzstan"),
    c!("LA", "la", "+856", "Laos"),
    c!("LV", "lv", "+371", "Latvia"),
    c!("LB", "lb", "+961", "Lebanon"),
    c!("LS", "ls", "+266", "Lesotho"),
    c!("LR", "lr", "+231", "Liberia"),
    c!("LY", "ly", "+218", "Libya"),
    c!("LI", "li", "+423", "Liechtenstein"),
    c!("LT", "lt", "+370", "Lithuania"),
    c!("LU", "lu", "+352", "Luxembourg"),
    c!("MO", "mo", "+853", "Macau"),
    c!("MG", "mg", "+261", "Madagascar"),
    c!("MW", "mw", "+265", "Malawi"),
    c!("MY", "my", "+60", "Malaysia"),
    c!("MV", "mv", "+960", "Maldives"),
    c!("ML", "ml", "+223", "Mali"),
    c!("MT", "mt", "+356", "Malta"),
    c!("MH", "mh", "+692", "Marshall Islands"),
    c!("MR", "mr", "+222", "Mauritania"),
    c!("MU", "mu", "+230", "Mauritius"),
    c!("MX", "mx", "+52", "Mexico"),
    c!("FM", "fm", "+691", "Micronesia"),
    c!("MD", "md", "+373", "Moldova"),
    c!("MC", "mc", "+377", "Monaco"),
    c!("MN", "mn", "+976", "Mongolia"),
    c!("ME", "me", "+382", "Montenegro"),
    c!("MA", "ma", "+212", "Morocco"),
    c!("MZ", "mz", "+258", "Mozambique"),
    c!("MM", "mm", "+95", "Myanmar"),
    c!("NA", "na", "+264", "Namibia"),
    c!("NR", "nr", "+674", "Nauru"),
    c!("NP", "np", "+977", "Nepal"),
    c!("NL", "nl", "+31", "Netherlands"),
    c!("NZ", "nz", "+64", "New Zealand"),
    c!("NI", "ni", "+505", "Nicaragua"),
    c!("NE", "ne", "+227", "Niger"),
    c!("NG", "ng", "+234", "Nigeria"),
    c!("MK", "mk", "+389", "North Macedonia"),
    c!("NO", "no", "+47", "Norway"),
    c!("OM", "om", "+968", "Oman"),
    c!("PK", "pk", "+92", "Pakistan"),
    c!("PW", "pw", "+680", "Palau"),
    c!("PS", "ps", "+970", "Palestine"),
    c!("PA", "pa", "+507", "Panama"),
    c!("PG", "pg", "+675", "Papua New Guinea"),
    c!("PY", "py", "+595", "Paraguay"),
    c!("PE", "pe", "+51", "Peru"),
    c!("PH", "ph", "+63", "Philippines"),
    c!("PL", "pl", "+48", "Poland"),
    c!("PT", "pt", "+351", "Portugal"),
    c!("QA", "qa", "+974", "Qatar"),
    c!("RO", "ro", "+40", "Romania"),
    c!("RU", "ru", "+7", "Russia"),
    c!("RW", "rw", "+250", "Rwanda"),
    c!("KN", "kn", "+1869", "Saint Kitts and Nevis"),
    c!("LC", "lc", "+1758", "Saint Lucia"),
    c!("VC", "vc", "+1784", "Saint Vincent"),
    c!("WS", "ws", "+685", "Samoa"),
    c!("SM", "sm", "+378", "San Marino"),
    c!("ST", "st", "+239", "Sao Tome and Principe"),
    c!("SA", "sa", "+966", "Saudi Arabia"),
    c!("SN", "sn", "+221", "Senegal"),
    c!("RS", "rs", "+381", "Serbia"),
    c!("SC", "sc", "+248", "Seychelles"),
    c!("SL", "sl", "+232", "Sierra Leone"),
    c!("SG", "sg", "+65", "Singapore"),
    c!("SK", "sk", "+421", "Slovakia"),
    c!("SI", "si", "+386", "Slovenia"),
    c!("SB", "sb", "+677", "Solomon Islands"),
    c!("SO", "so", "+252", "Somalia"),
    c!("ZA", "za", "+27", "South Africa"),
    c!("SS", "ss", "+211", "South Sudan"),
    c!("ES", "es", "+34", "Spain"),
    c!("LK", "lk", "+94", "Sri Lanka"),
    c!("SD", "sd", "+249", "Sudan"),
    c!("SR", "sr", "+597", "Suriname"),
    c!("SE", "se", "+46", "Sweden"),
    c!("CH", "ch", "+41", "Switzerland"),
    c!("SY", "sy", "+963", "Syria"),
    c!("TW", "tw", "+886", "Taiwan"),
    c!("TJ", "tj", "+992", "Tajikistan"),
    c!("TZ", "tz", "+255", "Tanzania"),
    c!("TH", "th", "+66", "Thailand"),
    c!("TL", "tl", "+670", "Timor-Leste"),
    c!("TG", "tg", "+228", "Togo"),
    c!("TO", "to", "+676", "Tonga"),
    c!("TT", "tt", "+1868", "Trinidad and Tobago"),
    c!("TN", "tn", "+216", "Tunisia"),
    c!("TR", "tr", "+90", "Turkey"),
    c!("TM", "tm", "+993", "Turkmenistan"),
    c!("TV", "tv", "+688", "Tuvalu"),
    c!("UG", "ug", "+256", "Uganda"),
    c!("UA", "ua", "+380", "Ukraine"),
    c!("AE", "ae", "+971", "United Arab Emirates"),
    c!("GB", "gb", "+44", "United Kingdom"),
    c!("US", "us", "+1", "United States"),
    c!("UY", "uy", "+598", "Uruguay"),
    c!("UZ", "uz", "+998", "Uzbekistan"),
    c!("VU", "vu", "+678", "Vanuatu"),
    c!("VA", "va", "+379", "Vatican City"),
    c!("VE", "ve", "+58", "Venezuela"),
    c!("VN", "vn", "+84", "Vietnam"),
    c!("YE", "ye", "+967", "Yemen"),
    c!("ZM", "zm", "+260", "Zambia"),
    c!("ZW", "zw", "+263", "Zimbabwe"),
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

/// Return the embedded official 4x3 SVG flag bytes for any ISO-3166 country in `COUNTRIES`.
#[cfg(test)]
pub fn flag_bytes(code: &str) -> Option<&'static [u8]> {
    COUNTRIES
        .iter()
        .find(|c| c.code.eq_ignore_ascii_case(code))
        .map(|c| c.flag_svg)
}

fn cached_flag_handle(code: &str) -> Option<svg::Handle> {
    let idx = COUNTRIES
        .iter()
        .position(|c| c.code.eq_ignore_ascii_case(code))?;
    let handles = FLAG_HANDLES.get_or_init(|| {
        COUNTRIES
            .iter()
            .map(|c| svg::Handle::from_memory(c.flag_svg))
            .collect()
    });
    Some(handles[idx].clone())
}

/// Render the official full-color 4x3 SVG flag for any country in `COUNTRIES` (zero letter-circle
/// fallbacks, zero network calls, static cached `svg::Handle`).
pub fn flag_icon<'a, Message: 'a>(country_code: &str, width: f32) -> Element<'a, Message> {
    let height = (width * 3.0 / 4.0).round();
    if let Some(handle) = cached_flag_handle(country_code) {
        svg(handle)
            .width(Length::Fixed(width))
            .height(Length::Fixed(height))
            .style(|_theme, _status| svg::Style { color: None })
            .into()
    } else {
        icon(Icon::Globe, height, Color::from_rgb(0.6, 0.65, 0.72))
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

        // Every single country must have a valid embedded 4x3 SVG flag (e.g. GH, GR, GD, EG, US)
        for country in COUNTRIES {
            let bytes = flag_bytes(country.code).expect("every country must have an SVG flag");
            let svg_str = std::str::from_utf8(bytes).expect("valid utf8 flag svg");
            assert!(
                svg_str.starts_with("<svg") && svg_str.ends_with("</svg>"),
                "malformed flag svg for {}",
                country.code
            );
        }
        assert!(flag_bytes("GH").is_some());
        assert!(flag_bytes("GR").is_some());
        assert!(flag_bytes("GD").is_some());
    }
}
