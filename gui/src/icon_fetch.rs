//! Privacy-first, on-demand web logo fetcher & local disk cache (`~/.config/norythmpasswd/icon_cache/`).
//!
//! Strictly NEVER invoked automatically when opening a vault (zero vault enumeration leak).
//! Only triggered explicitly via "Fetch Logo" in the Login Editor / Icon Picker, or via the
//! opt-in debounced auto-fetch while typing a new service name.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{OnceLock, RwLock};
use std::time::Duration;

use iced::widget::image;
use masterpasswd_core::vault;

use crate::paths::icon_cache_dir;

pub const CACHED_ICON_PREFIX: &str = "cached:";
pub const MAX_ICON_BYTES: usize = 256 * 1024; // 256 KB strict cap

static MEMORY_ICON_CACHE: OnceLock<RwLock<HashMap<String, Option<image::Handle>>>> =
    OnceLock::new();

fn cache_map() -> &'static RwLock<HashMap<String, Option<image::Handle>>> {
    MEMORY_ICON_CACHE.get_or_init(|| RwLock::new(HashMap::new()))
}

/// Sanitize a user-typed service name or URL into a clean ASCII domain candidate
/// (e.g. `"https://guns.lol/user"` -> `Some("guns.lol")`, `"HackerOne (Work)"` -> `Some("hackerone.com")`).
/// Rejects IP literals, `localhost`, path traversal, and invalid labels.
pub fn normalize_domain_candidate(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 200 {
        return None;
    }

    // Strip optional scheme (`https://` / `http://`) and trailing path/query/fragment
    let lower = trimmed.to_ascii_lowercase();
    let without_scheme = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .unwrap_or(&lower);
    let without_www = without_scheme
        .strip_prefix("www.")
        .unwrap_or(without_scheme);

    // Strip trailing parenthetical annotations like "Guns.lol (Alt)" or paths
    let primary = without_www
        .split(['/', '?', '#', '(', '['])
        .next()?
        .trim();
    if primary.is_empty()
        || primary == "localhost"
        || primary.starts_with("localhost:")
        || primary.contains("..")
        || primary.contains('\\')
    {
        return None;
    }

    // If the user typed a domain-like token (contains a dot), extract that token;
    // otherwise construct `<alnum>.com` from the first/compact service label.
    let domain = if let Some(dot_tok) = primary
        .split_whitespace()
        .find(|t| t.contains('.') && !t.starts_with('.') && !t.ends_with('.'))
    {
        dot_tok
            .trim_matches(|c: char| !c.is_ascii_alphanumeric() && c != '.' && c != '-')
            .to_string()
    } else {
        let compact: String = primary
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        let clean = compact.trim_matches('-');
        if clean.len() < 2 || clean == "localhost" {
            return None;
        }
        format!("{clean}.com")
    };

    validate_domain(&domain)?;
    Some(domain)
}

fn validate_domain(domain: &str) -> Option<()> {
    if domain.len() < 4 || domain.len() > 120 || !domain.contains('.') {
        return None;
    }
    if domain == "localhost" || domain.ends_with(".localhost") || domain.ends_with(".local") {
        return None;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    if labels.len() < 2 {
        return None;
    }
    // Reject bare IPv4 literals
    if labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        {
            return None;
        }
    }
    let tld = labels.last()?;
    if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_lowercase()) {
        return None;
    }
    Some(())
}

/// Convert a validated domain or raw cached slug into a strictly safe cache filename stem
/// (`[a-z0-9._-]`, never containing path separators or `..`).
pub fn cache_slug_for_domain(domain_or_slug: &str) -> Option<String> {
    let trimmed = domain_or_slug
        .trim()
        .strip_prefix(CACHED_ICON_PREFIX)
        .unwrap_or(domain_or_slug.trim())
        .to_ascii_lowercase();
    if trimmed.is_empty() || trimmed.len() > 120 || trimmed.contains("..") {
        return None;
    }
    if trimmed
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '.' || c == '-' || c == '_')
        && trimmed.chars().next()?.is_ascii_alphanumeric()
    {
        Some(trimmed)
    } else {
        None
    }
}

