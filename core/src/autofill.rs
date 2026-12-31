use std::collections::HashSet;

use zeroize::Zeroize;

use crate::totp;
use crate::vault::{normalize_service_key, VaultPayload};

#[derive(Debug, Clone, PartialEq, Eq, Zeroize)]
pub struct AutofillMatch {
    pub platform: String,
    pub email: String,
    pub password: String,
    pub totp_code: Option<String>,
    #[zeroize(skip)]
    pub totp_remaining_secs: Option<u64>,
    #[zeroize(skip)]
    pub backup_codes_count: usize,
    #[zeroize(skip)]
    pub score: u32,
}

const SUBDOMAIN_PREFIXES: &[&str] = &[
    "www.",
    "m.",
    "mobile.",
    "accounts.",
    "account.",
    "login.",
    "signin.",
    "auth.",
    "sso.",
    "id.",
    "app.",
    "my.",
    "portal.",
    "web.",
    "mail.",
    "dashboard.",
    "console.",
    "secure.",
];

const PACKAGE_NOISE_SEGMENTS: &[&str] = &[
    "com",
    "org",
    "net",
    "io",
    "co",
    "app",
    "dev",
    "me",
    "ch",
    "de",
    "uk",
    "fr",
    "jp",
    "cn",
    "au",
    "ca",
    "android",
    "mobile",
    "client",
    "launcher",
    "portal",
    "community",
    "frontpage",
    "mediaclient",
    "apps",
    "official",
    "lite",
    "beta",
    "free",
    "pro",
    "global",
    "inc",
    "corp",
    "llc",
    "software",
    "mshop",
    "shopping",
    "music",
    "p2pmobile",
];

const BRAND_ALIASES: &[&[&str]] = &[
    &["google", "gmail", "youtube", "googleworkspace"],
    &["x", "twitter"],
    &["meta", "facebook", "instagram"],
    &["proton", "protonmail", "protonpass"],
    &["microsoft", "outlook", "hotmail", "live", "office365", "xbox"],
    &["amazon", "aws"],
    &["apple", "icloud"],
    &["epicgames", "epic"],
    &["steam", "steampowered", "valve"],
    &["reddit", "redd"],
];

const KNOWN_ANDROID_PACKAGES: &[(&str, &[&str])] = &[
    ("com.google.android.gm", &["gmail", "google"]),
    ("com.google.android.youtube", &["youtube", "google"]),
    ("com.google.android.apps.docs", &["google"]),
    ("com.google.android.apps.photos", &["google"]),
    ("com.google.android.gms", &["google"]),
    ("com.discord", &["discord"]),
    ("com.chess", &["chess"]),
    ("com.epicgames.portal", &["epicgames", "epic"]),
    ("com.epicgames.launcher", &["epicgames", "epic"]),
    ("com.valvesoftware.android.steam.community", &["steam", "valve"]),
    ("com.twitter.android", &["twitter", "x"]),
    ("com.instagram.android", &["instagram", "meta"]),
    ("com.facebook.katana", &["facebook", "meta"]),
    ("com.facebook.orca", &["facebook", "meta"]),
    ("com.whatsapp", &["whatsapp", "meta"]),
    ("com.github.android", &["github"]),
    ("ch.protonmail.android", &["protonmail", "proton"]),
    ("me.proton.android.drive", &["proton"]),
    ("com.amazon.mshop.android.shopping", &["amazon"]),
    ("com.spotify.music", &["spotify"]),
    ("com.netflix.mediaclient", &["netflix"]),
    ("com.reddit.frontpage", &["reddit"]),
    ("com.linkedin.android", &["linkedin"]),
    ("com.paypal.android.p2pmobile", &["paypal"]),
    ("com.microsoft.office.outlook", &["outlook", "microsoft"]),
    ("com.azure.authenticator", &["microsoft"]),
];

const MULTI_PART_SUFFIXES: &[&str] = &[
    "co.uk", "org.uk", "gov.uk", "ac.uk", "com.au", "net.au", "org.au", "com.br", "co.jp",
    "com.eg", "co.in", "com.tr", "com.sa", "com.mx", "co.nz", "co.za", "com.sg", "com.hk",
    "com.tw", "co.kr",
];

fn extract_registrable_domain(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    if labels.len() <= 2 {
        return labels.join(".");
    }
    let last_two = format!("{}.{}", labels[labels.len() - 2], labels[labels.len() - 1]);
    if MULTI_PART_SUFFIXES.contains(&last_two.as_str()) && labels.len() >= 3 {
        return format!(
            "{}.{}.{}",
            labels[labels.len() - 3],
            labels[labels.len() - 2],
            labels[labels.len() - 1]
        );
    }
    last_two
}

