use iced::widget::{container, svg};
use iced::{Background, Border, Color, Element, Length, Shadow, Vector};

use crate::i18n::txt;
use crate::theme::{
    active_ui_font_semibold, avatar_style, category_ink_color, hero_avatar_style, parse_hex_color,
    sz, with_alpha, ThemeTokens,
};

/// An offline, zero-network bundled brand icon with its official accent hex color
/// and matching aliases.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrandIcon {
    pub id: &'static str,
    pub label: &'static str,
    pub color_hex: &'static str,
    /// Normalized alphanumeric substrings (len >= 3) that match anywhere in the normalized name.
    /// Longest alias match wins so e.g. `amazonaws` always beats `amazon`.
    pub aliases: &'static [&'static str],
    /// Short or ambiguous tokens that only match as whole words (split on non-alphanumeric).
    pub exact_tokens: &'static [&'static str],
    pub svg_bytes: &'static [u8],
}

impl BrandIcon {
    pub fn brand_color(&self, fallback: Color) -> Color {
        parse_hex_color(self.color_hex).unwrap_or(fallback)
    }
}

macro_rules! brand {
    ($id:literal, $label:literal, $hex:literal, $aliases:expr, $exact:expr, $svg:literal) => {
        BrandIcon {
            id: $id,
            label: $label,
            color_hex: $hex,
            aliases: $aliases,
            exact_tokens: $exact,
            svg_bytes: $svg.as_bytes(),
        }
    };
}