/// Build the full on-disk PNG cache path for a sanitized slug.
pub fn cache_file_path(slug: &str) -> Option<PathBuf> {
    let safe = cache_slug_for_domain(slug)?;
    Some(icon_cache_dir().join(format!("{safe}.png")))
}

/// Extract the cached domain slug if `custom_icon` is a `cached:<slug>` reference.
pub fn extract_cached_slug(custom_icon: Option<&str>) -> Option<String> {
    let raw = custom_icon?.trim();
    let rest = raw.strip_prefix(CACHED_ICON_PREFIX)?;
    cache_slug_for_domain(rest)
}

/// Look up a cached logo handle in RAM, loading from `~/.config/norythmpasswd/icon_cache/<slug>.png`
/// at most once per slug (O(1) Arc handle clone on every subsequent `view()` frame, zero per-frame disk I/O).
pub fn cached_logo_handle(slug: &str) -> Option<image::Handle> {
    let safe = cache_slug_for_domain(slug)?;
    if let Ok(guard) = cache_map().read() {
        if let Some(entry) = guard.get(&safe) {
            return entry.clone();
        }
    }

    let loaded = cache_file_path(&safe)
        .and_then(|p| std::fs::read(p).ok())
        .filter(|bytes| validate_png_bytes(bytes).is_ok())
        .map(image::Handle::from_bytes);

    if let Ok(mut guard) = cache_map().write() {
        guard.insert(safe, loaded.clone());
    }
    loaded
}

/// Validate that downloaded bytes are a genuine, non-tiny PNG within `MAX_ICON_BYTES`.
pub fn validate_png_bytes(bytes: &[u8]) -> Result<(u32, u32), String> {
    if bytes.is_empty() || bytes.len() > MAX_ICON_BYTES {
        return Err("Icon exceeds 256 KB limit or is empty".to_string());
    }
    if bytes.len() < 24 || &bytes[0..8] != b"\x89PNG\r\n\x1a\n" {
        return Err("Not a valid PNG image".to_string());
    }
    let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    let reader = decoder
        .read_info()
        .map_err(|e| format!("Invalid PNG header: {e}"))?;
    let info = reader.info();
    if info.width < 16 || info.height < 16 || info.width > 1024 || info.height > 1024 {
        return Err(format!("Unsupported icon dimensions: {}x{}", info.width, info.height));
    }
    Ok((info.width, info.height))
}