fn brand_from_registrable(reg_domain: &str) -> String {
    if !reg_domain.contains('.') {
        return normalize_service_key(reg_domain);
    }
    let labels: Vec<&str> = reg_domain.split('.').filter(|l| !l.is_empty()).collect();
    if labels.is_empty() {
        return String::new();
    }
    // Registrable domain's leftmost label IS the owning brand (e.g. "evil" in "evil.com",
    // "bank" in "bank.co.uk"), preventing "github.evil.com" from claiming brand "github".
    labels[0]
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Normalize a web domain / URL by stripping scheme, userinfo, port, path, query, fragment,
/// and extracting the registrable domain (eTLD+1) so phishing subdomains like
/// `github.evil.com` or `paypal.com.attacker.org` resolve to `evil.com` / `attacker.org`.
/// Returns `(registrable_host, normalized_brand)`.
pub fn normalize_web_domain(raw: &str) -> (String, String) {
    let mut s = raw.trim().to_lowercase();
    for scheme in ["https://", "http://", "android://"] {
        if let Some(rest) = s.strip_prefix(scheme) {
            s = rest.to_string();
        }
    }
    if let Some((before_delim, _)) = s.split_once(['/', '?', '#']) {
        s = before_delim.to_string();
    }
    if let Some((_, after_at)) = s.rsplit_once('@') {
        s = after_at.to_string();
    }
    if let Some((host, _port)) = s.split_once(':') {
        s = host.to_string();
    }
    s = s.trim_end_matches('.').to_string();
    loop {
        let mut stripped = false;
        for prefix in SUBDOMAIN_PREFIXES {
            if let Some(rest) = s.strip_prefix(prefix) {
                if rest.contains('.') {
                    s = rest.to_string();
                    stripped = true;
                    break;
                }
            }
        }
        if !stripped {
            break;
        }
    }
    if s.contains('.') {
        let reg = extract_registrable_domain(&s);
        let brand = brand_from_registrable(&reg);
        (reg, brand)
    } else {
        let brand = normalize_service_key(&s);
        (s, brand)
    }
}

/// Extract normalized candidate brand tokens from an Android package ID (e.g. `com.discord` ->
/// `["discord"]`, `com.google.android.gm` -> `["gmail", "google"]`, `com.epicgames.portal` ->
/// `["epicgames", "epic"]`).
pub fn normalize_android_package(pkg: &str) -> Vec<String> {
    let clean = pkg.trim().to_lowercase();
    if clean.is_empty() {
        return Vec::new();
    }

    let mut tokens: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut push_unique = |tok: String| {
        if !tok.is_empty() && seen.insert(tok.clone()) {
            tokens.push(tok);
        }
    };

    for &(known_pkg, mapped) in KNOWN_ANDROID_PACKAGES {
        if clean == known_pkg {
            for &m in mapped {
                push_unique(m.to_string());
            }
        }
    }

    // Prefix matches for large vendor namespaces
    if clean.starts_with("com.google.") {
        push_unique("google".to_string());
    } else if clean.starts_with("com.epicgames.") {
        push_unique("epicgames".to_string());
        push_unique("epic".to_string());
    } else if clean.starts_with("com.microsoft.") {
        push_unique("microsoft".to_string());
    } else if clean.starts_with("com.cloudflare.") {
        push_unique("cloudflare".to_string());
    }

    let segments: Vec<&str> = clean.split('.').filter(|s| !s.is_empty()).collect();
    for seg in segments {
        if PACKAGE_NOISE_SEGMENTS.contains(&seg) {
            continue;
        }
        let norm: String = seg.chars().filter(|c| c.is_alphanumeric()).collect();
        if norm.len() >= 2 {
            push_unique(norm);
        }
    }

    tokens
}

fn expand_aliases(token: &str) -> Vec<&'static str> {
    let mut out = Vec::new();
    for group in BRAND_ALIASES {
        if group.contains(&token) {
            for &alias in *group {
                if alias != token {
                    out.push(alias);
                }
            }
        }
    }
    out
}

