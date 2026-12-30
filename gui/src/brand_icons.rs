use iced::widget::{container, svg};
use iced::{Background, Border, Color, Element, Length, Shadow};

use crate::i18n::txt;
use crate::theme::{active_ui_font_semibold, sz, with_alpha, ThemeTokens};

/// An offline, zero-network bundled brand icon with its authentic native full-color official SVG
/// embedded via `include_bytes!`, plus an optional `-light.svg` variant for dark themes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BrandIcon {
    pub id: &'static str,
    pub label: &'static str,
    pub color_hex: &'static str,
    /// Normalized alphanumeric substrings (len >= 4) that match anywhere in the normalized name.
    /// Longest alias match wins so e.g. `amazonaws` always beats `amazon`.
    pub aliases: &'static [&'static str],
    /// Short or ambiguous tokens that only match as whole words (split on non-alphanumeric).
    pub exact_tokens: &'static [&'static str],
    /// Native full-color SVG bytes (used on light themes and for all colorful brands).
    pub svg_bytes: &'static [u8],
    /// Optional light-ink SVG variant (`<id>-light.svg`) used on dark themes so dark/monochrome
    /// marks (GitHub, Apple, X, AWS, Amazon, TikTok, Notion, OpenAI, etc.) stay razor-sharp.
    pub dark_theme_svg_bytes: Option<&'static [u8]>,
}

impl BrandIcon {
    /// Pick the theme-appropriate native full-color SVG without overriding its internal colors.
    pub fn svg_for_theme(&self, tokens: ThemeTokens) -> &'static [u8] {
        if !tokens.is_light {
            if let Some(light_variant) = self.dark_theme_svg_bytes {
                return light_variant;
            }
        }
        self.svg_bytes
    }
}

macro_rules! brand {
    ($id:literal, $label:literal, $hex:literal, $aliases:expr, $exact:expr) => {
        BrandIcon {
            id: $id,
            label: $label,
            color_hex: $hex,
            aliases: $aliases,
            exact_tokens: $exact,
            svg_bytes: include_bytes!(concat!("../assets/brands/", $id, ".svg")),
            dark_theme_svg_bytes: None,
        }
    };
    ($id:literal, $label:literal, $hex:literal, $aliases:expr, $exact:expr, light) => {
        BrandIcon {
            id: $id,
            label: $label,
            color_hex: $hex,
            aliases: $aliases,
            exact_tokens: $exact,
            svg_bytes: include_bytes!(concat!("../assets/brands/", $id, ".svg")),
            dark_theme_svg_bytes: Some(include_bytes!(concat!(
                "../assets/brands/",
                $id,
                "-light.svg"
            ))),
        }
    };
}