/// Fetch a high-res PNG logo for `query` (service name or domain) from reliable favicon endpoints,
/// validate bytes & size cap (`<= 256 KB`), save privately to `~/.config/norythmpasswd/icon_cache/<slug>.png`,
/// warm the RAM handle cache, and return `cached:<slug>`.
pub async fn fetch_and_cache_logo(query: String) -> Result<String, String> {
    let domain = normalize_domain_candidate(&query)
        .ok_or_else(|| "Enter a valid service name or domain (e.g. guns.lol)".to_string())?;
    let slug = cache_slug_for_domain(&domain)
        .ok_or_else(|| "Invalid icon cache slug".to_string())?;

    // Fast path: already cached on disk — zero network traffic!
    if let Some(path) = cache_file_path(&slug) {
        if let Ok(existing) = tokio::fs::read(&path).await {
            if validate_png_bytes(&existing).is_ok() {
                if let Ok(mut guard) = cache_map().write() {
                    guard.insert(slug.clone(), Some(image::Handle::from_bytes(existing)));
                }
                return Ok(format!("{CACHED_ICON_PREFIX}{slug}"));
            }
        }
    }

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(7))
        .redirect(reqwest::redirect::Policy::limited(4))
        .user_agent("NorythmPasswd/3.0")
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let endpoints = [
        format!("https://www.google.com/s2/favicons?domain={domain}&sz=128"),
        format!("https://icon.horse/icon/{domain}"),
        format!("https://icons.duckduckgo.com/ip3/{domain}.ico"),
    ];

    let mut fetched_png: Option<Vec<u8>> = None;
    let mut last_err = String::from("No logo found");

    for url in &endpoints {
        match client.get(url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Some(cl) = resp.content_length() {
                    if cl as usize > MAX_ICON_BYTES {
                        last_err = "Remote icon exceeded 256 KB limit".to_string();
                        continue;
                    }
                }
                match resp.bytes().await {
                    Ok(body) => {
                        if body.len() > MAX_ICON_BYTES {
                            last_err = "Remote icon exceeded 256 KB limit".to_string();
                            continue;
                        }
                        if validate_png_bytes(&body).is_ok() {
                            fetched_png = Some(body.to_vec());
                            break;
                        } else {
                            last_err = "Endpoint did not return a valid PNG logo".to_string();
                        }
                    }
                    Err(e) => last_err = format!("Download failed: {e}"),
                }
            }
            Ok(resp) => last_err = format!("HTTP {}", resp.status().as_u16()),
            Err(e) => last_err = format!("Network error: {e}"),
        }
    }

    let png_bytes = fetched_png.ok_or(last_err)?;
    let path = cache_file_path(&slug).ok_or_else(|| "Invalid cache path".to_string())?;
    if let Some(parent) = path.parent() {
        let _ = tokio::fs::create_dir_all(parent).await;
    }

    let bytes_for_disk = png_bytes.clone();
    tokio::task::spawn_blocking(move || vault::write_file_atomic_private_sync(&path, &bytes_for_disk))
        .await
        .map_err(|e| format!("Cache write join error: {e}"))?
        .map_err(|e| format!("Cache write failed: {e}"))?;

    if let Ok(mut guard) = cache_map().write() {
        guard.insert(slug.clone(), Some(image::Handle::from_bytes(png_bytes)));
    }

    Ok(format!("{CACHED_ICON_PREFIX}{slug}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn domain_and_cache_slug_sanitization_blocks_traversal_and_normalizes() {
        assert_eq!(
            normalize_domain_candidate("https://www.Guns.lol/user").as_deref(),
            Some("guns.lol")
        );
        assert_eq!(
            normalize_domain_candidate("minehut.com (Alt)").as_deref(),
            Some("minehut.com")
        );
        assert_eq!(
            normalize_domain_candidate("HackerOne").as_deref(),
            Some("hackerone.com")
        );
        // Reject unsafe hosts, IPs, localhost, empty
        assert_eq!(normalize_domain_candidate(""), None);
        assert_eq!(normalize_domain_candidate("localhost"), None);
        assert_eq!(normalize_domain_candidate("127.0.0.1"), None);
        assert_eq!(normalize_domain_candidate("192.168.1.1"), None);
        assert_eq!(normalize_domain_candidate("../etc/passwd"), None);

        // Cache slug strictly forbids traversal or slashes
        assert_eq!(cache_slug_for_domain("guns.lol").as_deref(), Some("guns.lol"));
        assert_eq!(
            cache_slug_for_domain("cached:guns.lol").as_deref(),
            Some("guns.lol")
        );
        assert_eq!(cache_slug_for_domain("../evil"), None);
        assert_eq!(cache_slug_for_domain("foo/bar"), None);
        assert_eq!(cache_slug_for_domain("foo\\bar"), None);
        assert_eq!(
            extract_cached_slug(Some("cached:minehut.com")).as_deref(),
            Some("minehut.com")
        );
        assert_eq!(extract_cached_slug(Some("github")), None);
    }

    #[test]
    fn png_validator_rejects_oversized_and_non_png_payloads() {
        assert!(validate_png_bytes(b"not a png").is_err());
        assert!(validate_png_bytes(&vec![0u8; MAX_ICON_BYTES + 1]).is_err());
    }
}