fn score_against_token(
    platform_norm: &str,
    platform_host: &str,
    email_lower: &str,
    notes_lower: &str,
    query_host: Option<&str>,
    query_token: &str,
) -> u32 {
    if query_token.is_empty() {
        return 0;
    }

    if let Some(qh) = query_host {
        // If the stored platform is itself a full domain (e.g. "chess.com"), require the
        // registrable domain to match so "chess.evil.org" or "chess.attacker" cannot phish it.
        if platform_host.contains('.') && qh.contains('.') && platform_host != qh {
            return 0;
        }
        if !qh.is_empty() && !platform_host.is_empty() && platform_host == qh {
            return 100;
        }
    }

    // Tier 1 (100): exact normalized brand/domain match
    if !platform_norm.is_empty() && platform_norm == query_token {
        return 100;
    }

    // Tier 2 (80): brand alias group match (e.g. gmail <-> google, x <-> twitter)
    let aliases = expand_aliases(query_token);
    if !platform_norm.is_empty() && aliases.contains(&platform_norm) {
        return 80;
    }

    // Tier 3 (60): strong token / prefix substring match on platform name
    if query_token.len() >= 3
        && !platform_norm.is_empty()
        && (platform_norm.contains(query_token)
            || (platform_norm.len() >= 3 && query_token.contains(platform_norm)))
    {
        return 60;
    }
    for &alias in &aliases {
        if alias.len() >= 3 && platform_norm.contains(alias) {
            return 55;
        }
    }

    // Tier 4 (40): match inside notes (URL/domain) or email domain
    if let Some(qh) = query_host {
        if qh.len() >= 4 && notes_lower.contains(qh) {
            return 45;
        }
    }
    if query_token.len() >= 3 && notes_lower.contains(query_token) {
        return 40;
    }
    if let Some((_, email_domain)) = email_lower.split_once('@') {
        let email_brand = normalize_service_key(email_domain);
        if email_brand == query_token {
            return 35;
        }
    }

    0
}