/// 76 curated offline brand icons across Tech & Dev, Social & Chat, Gaming, Finance & Crypto,
/// and Media & Productivity. All SVGs use `#ffffff` so Iced cleanly tints them for Dark & Light themes.
pub const BRAND_ICONS: &[BrandIcon] = &[
    // ============================ Tech & Dev (24) ============================
    brand!(
        "github",
        "GitHub",
        "#6E7681",
        &["github", "ghcr"],
        &["gh"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M12 2C6.48 2 2 6.58 2 12.23c0 4.52 2.87 8.35 6.84 9.7.5.1.68-.22.68-.49 0-.24-.01-1.04-.01-1.89-2.78.62-3.37-1.21-3.37-1.21-.45-1.18-1.11-1.49-1.11-1.49-.91-.64.07-.62.07-.62 1 .07 1.53 1.05 1.53 1.05.9 1.57 2.35 1.12 2.92.85.09-.66.35-1.12.64-1.38-2.22-.26-4.56-1.14-4.56-5.06 0-1.12.39-2.03 1.03-2.75-.1-.26-.45-1.3.1-2.71 0 0 .84-.27 2.75 1.05a9.35 9.35 0 0 1 5 0c1.91-1.32 2.75-1.05 2.75-1.05.55 1.41.2 2.45.1 2.71.64.72 1.03 1.63 1.03 2.75 0 3.93-2.34 4.8-4.57 5.05.36.32.68.94.68 1.9 0 1.37-.01 2.48-.01 2.82 0 .27.18.59.69.49A10.22 10.22 0 0 0 22 12.23C22 6.58 17.52 2 12 2Z"/></svg>"##
    ),
    brand!(
        "gitlab",
        "GitLab",
        "#FC6D26",
        &["gitlab"],
        &["gl"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M22.65 14.39 12 22.13 1.35 14.39a.84.84 0 0 1-.3-.94l1.22-3.78 2.44-7.51a.42.42 0 0 1 .82 0l2.44 7.51h8.06l2.44-7.51a.42.42 0 0 1 .82 0l2.44 7.51 1.22 3.78a.84.84 0 0 1-.3.94Z"/></svg>"##
    ),
    brand!(
        "google",
        "Google",
        "#4285F4",
        &["google", "googledrive", "gcp", "googlecloud"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M21.35 11.1h-9.17v2.73h6.51c-.33 3.81-3.5 5.44-6.5 5.44C8.36 19.27 5 16.25 5 12c0-4.1 3.2-7.27 7.2-7.27 3.09 0 4.9 1.97 4.9 1.97L19 4.72S16.56 2 12.1 2C6.42 2 2.03 6.8 2.03 12c0 5.05 4.13 10 10.22 10 5.35 0 9.25-3.67 9.25-9.09 0-1.15-.15-1.81-.15-1.81Z"/></svg>"##
    ),
    brand!(
        "gmail",
        "Gmail",
        "#EA4335",
        &["gmail", "googlemail"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="4.5" width="19" height="15" rx="2.5"/><path d="M3 6.5 12 13l9-6.5"/><path d="M7.5 10v9.5M16.5 10v9.5"/></svg>"##
    ),
    brand!(
        "microsoft",
        "Microsoft",
        "#00A4EF",
        &["microsoft", "msft", "azure", "onedrive", "office365"],
        &["ms"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><rect x="3" y="3" width="8.4" height="8.4" rx="1"/><rect x="12.6" y="3" width="8.4" height="8.4" rx="1"/><rect x="3" y="12.6" width="8.4" height="8.4" rx="1"/><rect x="12.6" y="12.6" width="8.4" height="8.4" rx="1"/></svg>"##
    ),
    brand!(
        "outlook",
        "Outlook",
        "#0078D4",
        &["outlook", "hotmail", "livecom", "msmail"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="5" width="19" height="14" rx="2.5"/><path d="m3.5 7 8.5 6 8.5-6"/><circle cx="12" cy="12" r="2.2" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "apple",
        "Apple",
        "#A1A1AA",
        &["apple", "appleid", "macbook", "appstore"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M16.36 12.7c-.02-2.1 1.72-3.12 1.8-3.17-.98-1.44-2.51-1.63-3.06-1.66-1.3-.13-2.54.77-3.2.77-.66 0-1.68-.75-2.76-.73-1.42.02-2.73.83-3.46 2.1-1.48 2.57-.38 6.37 1.06 8.45.7 1.02 1.54 2.16 2.64 2.12 1.06-.04 1.46-.68 2.74-.68 1.28 0 1.64.68 2.76.66 1.14-.02 1.86-1.03 2.56-2.06.81-1.18 1.14-2.33 1.16-2.39-.03-.01-2.22-.85-2.24-3.41ZM14.25 6.45c.58-.71.98-1.69.87-2.67-.84.03-1.87.56-2.47 1.27-.54.62-1.01 1.62-.89 2.58.94.07 1.9-.48 2.49-1.18Z"/></svg>"##
    ),
    brand!(
        "icloud",
        "iCloud",
        "#3693F3",
        &["icloud"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M6.8 19h10.8a4.4 4.4 0 0 0 .8-8.73A5.8 5.8 0 0 0 7.2 8.7 4.6 4.6 0 0 0 6.8 19Z"/></svg>"##
    ),
    brand!(
        "aws",
        "AWS",
        "#FF9900",
        &["amazonaws", "awscloud", "awsconsole", "amazonwebservices"],
        &["aws"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M6.5 14h11a3.5 3.5 0 0 0 .5-6.96A5 5 0 0 0 8.2 6.2 3.8 3.8 0 0 0 6.5 14Z"/><path d="M4.5 17.5c4.5 3 10.5 3 15 0"/><polyline points="16.5 16.5 19.8 17.4 18.6 20.5"/></svg>"##
    ),
    brand!(
        "cloudflare",
        "Cloudflare",
        "#F38020",
        &["cloudflare"],
        &["cf"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M16.9 17.5H6.2a3.7 3.7 0 0 1-.4-7.38 5.2 5.2 0 0 1 10.05-1.15A4.1 4.1 0 0 1 16.9 17.5Z"/><path d="M18.6 17.5h2.2a2.2 2.2 0 0 0 .1-4.4 2.7 2.7 0 0 0-2.7-2.2c-.3 0-.6.05-.85.15a5.2 5.2 0 0 1 1.25 6.45Z"/></svg>"##
    ),
    brand!(
        "docker",
        "Docker",
        "#2496ED",
        &["docker", "dockerhub"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><rect x="6" y="7" width="2.4" height="2.4" rx="0.4"/><rect x="9.1" y="7" width="2.4" height="2.4" rx="0.4"/><rect x="12.2" y="7" width="2.4" height="2.4" rx="0.4"/><rect x="9.1" y="4" width="2.4" height="2.4" rx="0.4"/><rect x="3" y="10" width="2.4" height="2.4" rx="0.4"/><rect x="6" y="10" width="2.4" height="2.4" rx="0.4"/><rect x="9.1" y="10" width="2.4" height="2.4" rx="0.4"/><rect x="12.2" y="10" width="2.4" height="2.4" rx="0.4"/><path d="M22 12.2c-.8-.6-2.1-.7-3.1-.4-.2-1.1-.9-2-1.8-2.6l-.4-.3-.3.4c-.6.9-.8 2.2-.3 3.2-.6.4-1.5.6-2.4.6H2.1c-.2 2.4.5 4.8 2.2 6.3 1.4 1.2 3.3 1.8 5.6 1.8 4.8 0 8.6-2.3 10.3-6.6.7 0 2.1 0 2.8-1.4l.1-.3-.1-.7Z"/></svg>"##
    ),
    brand!(
        "digitalocean",
        "DigitalOcean",
        "#0080FF",
        &["digitalocean"],
        &["do"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M12 3a9 9 0 0 1 0 18v-3.5a5.5 5.5 0 1 0-5.5-5.5H3A9 9 0 0 1 12 3Z"/><rect x="8.5" y="14" width="3.5" height="3.5" rx="0.4"/><rect x="5.7" y="16.8" width="2.8" height="2.8" rx="0.4"/><rect x="3.5" y="14.5" width="2.2" height="2.2" rx="0.3"/></svg>"##
    ),
    brand!(
        "vercel",
        "Vercel",
        "#8B949E",
        &["vercel", "zeit"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><polygon points="12 3.5 22 20.5 2 20.5"/></svg>"##
    ),
    brand!(
        "netlify",
        "Netlify",
        "#00C7B7",
        &["netlify"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><polygon points="12 2.5 21.5 12 12 21.5 2.5 12"/><path d="M8.5 15.5V9.5l7 5v-6"/></svg>"##
    ),
    brand!(
        "heroku",
        "Heroku",
        "#79589F",
        &["heroku"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="2.5" width="16" height="19" rx="2.5"/><path d="M8.5 17.5v-11M8.5 12.2c2.2-1.2 4.6-1.5 7-1.4v6.7"/><path d="M13.5 8.5 15.8 6"/></svg>"##
    ),
    brand!(
        "supabase",
        "Supabase",
        "#3ECF8E",
        &["supabase"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M13.3 21.2c-.6.7-1.8.3-1.8-.6v-7.1h8.1c1 0 1.6 1.2.9 2l-7.2 5.7Z"/><path d="M10.7 2.8c.6-.7 1.8-.3 1.8.6v7.1H4.4c-1 0-1.6-1.2-.9-2l7.2-5.7Z"/></svg>"##
    ),
    brand!(
        "openai",
        "OpenAI",
        "#10A37F",
        &["openai", "chatgpt"],
        &["gpt"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="7.5" r="4.2"/><circle cx="15.9" cy="9.8" r="4.2"/><circle cx="15.9" cy="14.2" r="4.2"/><circle cx="12" cy="16.5" r="4.2"/><circle cx="8.1" cy="14.2" r="4.2"/><circle cx="8.1" cy="9.8" r="4.2"/></svg>"##
    ),
    brand!(
        "deepseek",
        "DeepSeek",
        "#4D6BFE",
        &["deepseek"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M20.8 8.3c-.7-.3-1.6.1-2.3.7-.9-2.2-3.4-3.6-6.5-3.6-4.5 0-8.2 3.1-8.2 7.1 0 3.7 3.2 6.6 7.8 6.6 3.5 0 6.2-1.6 7.3-4.2.5-1.1 1.4-2.1 2.2-2.6.5-.3.6-1 .2-1.5-.3-.3-.9-.4-1.4-.3.8-.8 1.5-1.9.9-2.2ZM9.4 12.6a1.2 1.2 0 1 1 0-2.4 1.2 1.2 0 0 1 0 2.4Z"/></svg>"##
    ),
    brand!(
        "anthropic",
        "Anthropic",
        "#D97757",
        &["anthropic", "claude"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M13.8 4.5h2.8l5.2 15h-2.9l-5.1-15ZM7.3 4.5h3l5.1 15h-2.9l-1-3.2H6l-1 3.2H2.2l5.1-15Zm-.5 9.3h3.9L8.8 7.9l-2 5.9Z"/></svg>"##
    ),
    brand!(
        "linux",
        "Linux",
        "#FCC624",
        &["linux", "ubuntu", "archlinux", "fedora", "debian"],
        &["arch"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 3c-2.6 0-4.2 1.9-4.2 4.6 0 1.4-.8 2.8-1.6 4.5-1 2.1-.6 5.2 1.5 6.8 1.2.9 2.7 1.3 4.3 1.3s3.1-.4 4.3-1.3c2.1-1.6 2.5-4.7 1.5-6.8-.8-1.7-1.6-3.1-1.6-4.5C16.2 4.9 14.6 3 12 3Z"/><circle cx="10.3" cy="7.5" r="0.8" fill="#ffffff"/><circle cx="13.7" cy="7.5" r="0.8" fill="#ffffff"/><path d="M10.5 10.2 12 11.4l1.5-1.2"/></svg>"##
    ),
    brand!(
        "bitwarden",
        "Bitwarden",
        "#175DDC",
        &["bitwarden"],
        &["bw"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linejoin="round"><path d="M12 2.8 4.2 5.6v6.2c0 4.8 3.3 8.1 7.8 9.6 4.5-1.5 7.8-4.8 7.8-9.6V5.6L12 2.8Z"/><path d="M12 2.8v18.6c4.5-1.5 7.8-4.8 7.8-9.6V5.6L12 2.8Z" fill="#ffffff"/></svg>"##
    ),
    brand!(
        "authy",
        "Authy",
        "#EC1C24",
        &["authy", "twilio"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.5" stroke-linecap="round"><path d="M9.6 17.5a5.5 5.5 0 1 1 3.7-9.6"/><path d="M14.4 6.5a5.5 5.5 0 1 1-3.7 9.6"/></svg>"##
    ),
    brand!(
        "proton",
        "Proton",
        "#6D4AFF",
        &["proton", "protonmail", "protonvpn", "protonpass"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="4.5" width="18" height="15" rx="3"/><path d="m3.5 7.5 7.4 5.9a1.8 1.8 0 0 0 2.2 0l7.4-5.9"/><path d="M15.8 19.5V11"/></svg>"##
    ),
    brand!(
        "yahoo",
        "Yahoo",
        "#6001D2",
        &["yahoo", "ymail"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M3.2 5.5h3.5l3.2 6.8 3.2-6.8h3.4l-5.3 10.6V20H8.1v-3.9L3.2 5.5Zm14.4 9.5 1.4-9.5h3l-2.3 9.5h-2.1Zm.8 2a1.7 1.7 0 1 1 0 3.4 1.7 1.7 0 0 1 0-3.4Z"/></svg>"##
    ),

    // ============================ Social & Chat (15) ============================
    brand!(
        "discord",
        "Discord",
        "#5865F2",
        &["discord", "discordapp"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M19.54 5.4a16.5 16.5 0 0 0-4.1-1.27c-.18.32-.39.74-.53 1.08a15.3 15.3 0 0 0-5.82 0c-.14-.34-.35-.76-.53-1.08A16.5 16.5 0 0 0 4.46 5.4C1.87 9.28 1.17 13.06 1.52 16.8a16.7 16.7 0 0 0 5.03 2.55c.4-.56.76-1.15 1.07-1.78a10.8 10.8 0 0 1-1.69-.82l.41-.32a11.8 11.8 0 0 0 11.32 0l.41.32c-.54.32-1.1.6-1.69.82.31.63.67 1.22 1.07 1.78a16.6 16.6 0 0 0 5.03-2.55c.41-4.34-.7-8.08-2.94-11.4ZM8.68 14.5c-.98 0-1.79-.91-1.79-2.02s.79-2.03 1.79-2.03c1 0 1.8.92 1.79 2.03 0 1.11-.79 2.02-1.79 2.02Zm6.64 0c-.98 0-1.79-.91-1.79-2.02s.79-2.03 1.79-2.03c1 0 1.8.92 1.79 2.03 0 1.11-.79 2.02-1.79 2.02Z"/></svg>"##
    ),
    brand!(
        "instagram",
        "Instagram",
        "#E4405F",
        &["instagram", "insta"],
        &["ig"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><rect x="3" y="3" width="18" height="18" rx="5"/><circle cx="12" cy="12" r="4.2"/><circle cx="17.3" cy="6.7" r="1.1" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "facebook",
        "Facebook",
        "#1877F2",
        &["facebook", "messenger"],
        &["fb"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M14.2 21v-8.2h2.75l.42-3.2H14.2V7.55c0-.93.26-1.56 1.59-1.56h1.7V3.13A22.7 22.7 0 0 0 15 3c-2.46 0-4.14 1.5-4.14 4.26V9.6H8.1v3.2h2.76V21h3.34Z"/></svg>"##
    ),
    brand!(
        "x",
        "X / Twitter",
        "#8B949E",
        &["twitter", "xcom"],
        &["x"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M18.24 2.25h3.31l-7.23 8.26L22.8 21.75h-6.66l-5.21-6.82-5.97 6.82H1.65l7.73-8.84L1.25 2.25h6.83l4.71 6.23 5.45-6.23Zm-1.16 17.52h1.83L7.08 4.13H5.11l11.97 15.64Z"/></svg>"##
    ),
    brand!(
        "tiktok",
        "TikTok",
        "#EE1D52",
        &["tiktok"],
        &["tt"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M19.3 6.8a4.7 4.7 0 0 1-3.5-4.3h-3v12.9a2.5 2.5 0 1 1-2.5-2.6c.3 0 .6.05.9.16V9.8a5.6 5.6 0 1 0 4.6 5.5V9.1a7.6 7.6 0 0 0 4.4 1.4V7.4c-.3 0-.6-.2-.9-.6Z"/></svg>"##
    ),
    brand!(
        "reddit",
        "Reddit",
        "#FF4500",
        &["reddit"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="14" rx="7.8" ry="5.5"/><circle cx="4.5" cy="12" r="1.6"/><circle cx="19.5" cy="12" r="1.6"/><path d="M12 8.5 13.6 4l3.6.9"/><circle cx="18.5" cy="5.2" r="1.2" fill="#ffffff"/><circle cx="9.3" cy="13.2" r="1.1" fill="#ffffff"/><circle cx="14.7" cy="13.2" r="1.1" fill="#ffffff"/><path d="M9.4 16.4c1.5 1 3.7 1 5.2 0"/></svg>"##
    ),
    brand!(
        "telegram",
        "Telegram",
        "#26A5E4",
        &["telegram"],
        &["tg"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M21.4 4.3 2.8 11.4c-.8.3-.8 1.4.1 1.7l4.6 1.5 1.8 5.5c.2.7 1.1.9 1.6.4l2.6-2.5 4.9 3.6c.7.5 1.6.1 1.8-.7l2.9-15.2c.2-1-.8-1.8-1.7-1.4ZM9.6 14.3l8.6-6.2-6.8 7.5-.3 2.9-1.5-4.2Z"/></svg>"##
    ),
    brand!(
        "whatsapp",
        "WhatsApp",
        "#25D366",
        &["whatsapp"],
        &["wa"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2.8a9.2 9.2 0 0 0-7.9 13.9L3 21l4.4-1.1A9.2 9.2 0 1 0 12 2.8Z"/><path d="M9.2 8.7c-.3-.6-.6-.6-.9-.6-.3 0-.7.3-.9.7-.2.5-.3 1.4.3 2.6.8 1.4 2.1 2.7 3.7 3.4 1.2.5 2 .4 2.5.1.4-.2.8-.7.9-1.1.1-.3 0-.5-.2-.6l-1.5-.7c-.2-.1-.4-.1-.6.1l-.5.6c-.1.2-.3.2-.6.1a6.4 6.4 0 0 1-2.6-2.3c-.1-.2-.1-.4.1-.6l.4-.5c.2-.2.2-.4.1-.6l-.9-1.6Z" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "snapchat",
        "Snapchat",
        "#FFFC00",
        &["snapchat"],
        &["snap"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M12 3c-3.1 0-5.2 2.1-5.2 5.3v1.9c-.6.2-1.4-.1-1.8.4-.4.4-.1 1 .4 1.2.6.2 1.2.4 1.2.9 0 .9-1.5 2.4-3.3 3-.5.2-.7.7-.4 1.1.5.7 1.8.9 2.6 1.1.2.6.4 1.2.9 1.3.8.1 1.6-.3 2.7-.3 1.1 0 1.6.9 2.9.9s1.8-.9 2.9-.9c1.1 0 1.9.4 2.7.3.5-.1.7-.7.9-1.3.8-.2 2.1-.4 2.6-1.1.3-.4.1-.9-.4-1.1-1.8-.6-3.3-2.1-3.3-3 0-.5.6-.7 1.2-.9.5-.2.8-.8.4-1.2-.4-.5-1.2-.2-1.8-.4V8.3C17.2 5.1 15.1 3 12 3Z"/></svg>"##
    ),
    brand!(
        "linkedin",
        "LinkedIn",
        "#0A66C2",
        &["linkedin"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><circle cx="6.2" cy="6.2" r="2"/><rect x="4.4" y="9.8" width="3.6" height="10.2" rx="0.6"/><path d="M10.4 9.8h3.4v1.4h.05c.48-.9 1.64-1.85 3.38-1.85 3.6 0 4.27 2.37 4.27 5.45V20h-3.6v-4.6c0-1.1-.02-2.52-1.54-2.52-1.54 0-1.78 1.2-1.78 2.44V20H10.4V9.8Z"/></svg>"##
    ),
    brand!(
        "twitch",
        "Twitch",
        "#9146FF",
        &["twitch"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M4.2 2.5 2.5 6.3v13.2h4.4V22l2.9-2.5h3.5l6.2-6.2V2.5H4.2Zm13.4 9.9-2.8 2.8h-4.4l-2.4 2.1v-2.1H5.1V4.4h12.5v8Z"/><rect x="13.8" y="6.8" width="1.9" height="4.8" rx="0.4"/><rect x="9.5" y="6.8" width="1.9" height="4.8" rx="0.4"/></svg>"##
    ),
    brand!(
        "youtube",
        "YouTube",
        "#FF0000",
        &["youtube", "youtu"],
        &["yt"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M21.8 7.5a2.8 2.8 0 0 0-2-2C18 5 12 5 12 5s-6 0-7.8.5a2.8 2.8 0 0 0-2 2C1.7 9.3 1.7 12 1.7 12s0 2.7.5 4.5a2.8 2.8 0 0 0 2 2C6 19 12 19 12 19s6 0 7.8-.5a2.8 2.8 0 0 0 2-2c.5-1.8.5-4.5.5-4.5s0-2.7-.5-4.5ZM9.8 15.1V8.9L15.4 12l-5.6 3.1Z"/></svg>"##
    ),
    brand!(
        "pinterest",
        "Pinterest",
        "#E60023",
        &["pinterest"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M12.2 2.5C6.9 2.5 4 6.2 4 9.9c0 2.1 1.1 4 2.8 4.7.3.1.5 0 .6-.3l.4-1.5c.1-.3 0-.4-.2-.7-.5-.6-.9-1.4-.9-2.5 0-2.4 1.8-4.6 4.8-4.6 2.6 0 4.3 1.6 4.3 3.9 0 2.6-1.3 4.5-3 4.5-1 0-1.7-.8-1.5-1.8.3-1.2.8-2.4.8-3.3 0-.8-.4-1.4-1.3-1.4-1 0-1.8 1-1.8 2.4 0 .9.3 1.5.3 1.5L7.9 17c-.4 1.7-.1 3.8 0 4 .1.1.2.1.3 0 .1-.2 1.8-2.3 2.3-4.2l.8-3.1c.4.8 1.6 1.5 2.9 1.5 3.8 0 6.4-3.4 6.4-7.6 0-3.3-2.9-5.1-8.4-5.1Z"/></svg>"##
    ),
    brand!(
        "threads",
        "Threads",
        "#9CA3AF",
        &["threads"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M19.2 10.6A7.6 7.6 0 0 0 12 4.2c-4.5 0-7.8 3.2-7.8 7.8s3.3 7.8 7.9 7.8c2.9 0 5.3-1.2 6.6-3.1"/><path d="M15.4 12.2c0-2.1-1.4-3.5-3.4-3.5-1.8 0-3.1 1.2-3.1 2.9 0 1.6 1.2 2.7 2.9 2.7 2.4 0 3.6-1.5 3.6-3.5 0-1.2-.5-2.6-1.7-3.4"/><path d="M15.4 11.4c1.7.4 3.4 1.5 3.4 3.5 0 2.5-2.2 4.3-6.1 4.3"/></svg>"##
    ),
    brand!(
        "signal",
        "Signal",
        "#3A76F0",
        &["signalapp"],
        &["signal"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9.2" stroke-dasharray="3.2 2.4"/><path d="M12 6.2a5.8 5.8 0 0 0-5 8.8l-.7 2.8 2.8-.7a5.8 5.8 0 1 0 2.9-10.9Z" fill="#ffffff" stroke="none"/></svg>"##
    ),

    // ============================ Gaming (12) ============================
    brand!(
        "steam",
        "Steam",
        "#1B8AE6",
        &["steam", "steampowered", "valve"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="15.4" cy="8.6" r="3.6"/><circle cx="15.4" cy="8.6" r="1.4" fill="#ffffff" stroke="none"/><circle cx="8.6" cy="16.4" r="3"/><path d="M12.3 10.6 9.6 13.7"/><path d="M3 13.6 7.4 15.6"/><path d="M15.4 12.2 11.4 16.9"/></svg>"##
    ),
    brand!(
        "roblox",
        "Roblox",
        "#E2231A",
        &["roblox"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path fill-rule="evenodd" d="M6.4 2.5 21.5 6.4 17.6 21.5 2.5 17.6 6.4 2.5Zm4.5 7.4-1 3.9 3.9 1 1-3.9-3.9-1Z"/></svg>"##
    ),
    brand!(
        "epicgames",
        "Epic Games",
        "#94A3B8",
        &["epicgames", "fortnite", "unrealengine"],
        &["epic"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M5 3.5h14v13.2L12 21l-7-4.3V3.5Z"/><path d="M9.5 8h5M9.5 11.5h4M9.5 15h5M9.5 8v7"/></svg>"##
    ),
    brand!(
        "playstation",
        "PlayStation",
        "#0070D1",
        &["playstation", "sonypsn"],
        &["psn", "ps5", "ps4"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M9.6 4.2v15.4l2.7.9V8.5c0-.8.4-1.2 1-.9.7.3 1 1 1 1.9v4.1c2.4 1.1 4.2-.1 4.2-2.9 0-2.6-1.4-4.1-4.3-5.1L9.6 4.2Z"/><path d="M3.2 16.9c-1.1.7-.9 1.9.7 2.4 1.7.5 3.7.4 5.2-.3v-2.1l-2.6.9c-.8.3-1.4.1-1.3-.3.1-.3.6-.6 1.3-.8l2.6-.9v-2.2l-5.9 3.3ZM20.8 15.8c-1.4-.5-3.2-.6-4.7-.1l-3.3 1.2v2.1l4.4-1.6c.8-.3 1.4-.1 1.3.3-.1.3-.6.6-1.3.8l-4.4 1.5v2l6.8-2.4c2.1-.8 2.6-3.2 1.2-3.8Z"/></svg>"##
    ),
    brand!(
        "xbox",
        "Xbox",
        "#107C10",
        &["xbox", "gamepass"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><path d="M6.4 6.7c3.6 1.8 7.6 5.6 10.6 10.7"/><path d="M17.6 6.7c-3.6 1.8-7.6 5.6-10.6 10.7"/></svg>"##
    ),
    brand!(
        "nintendo",
        "Nintendo",
        "#E60012",
        &["nintendo", "switch"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M10.2 3.5H7.6A4.1 4.1 0 0 0 3.5 7.6v8.8a4.1 4.1 0 0 0 4.1 4.1h2.6V3.5Z"/><path d="M13.8 3.5h2.6a4.1 4.1 0 0 1 4.1 4.1v8.8a4.1 4.1 0 0 1-4.1 4.1h-2.6V3.5Z" fill="#ffffff"/><circle cx="7" cy="9" r="1.3" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "riotgames",
        "Riot Games",
        "#EB0029",
        &["riotgames", "valorant", "leagueoflegends"],
        &["riot", "lol"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M12.7 3.2 3 7.6l2.4 9 2.4-.3-.9-5.9 1-.3 1.4 6.1 2.6-.3-.5-6.9 1-.3.8 7.1 2.6-.3.3-7.6 1-.3-.2 7.8 2.9-.3 1.2-7.3-8.3-4.6Z"/><polygon points="7 18.8 18.7 17.5 18 20.8 7.6 20.2"/></svg>"##
    ),
    brand!(
        "ea",
        "EA",
        "#FF4747",
        &["electronicarts", "easports", "origin"],
        &["ea"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 16.5h6.5M5.5 12h5.5M7 7.5h6.5"/><path d="M12.5 16.5 17 7.5l3 9M14.2 13.5h4.6"/></svg>"##
    ),
    brand!(
        "ubisoft",
        "Ubisoft",
        "#0070FF",
        &["ubisoft", "uplay"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round"><path d="M12 3a9 9 0 1 1-7.8 4.5"/><path d="M7.8 15.8A5.6 5.6 0 1 1 16.5 11"/><circle cx="12" cy="12.5" r="2.2"/></svg>"##
    ),
    brand!(
        "minecraft",
        "Minecraft",
        "#52A535",
        &["minecraft", "mojang"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linejoin="round"><rect x="3.5" y="3.5" width="17" height="17" rx="2"/><rect x="6.8" y="7.2" width="3.4" height="3.4" fill="#ffffff" stroke="none"/><rect x="13.8" y="7.2" width="3.4" height="3.4" fill="#ffffff" stroke="none"/><path d="M10.2 10.6h3.6v3h2v4h-2.4v-2h-2.8v2H8.2v-4h2v-3Z" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "chess",
        "Chess.com",
        "#81B64C",
        &["chesscom", "chess", "lichess"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><circle cx="12" cy="6.4" r="3.4"/><path d="M8.6 10.5h6.8c.5 0 .8.6.5 1.1-.4.7-1 1.1-1.6 1.3.7 2.2 1.8 3.9 3 5.1H6.7c1.2-1.2 2.3-2.9 3-5.1-.6-.2-1.2-.6-1.6-1.3-.3-.5 0-1.1.5-1.1Z"/><rect x="5.5" y="18.6" width="13" height="2.4" rx="1"/></svg>"##
    ),
    brand!(
        "battlenet",
        "Battle.net",
        "#00AEFF",
        &["battlenet", "blizzard", "overwatch", "worldofwarcraft"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round"><ellipse cx="12" cy="12" rx="9" ry="4.2" transform="rotate(-30 12 12)"/><ellipse cx="12" cy="12" rx="9" ry="4.2" transform="rotate(30 12 12)"/><ellipse cx="12" cy="12" rx="9" ry="4.2" transform="rotate(90 12 12)"/><circle cx="12" cy="12" r="2" fill="#ffffff" stroke="none"/></svg>"##
    ),

    // ============================ Finance & Crypto (16) ============================
    brand!(
        "amazon",
        "Amazon",
        "#FF9900",
        &["amazon", "primevideo"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M9 8.2c.8-1 2-1.4 3.4-1.4 2 0 3.2 1 3.2 2.9v4.8"/><path d="M15.6 11.4c-3.8 0-6.2.8-6.2 2.6 0 1.3 1.1 2.1 2.6 2.1 1.7 0 2.9-.9 3.6-2.1"/><path d="M4.5 18.2c4.4 2.7 10.6 2.7 15 0"/><polyline points="17 17.3 19.8 18 18.8 20.6"/></svg>"##
    ),
    brand!(
        "paypal",
        "PayPal",
        "#0070BA",
        &["paypal"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 19.5 10 5h5.2c2.4 0 3.8 1.2 3.4 3.5-.4 2.4-2.1 3.6-4.7 3.6h-2.6"/><path d="M5.2 21 7.6 7.5h4.8c2.2 0 3.4 1.1 3.1 3.2-.4 2.2-1.9 3.3-4.3 3.3H8.8"/></svg>"##
    ),
    brand!(
        "stripe",
        "Stripe",
        "#635BFF",
        &["stripe"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M11.3 8.8c0-.8.7-1.1 1.7-1.1 1.6 0 3.5.5 5 1.3V4.4c-1.7-.7-3.3-1-5-1-4.1 0-6.8 2.1-6.8 5.7 0 5.5 7.6 4.6 7.6 7 0 .9-.8 1.2-1.9 1.2-1.7 0-3.8-.7-5.5-1.7v4.7c1.9.8 3.8 1.2 5.5 1.2 4.2 0 7.1-2.1 7.1-5.7 0-5.9-7.7-4.9-7.7-7Z"/></svg>"##
    ),
    brand!(
        "visa",
        "Visa",
        "#2563EB",
        &["visacard"],
        &["visa"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M3 6.5h4.3l3.1 11h3.1l5.5-11h-3.6l-3.4 7.7-1.9-7.7H3Z"/><path d="M2.2 6.5 5.4 8l.7-1.5H2.2Z"/></svg>"##
    ),
    brand!(
        "mastercard",
        "Mastercard",
        "#EB001B",
        &["mastercard"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1"><circle cx="9.2" cy="12" r="5.6" fill="#ffffff" fill-opacity="0.35"/><circle cx="14.8" cy="12" r="5.6"/></svg>"##
    ),
    brand!(
        "binance",
        "Binance",
        "#F3BA2F",
        &["binance"],
        &["bnb"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><polygon points="12 2.5 17.2 7.7 15.2 9.7 12 6.5 8.8 9.7 6.8 7.7"/><polygon points="12 21.5 6.8 16.3 8.8 14.3 12 17.5 15.2 14.3 17.2 16.3"/><polygon points="4.5 10 6.5 12 4.5 14 2.5 12"/><polygon points="19.5 10 21.5 12 19.5 14 17.5 12"/><polygon points="12 9.6 14.4 12 12 14.4 9.6 12"/></svg>"##
    ),
    brand!(
        "bybit",
        "Bybit",
        "#F7A600",
        &["bybit"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M4.2 5.2h6.2c2.5 0 4.1 1.3 4.1 3.4 0 1.4-.8 2.5-2 2.9 1.5.4 2.4 1.6 2.4 3.3 0 2.4-1.8 4-4.5 4H4.2V5.2Zm3 5.2h2.7c1 0 1.6-.5 1.6-1.4 0-.9-.6-1.3-1.6-1.3H7.2v2.7Zm0 5.9h3c1.1 0 1.8-.6 1.8-1.6 0-1-.7-1.6-1.8-1.6h-3v3.2Z"/><rect x="16.8" y="4.5" width="3" height="10.2" rx="1"/></svg>"##
    ),
    brand!(
        "coinbase",
        "Coinbase",
        "#0052FF",
        &["coinbase"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="3.6" stroke-linecap="round"><path d="M17.8 7.5a7.2 7.2 0 1 0 0 9"/></svg>"##
    ),
    brand!(
        "metamask",
        "MetaMask",
        "#E2761B",
        &["metamask"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round"><polygon points="4.2 3.5 10.2 8 13.8 8 19.8 3.5 18.6 10.6 20.5 13.8 15.8 18.5 12 20.5 8.2 18.5 3.5 13.8 5.4 10.6"/><path d="M8.5 12.2 10.5 13.4M15.5 12.2 13.5 13.4M10 17l2 1 2-1"/></svg>"##
    ),
    brand!(
        "wise",
        "Wise",
        "#9FE870",
        &["transferwise"],
        &["wise"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M7.6 4.2h12.6L14 19.8h-3.6l4.8-12.4H9.9l2.1 2.7-4.8 4.4H11l-1 2.5H3.8l4.7-4.5-3.2-3.8 2.3-4.5Z"/></svg>"##
    ),
    brand!(
        "revolut",
        "Revolut",
        "#5B6CF9",
        &["revolut"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><rect x="5" y="7.5" width="3.4" height="13" rx="0.6"/><path d="M5 3.5h8.7c3.2 0 5.3 1.8 5.3 4.8 0 2.4-1.4 4.1-3.7 4.6l4.1 7.6h-3.9l-3.7-7.1H9.7v-3h3.6c1.4 0 2.3-.7 2.3-2 0-1.2-.9-1.9-2.3-1.9H5v-3Z"/></svg>"##
    ),
    brand!(
        "vodafone",
        "Vodafone",
        "#E60000",
        &["vodafone"],
        &["vf"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2"><circle cx="12" cy="12" r="9"/><path d="M12.3 16.5a4.2 4.2 0 1 1 2.8-7.3c-1.5.4-2.1 1.4-2.1 2.5a3.2 3.2 0 1 1-.7 4.8Z" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "bitcoin",
        "Bitcoin",
        "#F7931A",
        &["bitcoin"],
        &["btc"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M7.5 5.5h5.8a3.1 3.1 0 0 1 0 6.2H7.5V5.5Z"/><path d="M7.5 11.7h6.6a3.4 3.4 0 0 1 0 6.8H7.5v-6.8Z"/><path d="M10 3v2.5M13.5 3v2.5M10 18.5V21M13.5 18.5V21"/></svg>"##
    ),
    brand!(
        "ethereum",
        "Ethereum",
        "#627EEA",
        &["ethereum"],
        &["eth"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><polygon points="12 2.4 6.2 12.1 12 15.5 17.8 12.1"/><polygon points="12 17 6.2 13.6 12 21.6 17.8 13.6" fill-opacity="0.82"/></svg>"##
    ),
    brand!(
        "okx",
        "OKX",
        "#94A3B8",
        &["okex"],
        &["okx"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><rect x="3.5" y="3.5" width="5.2" height="5.2" rx="1"/><rect x="15.3" y="3.5" width="5.2" height="5.2" rx="1"/><rect x="9.4" y="9.4" width="5.2" height="5.2" rx="1"/><rect x="3.5" y="15.3" width="5.2" height="5.2" rx="1"/><rect x="15.3" y="15.3" width="5.2" height="5.2" rx="1"/></svg>"##
    ),
    brand!(
        "kraken",
        "Kraken",
        "#5741D9",
        &["kraken"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 19v-7.2a7 7 0 0 1 14 0V19"/><path d="M9.2 19v-5.6a2.8 2.8 0 0 1 5.6 0V19"/><path d="M12 19v-4.2"/></svg>"##
    ),

    // ============================ Media & Productivity (14) ============================
    brand!(
        "spotify",
        "Spotify",
        "#1DB954",
        &["spotify"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round"><circle cx="12" cy="12" r="9.2"/><path d="M7.4 9.6c3-.9 6.6-.7 9.4.8"/><path d="M8.1 12.8c2.5-.7 5.4-.5 7.8.7"/><path d="M9 15.8c2-.5 4.2-.4 6 .6"/></svg>"##
    ),
    brand!(
        "netflix",
        "Netflix",
        "#E50914",
        &["netflix"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M6.2 3h3.4l4.8 11.8V3h3.4v18h-3.4L9.6 9.2V21H6.2V3Z"/></svg>"##
    ),
    brand!(
        "disneyplus",
        "Disney+",
        "#2563EB",
        &["disneyplus", "disney"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.1" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 15.2c3.2-6.4 10.6-9.5 16.4-6.4"/><path d="M6.5 12v7M6.5 12h2.2c2.4 0 3.8 1.4 3.8 3.5S11.1 19 8.7 19H6.5"/><path d="M18 11.5v5M15.5 14h5"/></svg>"##
    ),
    brand!(
        "notion",
        "Notion",
        "#9CA3AF",
        &["notion"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="3.5" width="16" height="17" rx="2.5"/><path d="M9 16.2V8.2l6 8V8.2"/></svg>"##
    ),
    brand!(
        "figma",
        "Figma",
        "#A259FF",
        &["figma"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2"><path d="M9.5 3h2.5v5.8H9.5a2.9 2.9 0 0 1 0-5.8Z"/><path d="M12 3h2.5a2.9 2.9 0 0 1 0 5.8H12V3Z"/><path d="M9.5 8.8H12v5.8H9.5a2.9 2.9 0 0 1 0-5.8Z"/><circle cx="14.9" cy="11.7" r="2.9"/><path d="M9.5 14.6H12v3.2a2.9 2.9 0 1 1-2.5-3.2Z"/></svg>"##
    ),
    brand!(
        "slack",
        "Slack",
        "#E01E5A",
        &["slack"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><rect x="13" y="3" width="3" height="7" rx="1.5"/><rect x="8" y="14" width="3" height="7" rx="1.5"/><rect x="3" y="8" width="7" height="3" rx="1.5"/><rect x="14" y="13" width="7" height="3" rx="1.5"/><circle cx="9.5" cy="5.5" r="1.6"/><circle cx="18.5" cy="9.5" r="1.6"/><circle cx="14.5" cy="18.5" r="1.6"/><circle cx="5.5" cy="14.5" r="1.6"/></svg>"##
    ),
    brand!(
        "zoom",
        "Zoom",
        "#0B5CFF",
        &["zoomus", "zoomvideo"],
        &["zoom"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><rect x="2.5" y="6.8" width="13.5" height="10.4" rx="2.6"/><polygon points="17.2 10.3 21.8 7.5 21.8 16.5 17.2 13.7"/></svg>"##
    ),
    brand!(
        "dropbox",
        "Dropbox",
        "#0061FF",
        &["dropbox"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><polygon points="7.5 3.5 2.5 6.8 7.5 10.1 12 6.8"/><polygon points="16.5 3.5 12 6.8 16.5 10.1 21.5 6.8"/><polygon points="2.5 13.4 7.5 16.7 12 13.4 7.5 10.1"/><polygon points="16.5 10.1 12 13.4 16.5 16.7 21.5 13.4"/><polygon points="7.5 18 12 20.8 16.5 18 12 15.1"/></svg>"##
    ),
    brand!(
        "mega",
        "Mega",
        "#D9272E",
        &["meganz", "megadrive"],
        &["mega"],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2"><circle cx="12" cy="12" r="9.2"/><path d="M7.6 15.8V8.5l4.4 4.2 4.4-4.2v7.3" stroke-linecap="round" stroke-linejoin="round"/></svg>"##
    ),
    brand!(
        "adobe",
        "Adobe",
        "#FF0000",
        &["adobe", "photoshop", "creativecloud"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><polygon points="14.5 3.5 21 3.5 21 20.5"/><polygon points="9.5 3.5 3 3.5 3 20.5"/><polygon points="12 10 16.2 20.5 13.4 20.5 12.1 17.2 9.4 17.2"/></svg>"##
    ),
    brand!(
        "canva",
        "Canva",
        "#00C4CC",
        &["canva"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2.4" stroke-linecap="round"><circle cx="12" cy="12" r="9.2" stroke-width="1.8"/><path d="M15.4 9.2a4.3 4.3 0 1 0 .2 5.6"/></svg>"##
    ),
    brand!(
        "trello",
        "Trello",
        "#0079BF",
        &["trello"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2"><rect x="3.5" y="3.5" width="17" height="17" rx="2.6"/><rect x="6.8" y="6.8" width="4" height="10" rx="1" fill="#ffffff" stroke="none"/><rect x="13.2" y="6.8" width="4" height="6.4" rx="1" fill="#ffffff" stroke="none"/></svg>"##
    ),
    brand!(
        "jira",
        "Jira",
        "#0052CC",
        &["jira", "atlassian"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#ffffff"><path d="M12.2 3 21 11.8a1 1 0 0 1 0 1.4l-5.6 5.6-3.2-3.2 4.1-4.1-4.1-4.1L12.2 3Z"/><path d="M7.6 7.6 14 14l-3.2 3.2-6.4-6.4a1 1 0 0 1 0-1.4l3.2-1.8Z" fill-opacity="0.78"/></svg>"##
    ),
    brand!(
        "obsidian",
        "Obsidian",
        "#7C3AED",
        &["obsidian"],
        &[],
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#ffffff" stroke-width="2" stroke-linejoin="round"><polygon points="12.6 2.6 6.2 7.4 5 15.8 11.4 21.4 18.8 16.8 17.8 7.8"/><path d="M12.6 2.6 10.6 11.2 11.4 21.4M10.6 11.2 18.8 16.8M6.2 7.4l4.4 3.8"/></svg>"##
    ),
];

/// Look up a bundled brand icon by its exact canonical ID (case-insensitive).
pub fn find_brand_by_id(id: &str) -> Option<&'static BrandIcon> {
    let trimmed = id.trim();
    if trimmed.is_empty() {
        return None;
    }
    BRAND_ICONS
        .iter()
        .find(|b| b.id.eq_ignore_ascii_case(trimmed))
}

/// Filter bundled brand icons by user search query (matches label, id, or aliases).
pub fn search_brand_icons(query: &str) -> Vec<&'static BrandIcon> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return BRAND_ICONS.iter().collect();
    }
    let compact_q: String = q.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    BRAND_ICONS
        .iter()
        .filter(|b| {
            b.label.to_ascii_lowercase().contains(&q)
                || b.id.contains(&q)
                || (!compact_q.is_empty()
                    && (b.aliases.iter().any(|a| a.contains(&compact_q))
                        || b.exact_tokens.iter().any(|t| t.contains(&compact_q))))
        })
        .collect()
}

/// Smart, 100% offline brand icon matcher.
/// 1. If `custom_icon` is set and matches a bundled brand ID, returns it immediately.
/// 2. Otherwise normalizes `service` (lowercasing, stripping punctuation/spaces/parens) and
///    picks the most specific alias/token match so e.g. `amazonAWS` resolves to AWS while
///    `amazon` resolves to Amazon, and short tokens like `x`/`ea` never falsely match inside words.
/// 3. Returns `None` when no brand matches so callers fall back to a stylized letter monogram.
pub fn resolve_brand_icon(
    service: &str,
    custom_icon: Option<&str>,
) -> Option<&'static BrandIcon> {
    if let Some(custom) = custom_icon {
        if let Some(found) = find_brand_by_id(custom) {
            return Some(found);
        }
    }

    let trimmed = service.trim();
    if trimmed.is_empty() {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();
    let compact: String = lower
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();
    if compact.is_empty() {
        return None;
    }
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();

    let mut best: Option<(usize, &'static BrandIcon)> = None;

    for brand in BRAND_ICONS {
        let mut score: usize = 0;

        // Exact ID match on full compact string gets highest priority
        if compact == brand.id {
            score = score.max(1000 + brand.id.len());
        }

        // Substring match against canonical aliases (longer alias = strictly higher specificity)
        for &alias in brand.aliases {
            if compact == alias {
                score = score.max(900 + alias.len());
            } else if compact.contains(alias) {
                // Slight bonus when the alias aligns with a whole word token
                let token_bonus = if tokens.contains(&alias) { 50 } else { 0 };
                score = score.max(100 + token_bonus + alias.len() * 10);
            }
        }

        // Whole-token match for short or potentially ambiguous tokens (e.g. "x", "ea", "aws", "mega")
        for &tok in brand.exact_tokens {
            if compact == tok {
                score = score.max(850 + tok.len());
            } else if tokens.contains(&tok) {
                score = score.max(120 + tok.len() * 10);
            }
        }

        if score > 0 && best.map(|(best_s, _)| score > best_s).unwrap_or(true) {
            best = Some((score, brand));
        }
    }

    best.map(|(_, b)| b)
}

/// Render a crisp SVG glyph for a bundled brand icon tinted to `color`.
pub fn brand_svg<'a, Message: 'a>(
    brand: &'static BrandIcon,
    size: f32,
    color: Color,
) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(brand.svg_bytes))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
        .into()
}

/// Rounded square avatar container for a matched brand icon, adapting cleanly to Dark & Light themes.
fn brand_avatar_container_style(
    ink: Color,
    radius: f32,
    hero: bool,
    tokens: ThemeTokens,
) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| {
        let bg_alpha = if tokens.is_light {
            if hero { 0.16 } else { 0.14 }
        } else if hero {
            0.22
        } else {
            0.20
        };
        let border_alpha = if tokens.is_light {
            if hero { 0.42 } else { 0.34 }
        } else if hero {
            0.48
        } else {
            0.40
        };
        container::Style {
            background: Some(Background::Color(with_alpha(ink, bg_alpha))),
            border: Border {
                color: with_alpha(ink, border_alpha),
                width: if hero { 1.25 } else { 1.0 },
                radius: radius.into(),
            },
            shadow: if hero {
                Shadow {
                    color: with_alpha(ink, if tokens.is_light { 0.18 } else { 0.28 }),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 16.0,
                }
            } else {
                Shadow::default()
            },
            text_color: Some(ink),
            ..Default::default()
        }
    }
}

/// Unified account avatar widget:
/// - Renders the matched/overridden offline vector brand logo with adaptive brand-tinted container.
/// - Gracefully falls back to the stylized letter monogram avatar when no brand matches.
pub fn service_avatar<'a, Message: 'a>(
    service: &str,
    custom_icon: Option<&str>,
    size: f32,
    fallback_ink: Color,
    hero: bool,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    if let Some(brand) = resolve_brand_icon(service, custom_icon) {
        let raw_color = brand.brand_color(fallback_ink);
        let ink = category_ink_color(raw_color, tokens);
        let glyph_size = (size * 0.56).max(12.0);
        let radius = if hero {
            15.0
        } else {
            (size * 0.28).clamp(6.0, 12.0)
        };
        return container(brand_svg(brand, glyph_size, ink))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(brand_avatar_container_style(ink, radius, hero, tokens))
            .into();
    }

    let bold = active_ui_font_semibold();
    let initial = service
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let font_size = sz((size * 0.42).clamp(10.5, 22.0));

    let base = container(txt(initial).size(font_size).font(bold).color(fallback_ink))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .center_x(Length::Fixed(size))
        .center_y(Length::Fixed(size));

    if hero {
        base.style(hero_avatar_style(fallback_ink)).into()
    } else {
        base.style(avatar_style(fallback_ink)).into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brand_registry_has_at_least_65_unique_valid_svgs() {
        assert!(
            BRAND_ICONS.len() >= 65,
            "expected >= 65 bundled brands, got {}",
            BRAND_ICONS.len()
        );
        let mut seen = std::collections::HashSet::new();
        for b in BRAND_ICONS {
            assert!(seen.insert(b.id), "duplicate brand id: {}", b.id);
            assert!(
                parse_hex_color(b.color_hex).is_some(),
                "invalid hex for {}: {}",
                b.id,
                b.color_hex
            );
            let s = std::str::from_utf8(b.svg_bytes).expect("utf8 svg");
            assert!(
                s.starts_with("<svg ") && s.ends_with("</svg>"),
                "malformed svg wrapper for {}",
                b.id
            );
        }
    }

    #[test]
    fn resolve_brand_icon_matches_aliases_and_disambiguates_aws_vs_amazon() {
        assert_eq!(resolve_brand_icon("amazonAWS", None).map(|b| b.id), Some("aws"));
        assert_eq!(resolve_brand_icon("AWS Console", None).map(|b| b.id), Some("aws"));
        assert_eq!(resolve_brand_icon("amazon", None).map(|b| b.id), Some("amazon"));
        assert_eq!(resolve_brand_icon("Amazon Shopping", None).map(|b| b.id), Some("amazon"));

        assert_eq!(resolve_brand_icon("chess.com(S)", None).map(|b| b.id), Some("chess"));
        assert_eq!(resolve_brand_icon("chess no.rythm", None).map(|b| b.id), Some("chess"));
        assert_eq!(resolve_brand_icon("Discord (Legacy)", None).map(|b| b.id), Some("discord"));
        assert_eq!(resolve_brand_icon("ByBit", None).map(|b| b.id), Some("bybit"));
        assert_eq!(resolve_brand_icon("Vodafone", None).map(|b| b.id), Some("vodafone"));
        assert_eq!(resolve_brand_icon("Ana Vodafone", None).map(|b| b.id), Some("vodafone"));
        assert_eq!(resolve_brand_icon("DeepSeek", None).map(|b| b.id), Some("deepseek"));
        assert_eq!(resolve_brand_icon("authy", None).map(|b| b.id), Some("authy"));
        assert_eq!(resolve_brand_icon("Gmail Personal", None).map(|b| b.id), Some("gmail"));
        assert_eq!(resolve_brand_icon("Google Workspace", None).map(|b| b.id), Some("google"));
        assert_eq!(resolve_brand_icon("X (Twitter)", None).map(|b| b.id), Some("x"));
        assert_eq!(resolve_brand_icon("EA Sports", None).map(|b| b.id), Some("ea"));
    }

    #[test]
    fn resolve_brand_icon_avoids_false_positives_and_respects_custom_override() {
        // Short tokens ("x", "ea", "mega", "wise") must not match inside unrelated words
        assert_eq!(resolve_brand_icon("FullMeta", None), None);
        assert_eq!(resolve_brand_icon("No.rythm", None), None);
        assert_eq!(resolve_brand_icon("Omega Corp", None), None);
        assert_eq!(resolve_brand_icon("Clockwise", None), None);
        assert_eq!(resolve_brand_icon("DreamBox", None), None);
        assert_eq!(resolve_brand_icon("", None), None);

        // Explicit custom icon overrides auto-matching (even on custom nicknames)
        assert_eq!(
            resolve_brand_icon("FullMeta", Some("chess")).map(|b| b.id),
            Some("chess")
        );
        assert_eq!(
            resolve_brand_icon("GitHub", Some("gitlab")).map(|b| b.id),
            Some("gitlab")
        );
        // Invalid custom icon falls back cleanly to auto-matching
        assert_eq!(
            resolve_brand_icon("GitHub", Some("nonexistent_icon")).map(|b| b.id),
            Some("github")
        );
    }

    #[test]
    fn search_brand_icons_filters_by_label_and_alias() {
        let res = search_brand_icons("valorant");
        assert!(res.iter().any(|b| b.id == "riotgames"));
        let res_empty = search_brand_icons("");
        assert_eq!(res_empty.len(), BRAND_ICONS.len());
    }
}