/// 117 official full-color offline brand logos sourced from `dashboard-icons` and official brand
/// SVG sets, embedded via `include_bytes!` for zero-network native-color rendering in Dark & Light themes.
pub const BRAND_ICONS: &[BrandIcon] = &[
    // ============================ Tech, Cloud & Dev (40) ============================
    brand!("github", "GitHub", "#6E7681", &["github", "ghcr"], &["gh"], light),
    brand!("gitlab", "GitLab", "#FC6D26", &["gitlab"], &["gl"]),
    brand!("bitbucket", "Bitbucket", "#0052CC", &["bitbucket"], &[]),
    brand!(
        "google",
        "Google",
        "#4285F4",
        &["google", "googledrive", "googlecloud"],
        &["gcp"]
    ),
    brand!("gmail", "Gmail", "#EA4335", &["gmail", "googlemail"], &[]),
    brand!(
        "microsoft",
        "Microsoft",
        "#00A4EF",
        &["microsoft", "msft", "azure", "onedrive", "office365"],
        &["ms"]
    ),
    brand!(
        "outlook",
        "Outlook",
        "#0078D4",
        &["outlook", "hotmail", "msmail"],
        &[]
    ),
    brand!(
        "apple",
        "Apple",
        "#A1A1AA",
        &["apple", "appleid", "macbook", "appstore"],
        &[],
        light
    ),
    brand!("icloud", "iCloud", "#3693F3", &["icloud"], &[]),
    brand!(
        "aws",
        "AWS",
        "#FF9900",
        &["amazonaws", "awscloud", "awsconsole", "amazonwebservices"],
        &["aws"],
        light
    ),
    brand!("cloudflare", "Cloudflare", "#F38020", &["cloudflare"], &["cf"]),
    brand!("docker", "Docker", "#2496ED", &["docker", "dockerhub"], &[]),
    brand!("digitalocean", "DigitalOcean", "#0080FF", &["digitalocean"], &["do"]),
    brand!("vercel", "Vercel", "#8B949E", &["vercel", "zeit"], &[], light),
    brand!("netlify", "Netlify", "#00C7B7", &["netlify"], &[]),
    brand!("heroku", "Heroku", "#79589F", &["heroku"], &[]),
    brand!("supabase", "Supabase", "#3ECF8E", &["supabase"], &[]),
    brand!("firebase", "Firebase", "#FFCA28", &["firebase"], &[]),
    brand!("mongodb", "MongoDB", "#47A248", &["mongodb", "mongodbatlas"], &["mongo"]),
    brand!("hetzner", "Hetzner", "#D50C2D", &["hetzner"], &[]),
    brand!("vultr", "Vultr", "#007BFC", &["vultr"], &[]),
    brand!("namecheap", "Namecheap", "#DE3723", &["namecheap"], &[]),
    brand!("godaddy", "GoDaddy", "#1BDBDB", &["godaddy"], &[]),
    brand!("npm", "npm", "#CB3837", &["npmjs"], &["npm"]),
    brand!("openai", "OpenAI", "#10A37F", &["openai", "chatgpt"], &["gpt"], light),
    brand!("deepseek", "DeepSeek", "#4D6BFE", &["deepseek"], &[]),
    brand!("anthropic", "Anthropic", "#D97757", &["anthropic", "claude"], &[]),
    brand!("gemini", "Gemini", "#8E75B2", &["googlegemini", "gemini"], &[]),
    brand!("perplexity", "Perplexity", "#1FB8CD", &["perplexity"], &[]),
    brand!("huggingface", "Hugging Face", "#FFD21E", &["huggingface"], &["hf"]),
    brand!("linux", "Linux", "#FCC624", &["linux", "fedora", "debian"], &[]),
    brand!("ubuntu", "Ubuntu", "#E95420", &["ubuntu", "canonical"], &[]),
    brand!("archlinux", "Arch Linux", "#1793D1", &["archlinux"], &["arch"]),
    brand!("bitwarden", "Bitwarden", "#175DDC", &["bitwarden"], &["bw"]),
    brand!("1password", "1Password", "#1A8CFF", &["1password", "onepassword"], &[]),
    brand!("authy", "Authy", "#EC1C24", &["authy", "twilio"], &[]),
    brand!(
        "proton",
        "Proton",
        "#6D4AFF",
        &["proton", "protonmail", "protonvpn", "protonpass"],
        &[]
    ),
    brand!("yahoo", "Yahoo", "#6001D2", &["yahoo", "ymail"], &[]),
    brand!("tailscale", "Tailscale", "#94A3B8", &["tailscale"], &[], light),
    brand!("nordvpn", "NordVPN", "#4687FF", &["nordvpn", "nordpass"], &[]),

    // ============================ Social & Chat (19) ============================
    brand!("discord", "Discord", "#5865F2", &["discord", "discordapp"], &[]),
    brand!("instagram", "Instagram", "#E4405F", &["instagram", "insta"], &["ig"]),
    brand!("facebook", "Facebook", "#1877F2", &["facebook", "messenger"], &["fb"]),
    brand!("x", "X / Twitter", "#8B949E", &["twitter", "xcom"], &["x"], light),
    brand!("tiktok", "TikTok", "#EE1D52", &["tiktok"], &["tt"], light),
    brand!("reddit", "Reddit", "#FF4500", &["reddit"], &[]),
    brand!("telegram", "Telegram", "#26A5E4", &["telegram"], &["tg"]),
    brand!("whatsapp", "WhatsApp", "#25D366", &["whatsapp"], &["wa"]),
    brand!("snapchat", "Snapchat", "#FFFC00", &["snapchat"], &["snap"]),
    brand!("linkedin", "LinkedIn", "#0A66C2", &["linkedin"], &[]),
    brand!("twitch", "Twitch", "#9146FF", &["twitch"], &[]),
    brand!("youtube", "YouTube", "#FF0000", &["youtube", "youtu"], &["yt"]),
    brand!("pinterest", "Pinterest", "#E60023", &["pinterest"], &[]),
    brand!("threads", "Threads", "#9CA3AF", &["threads"], &[], light),
    brand!("signal", "Signal", "#3A76F0", &["signalapp"], &["signal"]),
    brand!("bluesky", "Bluesky", "#0285FF", &["bluesky", "bsky"], &[]),
    brand!("mastodon", "Mastodon", "#6364FF", &["mastodon"], &[]),
    brand!("medium", "Medium", "#94A3B8", &["medium"], &[], light),
    brand!("patreon", "Patreon", "#FF424D", &["patreon"], &[], light),

    // ============================ Gaming (14) ============================
    brand!("steam", "Steam", "#1B8AE6", &["steam", "steampowered", "valve"], &[]),
    brand!("roblox", "Roblox", "#E2231A", &["roblox"], &[], light),
    brand!(
        "epicgames",
        "Epic Games",
        "#94A3B8",
        &["epicgames", "fortnite", "unrealengine"],
        &["epic"],
        light
    ),
    brand!(
        "playstation",
        "PlayStation",
        "#0070D1",
        &["playstation", "sonypsn"],
        &["psn", "ps5", "ps4"]
    ),
    brand!("xbox", "Xbox", "#107C10", &["xbox", "gamepass"], &[]),
    brand!("nintendo", "Nintendo", "#E60012", &["nintendo", "switch"], &[]),
    brand!(
        "riotgames",
        "Riot Games",
        "#EB0029",
        &["riotgames", "leagueoflegends", "valorant"],
        &["riot"]
    ),
    brand!("valorant", "Valorant", "#FF4655", &["valorant"], &[]),
    brand!("ea", "EA", "#FF4747", &["electronicarts", "easports", "origin"], &["ea"]),
    brand!("ubisoft", "Ubisoft", "#0070FF", &["ubisoft", "uplay"], &[]),
    brand!("minecraft", "Minecraft", "#52A535", &["minecraft", "mojang"], &[]),
    brand!("chess", "Chess.com", "#81B64C", &["chesscom", "chess", "lichess"], &[]),
    brand!(
        "battlenet",
        "Battle.net",
        "#00AEFF",
        &["battlenet", "blizzard", "overwatch", "worldofwarcraft"],
        &[]
    ),
    brand!("gog", "GOG.com", "#86328A", &["gogcom", "goggalaxy"], &["gog"]),

    // ============================ Finance, Crypto & Commerce (22) ============================
    brand!("amazon", "Amazon", "#FF9900", &["amazon", "primevideo"], &[], light),
    brand!("paypal", "PayPal", "#0070BA", &["paypal"], &[]),
    brand!("stripe", "Stripe", "#635BFF", &["stripe"], &[]),
    brand!("visa", "Visa", "#2563EB", &["visacard"], &["visa"]),
    brand!("mastercard", "Mastercard", "#EB001B", &["mastercard"], &[]),
    brand!("binance", "Binance", "#F3BA2F", &["binance"], &["bnb"]),
    brand!("bybit", "Bybit", "#F7A600", &["bybit"], &[]),
    brand!("coinbase", "Coinbase", "#0052FF", &["coinbase"], &[]),
    brand!("metamask", "MetaMask", "#E2761B", &["metamask"], &[]),
    brand!("wise", "Wise", "#9FE870", &["transferwise"], &["wise"]),
    brand!("revolut", "Revolut", "#5B6CF9", &["revolut"], &[]),
    brand!("vodafone", "Vodafone", "#E60000", &["vodafone"], &["vf"]),
    brand!("bitcoin", "Bitcoin", "#F7931A", &["bitcoin"], &["btc"]),
    brand!("ethereum", "Ethereum", "#627EEA", &["ethereum"], &["eth"]),
    brand!("solana", "Solana", "#9945FF", &["solana"], &["sol"]),
    brand!("okx", "OKX", "#94A3B8", &["okex"], &["okx"], light),
    brand!("kraken", "Kraken", "#5741D9", &["kraken"], &[]),
    brand!("cashapp", "Cash App", "#00D632", &["cashapp"], &[]),
    brand!("shopify", "Shopify", "#7AB55C", &["shopify"], &[]),
    brand!("ebay", "eBay", "#E53238", &["ebay"], &[]),
    brand!("uber", "Uber", "#94A3B8", &["ubereats"], &["uber"], light),
    brand!("airbnb", "Airbnb", "#FF5A5F", &["airbnb"], &[]),

    // ============================ Media, Learning & Productivity (22) ============================
    brand!("spotify", "Spotify", "#1DB954", &["spotify"], &[]),
    brand!("netflix", "Netflix", "#E50914", &["netflix"], &[]),
    brand!("disneyplus", "Disney+", "#2563EB", &["disneyplus", "disney"], &[]),
    brand!("soundcloud", "SoundCloud", "#FF5500", &["soundcloud"], &[]),
    brand!("crunchyroll", "Crunchyroll", "#F47521", &["crunchyroll"], &[]),
    brand!("plex", "Plex", "#E5A00D", &["plextv"], &["plex"], light),
    brand!("notion", "Notion", "#9CA3AF", &["notion"], &[], light),
    brand!("figma", "Figma", "#A259FF", &["figma"], &[]),
    brand!("slack", "Slack", "#E01E5A", &["slack"], &[]),
    brand!("zoom", "Zoom", "#0B5CFF", &["zoomus", "zoomvideo"], &["zoom"]),
    brand!("dropbox", "Dropbox", "#0061FF", &["dropbox"], &[]),
    brand!("mega", "Mega", "#D9272E", &["meganz", "megadrive"], &["mega"]),
    brand!("adobe", "Adobe", "#FF0000", &["adobe", "photoshop", "creativecloud"], &[]),
    brand!("canva", "Canva", "#00C4CC", &["canva"], &[]),
    brand!("trello", "Trello", "#0079BF", &["trello"], &[]),
    brand!("jira", "Jira", "#0052CC", &["jira", "atlassian"], &[]),
    brand!("obsidian", "Obsidian", "#7C3AED", &["obsidian"], &[]),
    brand!("linear", "Linear", "#5E6AD2", &["linearapp"], &["linear"], light),
    brand!("asana", "Asana", "#F06A6A", &["asana"], &[]),
    brand!("duolingo", "Duolingo", "#58CC02", &["duolingo"], &[]),
    brand!("udemy", "Udemy", "#A435F0", &["udemy"], &[], light),
    brand!("coursera", "Coursera", "#0056D2", &["coursera"], &[]),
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

/// Common domain TLDs stripped before brand matching so domain suffixes never trigger
/// false-positive matches (e.g. `Guns.lol` -> `guns`, never matching Riot Games).
const IGNORED_DOMAIN_TLDS: &[&str] = &[
    "com", "net", "org", "io", "gg", "lol", "dev", "app", "co", "ai",
];

fn strip_domain_tlds(lower: &str) -> String {
    let bytes = lower.as_bytes();
    let mut out = String::with_capacity(lower.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'.' && i > 0 && bytes[i - 1].is_ascii_alphanumeric() {
            let start = i + 1;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_alphanumeric() {
                end += 1;
            }
            let ext = &lower[start..end];
            if IGNORED_DOMAIN_TLDS.contains(&ext) {
                i = end;
                continue;
            }
        }
        let ch = lower[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// Smart, 100% offline brand icon matcher.
/// 1. If `custom_icon` is set and matches a bundled brand ID, returns it immediately.
/// 2. Strips common domain TLDs (`.com`, `.net`, `.org`, `.io`, `.gg`, `.lol`, `.dev`, `.app`, `.co`, `.ai`),
///    normalizes `service`, and picks the most specific alias/token match so e.g. `amazonAWS`
///    resolves to AWS while `amazon` resolves to Amazon, and `Guns.lol` never falsely matches.
/// 3. Returns `None` when no brand matches so callers fall back to a clean neutral monogram.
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

    let lower = strip_domain_tlds(&trimmed.to_ascii_lowercase());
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

        // Substring match against canonical aliases (len >= 4 required for substring matching;
        // shorter tokens require whole-word match so unrelated words never trigger false matches)
        for &alias in brand.aliases {
            if compact == alias {
                score = score.max(900 + alias.len());
            } else if alias.len() >= 4 && compact.contains(alias) {
                let token_bonus = if tokens.contains(&alias) { 50 } else { 0 };
                score = score.max(100 + token_bonus + alias.len() * 10);
            } else if tokens.contains(&alias) {
                score = score.max(120 + alias.len() * 10);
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

/// Render a bundled brand logo in its authentic native full colors (zero tint override).
/// Automatically selects the `-light.svg` variant on dark themes for dark/monochrome logos.
pub fn brand_svg<'a, Message: 'a>(
    brand: &'static BrandIcon,
    size: f32,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    svg(svg::Handle::from_memory(brand.svg_for_theme(tokens)))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(|_theme, _status| svg::Style { color: None })
        .into()
}

/// Transparent, borderless container so bare brand SVG logos render with zero box or halo.
fn bare_icon_container_style() -> impl Fn(&iced::Theme) -> container::Style {
    |_| container::Style {
        background: Some(Background::Color(Color::TRANSPARENT)),
        border: Border::default(),
        shadow: Shadow::default(),
        ..Default::default()
    }
}

/// Minimal neutral monogram container: subtle muted surface, zero border, zero neon halo.
fn neutral_monogram_container_style(
    radius: f32,
    tokens: ThemeTokens,
) -> impl Fn(&iced::Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens.text,
            if tokens.is_light { 0.06 } else { 0.08 },
        ))),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(tokens.text_muted),
        ..Default::default()
    }
}

/// Unified account avatar widget:
/// - Renders the matched/overridden official offline full-color vector brand logo directly with
///   zero box, background fill, border, or single-color tint override.
/// - Falls back to a clean, minimal neutral monogram when no brand matches.
pub fn service_avatar<'a, Message: 'a>(
    service: &str,
    custom_icon: Option<&str>,
    size: f32,
    _fallback_ink: Color,
    hero: bool,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    if let Some(brand) = resolve_brand_icon(service, custom_icon) {
        let glyph_size = (size * 0.78).clamp(12.0, size);
        return container(brand_svg(brand, glyph_size, tokens))
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .center_x(Length::Fixed(size))
            .center_y(Length::Fixed(size))
            .style(bare_icon_container_style())
            .into();
    }

    let bold = active_ui_font_semibold();
    let initial = service
        .trim()
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let font_size = sz((size * 0.44).clamp(10.5, 22.0));
    let radius = if hero {
        14.0
    } else {
        (size * 0.28).clamp(5.0, 10.0)
    };

    container(
        txt(initial)
            .size(font_size)
            .font(bold)
            .color(tokens.text_muted),
    )
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .center_x(Length::Fixed(size))
    .center_y(Length::Fixed(size))
    .style(neutral_monogram_container_style(radius, tokens))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::parse_hex_color;

    #[test]
    fn brand_registry_has_at_least_80_unique_valid_svgs() {
        assert!(
            BRAND_ICONS.len() >= 80,
            "expected >= 80 bundled official brands, got {}",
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
                s.starts_with("<svg") && s.ends_with("</svg>"),
                "malformed svg wrapper for {}",
                b.id
            );
            if let Some(dark_bytes) = b.dark_theme_svg_bytes {
                let ds = std::str::from_utf8(dark_bytes).expect("utf8 dark svg");
                assert!(
                    ds.starts_with("<svg") && ds.ends_with("</svg>"),
                    "malformed dark-theme svg wrapper for {}",
                    b.id
                );
            }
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
        assert_eq!(resolve_brand_icon("discord.gg", None).map(|b| b.id), Some("discord"));
        assert_eq!(resolve_brand_icon("ByBit", None).map(|b| b.id), Some("bybit"));
        assert_eq!(resolve_brand_icon("Vodafone", None).map(|b| b.id), Some("vodafone"));
        assert_eq!(resolve_brand_icon("Ana Vodafone", None).map(|b| b.id), Some("vodafone"));
        assert_eq!(resolve_brand_icon("DeepSeek", None).map(|b| b.id), Some("deepseek"));
        assert_eq!(resolve_brand_icon("authy", None).map(|b| b.id), Some("authy"));
        assert_eq!(resolve_brand_icon("Gmail Personal", None).map(|b| b.id), Some("gmail"));
        assert_eq!(resolve_brand_icon("Google Workspace", None).map(|b| b.id), Some("google"));
        assert_eq!(resolve_brand_icon("X (Twitter)", None).map(|b| b.id), Some("x"));
        assert_eq!(resolve_brand_icon("x.com", None).map(|b| b.id), Some("x"));
        assert_eq!(resolve_brand_icon("EA Sports", None).map(|b| b.id), Some("ea"));
        assert_eq!(resolve_brand_icon("claude.ai", None).map(|b| b.id), Some("anthropic"));
    }

    #[test]
    fn resolve_brand_icon_avoids_false_positives_and_respects_custom_override() {
        // Domain TLDs (.lol, .gg, .io, .dev, .app, .co, .ai, .com, .net, .org) must never
        // trigger false brand matches (e.g. Guns.lol must NEVER match Riot Games)
        assert_eq!(resolve_brand_icon("Guns.lol", None), None);
        assert_eq!(resolve_brand_icon("guns.gg", None), None);
        assert_eq!(resolve_brand_icon("myapp.io", None), None);
        assert_eq!(resolve_brand_icon("cool.ai", None), None);
        assert_eq!(resolve_brand_icon("portal.dev", None), None);
        assert_eq!(resolve_brand_icon("notes.app", None), None);
        assert_eq!(resolve_brand_icon("brand.co", None), None);

        // Riot Games, League of Legends, and Valorant still match cleanly
        assert_eq!(
            resolve_brand_icon("League of Legends", None).map(|b| b.id),
            Some("riotgames")
        );
        assert_eq!(
            resolve_brand_icon("Riot Games", None).map(|b| b.id),
            Some("riotgames")
        );
        assert_eq!(
            resolve_brand_icon("Valorant", None).map(|b| b.id),
            Some("valorant")
        );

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
        assert!(res.iter().any(|b| b.id == "valorant"));
        assert!(res.iter().any(|b| b.id == "riotgames"));
        let res_empty = search_brand_icons("");
        assert_eq!(res_empty.len(), BRAND_ICONS.len());
    }

    #[test]
    fn svg_for_theme_uses_light_variant_on_dark_themes_and_native_color_on_light() {
        let dark = crate::theme::AppTheme::Obsidian.solid_tokens();
        let light = crate::theme::AppTheme::AlabasterLight.solid_tokens();

        // Monochrome/dark-ink logos switch to their `-light.svg` variant on dark themes
        for id in ["github", "apple", "x", "aws", "amazon", "tiktok", "openai"] {
            let b = find_brand_by_id(id).expect("brand exists");
            assert!(
                b.dark_theme_svg_bytes.is_some(),
                "{id} should bundle a -light.svg variant for dark themes"
            );
            assert_ne!(b.svg_for_theme(dark), b.svg_for_theme(light));
        }

        // Native full-color logos render identically in full color on both themes
        for id in ["instagram", "google", "gmail", "gemini", "discord", "valorant"] {
            let b = find_brand_by_id(id).expect("brand exists");
            assert_eq!(b.svg_for_theme(dark), b.svg_bytes);
            assert_eq!(b.svg_for_theme(light), b.svg_bytes);
        }
    }
}