/// Match vault accounts for browser / Android / iOS autofill, ranked by relevance score.
pub fn match_accounts_for_autofill(
    payload: &VaultPayload,
    web_domain: Option<&str>,
    android_package: Option<&str>,
) -> Vec<AutofillMatch> {
    let web_parsed = web_domain
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_web_domain);
    let pkg_tokens = android_package
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_android_package)
        .unwrap_or_default();

    if web_parsed.is_none() && pkg_tokens.is_empty() {
        return Vec::new();
    }

    let mut ranked: Vec<(bool, AutofillMatch)> = Vec::new();

    for (id, entry) in &payload.vault {
        let display_name = entry.display_name(id);
        let (platform_host, platform_norm) = normalize_web_domain(display_name);
        let email_lower = entry.email.to_lowercase();
        let notes_lower = entry.notes.to_lowercase();

        let web_score = match &web_parsed {
            Some((qh, qbrand)) => score_against_token(
                &platform_norm,
                &platform_host,
                &email_lower,
                &notes_lower,
                Some(qh.as_str()),
                qbrand,
            ),
            None => 0,
        };

        let mut pkg_score = 0u32;
        for (idx, tok) in pkg_tokens.iter().enumerate() {
            let s = score_against_token(
                &platform_norm,
                &platform_host,
                &email_lower,
                &notes_lower,
                None,
                tok,
            );
            // Primary token (idx == 0) gets full score; secondary tokens slightly discounted
            let adjusted = if idx == 0 { s } else { s.saturating_sub(5) };
            if adjusted > pkg_score {
                pkg_score = adjusted;
            }
        }

        let mut score = web_score.max(pkg_score);
        if web_score > 0 && pkg_score > 0 {
            score = score.saturating_add(5);
        }

        if score == 0 {
            continue;
        }

        let (totp_code, totp_remaining_secs) = if entry.totp_secret.trim().is_empty() {
            (None, None)
        } else {
            match totp::generate_totp(&entry.totp_secret) {
                Ok(t) => (Some(t.code), Some(t.remaining_secs)),
                Err(_) => (None, None),
            }
        };

        let backup_codes_count = payload.get_backup_codes_for(id).len();

        ranked.push((
            entry.starred,
            AutofillMatch {
                platform: display_name.to_string(),
                email: entry.email.clone(),
                password: entry.password.clone(),
                totp_code,
                totp_remaining_secs,
                backup_codes_count,
                score,
            },
        ));
    }

    ranked.sort_by(|(star_a, a), (star_b, b)| {
        b.score
            .cmp(&a.score)
            .then_with(|| star_b.cmp(star_a))
            .then_with(|| a.platform.to_lowercase().cmp(&b.platform.to_lowercase()))
    });

    ranked.into_iter().map(|(_, m)| m).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::VaultEntry;

    fn sample_vault() -> VaultPayload {
        let mut payload = VaultPayload::default();

        let mut google = VaultEntry::default();
        google.email = "alice@gmail.com".to_string();
        google.password = "google-pw".to_string();
        google.totp_secret = "JBSWY3DPEHPK3PXP".to_string();
        payload.vault.insert("Google".to_string(), google);

        let mut chess = VaultEntry::default();
        chess.email = "gm_alice@chess.com".to_string();
        chess.password = "chess-pw".to_string();
        payload.vault.insert("Chess.com".to_string(), chess);
        payload.backups.insert(
            "Chess".to_string(),
            vec!["1111-2222".to_string(), "3333-4444".to_string()],
        );

        let mut github = VaultEntry::default();
        github.email = "alice@dev.io".to_string();
        github.password = "gh-pw".to_string();
        payload.vault.insert("GitHub".to_string(), github);

        let mut discord = VaultEntry::default();
        discord.email = "alice@discord.gg".to_string();
        discord.password = "disc-pw".to_string();
        payload.vault.insert("Discord".to_string(), discord);

        let mut epic = VaultEntry::default();
        epic.email = "gamer@epic.com".to_string();
        epic.password = "epic-pw".to_string();
        payload.vault.insert("Epic Games".to_string(), epic);

        let mut unrelated = VaultEntry::default();
        unrelated.email = "other@bank.org".to_string();
        unrelated.password = "bank-pw".to_string();
        payload.vault.insert("LocalBank".to_string(), unrelated);

        payload
    }

    #[test]
    fn matches_browser_domains_with_subdomain_stripping() {
        let vault = sample_vault();

        let google = match_accounts_for_autofill(&vault, Some("https://accounts.google.com/v3/signin"), None);
        assert_eq!(google[0].platform, "Google");
        assert_eq!(google[0].score, 100);
        assert!(google[0].totp_code.is_some());
        assert!(google[0].totp_remaining_secs.is_some());

        let chess = match_accounts_for_autofill(&vault, Some("www.chess.com"), None);
        assert_eq!(chess.len(), 1);
        assert_eq!(chess[0].platform, "Chess.com");
        assert_eq!(chess[0].score, 100);
        assert_eq!(chess[0].backup_codes_count, 2);

        let gh = match_accounts_for_autofill(&vault, Some("github.com:443/login"), None);
        assert_eq!(gh.len(), 1);
        assert_eq!(gh[0].platform, "GitHub");
        assert_eq!(gh[0].score, 100);
    }

    #[test]
    fn matches_android_packages_and_ranks_relevance() {
        let vault = sample_vault();

        let disc = match_accounts_for_autofill(&vault, None, Some("com.discord"));
        assert_eq!(disc.len(), 1);
        assert_eq!(disc[0].platform, "Discord");
        assert_eq!(disc[0].score, 100);

        let chess = match_accounts_for_autofill(&vault, None, Some("com.chess"));
        assert_eq!(chess.len(), 1);
        assert_eq!(chess[0].platform, "Chess.com");
        assert_eq!(chess[0].score, 100);

        let epic = match_accounts_for_autofill(&vault, None, Some("com.epicgames.launcher"));
        assert_eq!(epic.len(), 1);
        assert_eq!(epic[0].platform, "Epic Games");
        assert_eq!(epic[0].score, 100);

        let gmail = match_accounts_for_autofill(&vault, None, Some("com.google.android.gm"));
        assert_eq!(gmail[0].platform, "Google");
        assert!(gmail[0].score >= 80);
    }

    #[test]
    fn rejects_phishing_subdomains_and_tld_spoofing() {
        let vault = sample_vault();

        // Subdomain phishing: attacker owns evil.com / attacker.org
        assert!(match_accounts_for_autofill(&vault, Some("https://github.evil.com/login"), None).is_empty());
        assert!(match_accounts_for_autofill(&vault, Some("https://google.com.attacker.org"), None).is_empty());
        // TLD spoofing against stored domain platform "Chess.com"
        assert!(match_accounts_for_autofill(&vault, Some("https://chess.evil"), None).is_empty());
        assert!(match_accounts_for_autofill(&vault, Some("https://chess.attacker.net"), None).is_empty());

        // Multi-part public suffixes resolve cleanly
        let (reg, brand) = normalize_web_domain("https://login.mybank.co.uk/signin");
        assert_eq!(reg, "mybank.co.uk");
        assert_eq!(brand, "mybank");
    }
}
