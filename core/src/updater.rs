use std::fmt;
#[cfg(feature = "updater")]
use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const DEFAULT_UPDATE_REPO: &str = "Norythm/NorythmPasswd";
pub const CHECKSUMS_ASSET_NAME: &str = "SHA256SUMS.txt";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: String,
    pub download_url: String,
    pub checksum_url: String,
    pub asset_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate,
    NoReleases,
    Available(UpdateInfo),
}

pub fn is_no_releases_status(status_code: u16) -> bool {
    status_code == 404
}

const ALLOWED_UPDATE_HOSTS: &[&str] = &[
    "github.com",
    "api.github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];

/// Validate that a release asset filename is a clean single path component (no traversal).
pub fn validate_asset_name(name: &str) -> Result<&str, UpdaterError> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains("..")
        || trimmed.contains('\0')
    {
        return Err(UpdaterError::AssetNotFound(format!(
            "unsafe asset filename: {name}"
        )));
    }
    Ok(trimmed)
}

/// Validate that an update URL uses HTTPS and points to an allowlisted GitHub release host.
pub fn validate_update_url(raw_url: &str) -> Result<(), UpdaterError> {
    let rest = raw_url
        .trim()
        .strip_prefix("https://")
        .ok_or_else(|| UpdaterError::Http(format!("update URL must use HTTPS: {raw_url}")))?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    if authority.is_empty() || authority.contains('@') {
        return Err(UpdaterError::Http(format!(
            "invalid update URL authority: {raw_url}"
        )));
    }
    let host = authority
        .split(':')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    if !ALLOWED_UPDATE_HOSTS.iter().any(|allowed| *allowed == host) {
        return Err(UpdaterError::Http(format!(
            "disallowed update host: {host}"
        )));
    }
    Ok(())
}

#[derive(Debug)]
pub enum UpdaterError {
    InvalidRepo(String),
    Http(String),
    Io(std::io::Error),
    Parse(String),
    AssetNotFound(String),
    ChecksumMissing(String),
    ChecksumMismatch { expected: String, actual: String },
}

impl fmt::Display for UpdaterError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRepo(r) => write!(f, "invalid GitHub repository slug: {r}"),
            Self::Http(e) => write!(f, "update network error: {e}"),
            Self::Io(e) => write!(f, "update I/O error: {e}"),
            Self::Parse(e) => write!(f, "update parse error: {e}"),
            Self::AssetNotFound(a) => write!(f, "release asset not found: {a}"),
            Self::ChecksumMissing(a) => {
                write!(f, "SHA-256 entry missing for '{a}' in {CHECKSUMS_ASSET_NAME}")
            }
            Self::ChecksumMismatch { expected, actual } => write!(
                f,
                "SHA-256 verification failed (expected {expected}, got {actual})"
            ),
        }
    }
}

impl std::error::Error for UpdaterError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for UpdaterError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct SemVer {
    major: u64,
    minor: u64,
    patch: u64,
    prerelease: Vec<String>,
}

fn parse_semver_full(tag: &str) -> Option<SemVer> {
    let trimmed = tag.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let without_build = stripped.split('+').next()?.trim();
    let (core, pre_opt) = match without_build.split_once('-') {
        Some((c, pre)) => (c.trim(), Some(pre.trim())),
        None => (without_build, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    let prerelease = match pre_opt {
        Some(pre) if !pre.is_empty() => pre
            .split('.')
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .collect(),
        _ => Vec::new(),
    };
    Some(SemVer {
        major,
        minor,
        patch,
        prerelease,
    })
}

fn cmp_prerelease(a: &[String], b: &[String]) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    match (a.is_empty(), b.is_empty()) {
        (true, true) => return Ordering::Equal,
        (true, false) => return Ordering::Greater, // 1.0.0 > 1.0.0-rc.1
        (false, true) => return Ordering::Less,    // 1.0.0-rc.1 < 1.0.0
        (false, false) => {}
    }
    for (ia, ib) in a.iter().zip(b.iter()) {
        let ord = match (ia.parse::<u64>(), ib.parse::<u64>()) {
            (Ok(na), Ok(nb)) => na.cmp(&nb),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
            (Err(_), Err(_)) => ia.cmp(ib),
        };
        if ord != Ordering::Equal {
            return ord;
        }
    }
    a.len().cmp(&b.len())
}

/// Parse a `vX.Y.Z` or `X.Y.Z` semver tag (ignoring optional pre-release/build suffix).
pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let v = parse_semver_full(tag)?;
    Some((v.major, v.minor, v.patch))
}

/// Returns `true` iff `latest` is strictly newer than `current` (following SemVer 2.0
/// including pre-release precedence, so `1.0.0 > 1.0.0-rc.1` and `1.0.0-rc.2 > 1.0.0-rc.1`).
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some(cur), Some(lat)) = (parse_semver_full(current), parse_semver_full(latest)) else {
        return false;
    };
    match (lat.major, lat.minor, lat.patch).cmp(&(cur.major, cur.minor, cur.patch)) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => {
            cmp_prerelease(&lat.prerelease, &cur.prerelease) == std::cmp::Ordering::Greater
        }
    }
}

pub fn expected_platform_asset_name() -> &'static str {
    #[cfg(target_os = "windows")]
    {
        "norythmpasswd-windows-x86_64.exe"
    }
    #[cfg(not(target_os = "windows"))]
    {
        "norythmpasswd-linux-x86_64"
    }
}

/// Parse standard `sha256sum` output (`<64-hex>  <filename>` or `<64-hex> *<filename>`)
/// and return the lowercase 64-char SHA-256 hex digest for `asset_name`.
pub fn parse_sha256sums(content: &str, asset_name: &str) -> Option<String> {
    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut parts = line.split_whitespace();
        let (Some(hash), Some(name)) = (parts.next(), parts.next()) else {
            continue;
        };
        if hash.len() != 64 || !hash.chars().all(|c| c.is_ascii_hexdigit()) {
            continue;
        }
        let clean_name = name
            .trim_start_matches('*')
            .trim_start_matches("./")
            .trim_start_matches(".\\");
        let base_name = clean_name
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or(clean_name);
        if base_name == asset_name {
            return Some(hash.to_ascii_lowercase());
        }
    }
    None
}

/// Verify that `bytes` match `expected_hex` (64-char SHA-256 hex).
pub fn verify_bytes_sha256(bytes: &[u8], expected_hex: &str) -> Result<(), UpdaterError> {
    let actual = hex::encode(Sha256::digest(bytes));
    let expected = expected_hex.trim().to_ascii_lowercase();
    if actual != expected {
        return Err(UpdaterError::ChecksumMismatch { expected, actual });
    }
    Ok(())
}

#[cfg(feature = "updater")]
#[derive(Debug, Deserialize)]
struct GithubAsset {
    name: String,
    browser_download_url: String,
}

#[cfg(feature = "updater")]
#[derive(Debug, Deserialize)]
struct GithubRelease {
    tag_name: String,
    #[serde(default)]
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GithubAsset>,
}

#[cfg(feature = "updater")]
const MAX_UPDATE_BINARY_BYTES: u64 = 256 * 1024 * 1024;

#[cfg(feature = "updater")]
fn build_http_client(timeout_secs: u64) -> Result<reqwest::Client, UpdaterError> {
    let redirect_policy = reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 {
            return attempt.error("too many redirects");
        }
        if let Err(err) = validate_update_url(attempt.url().as_str()) {
            return attempt.error(err);
        }
        attempt.follow()
    });
    reqwest::Client::builder()
        .user_agent("NorythmPasswd")
        .redirect(redirect_policy)
        .connect_timeout(std::time::Duration::from_secs(15))
        .timeout(std::time::Duration::from_secs(timeout_secs))
        .build()
        .map_err(|e| UpdaterError::Http(e.to_string()))
}

/// Query GitHub Releases (`https://api.github.com/repos/{repo}/releases/latest`) over pure-Rust
/// TLS (`rustls`), returning `Ok(UpdateCheck::Available(UpdateInfo))` if a newer release with a
/// matching platform asset + `SHA256SUMS.txt` exists, `Ok(UpdateCheck::NoReleases)` on HTTP 404,
/// or `Ok(UpdateCheck::UpToDate)` if the latest release is not newer than `current_version`.
#[cfg(feature = "updater")]
pub async fn check_for_update(
    repo: &str,
    current_version: &str,
) -> Result<UpdateCheck, UpdaterError> {
    let clean_repo = repo.trim();
    let mut segs = clean_repo.split('/');
    let owner = segs.next().unwrap_or("");
    let name = segs.next().unwrap_or("");
    if owner.is_empty()
        || name.is_empty()
        || segs.next().is_some()
        || clean_repo.contains(char::is_whitespace)
    {
        return Err(UpdaterError::InvalidRepo(clean_repo.to_string()));
    }

    let url = format!("https://api.github.com/repos/{clean_repo}/releases/latest");
    let client = build_http_client(30)?;
    let resp = client
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .send()
        .await
        .map_err(|e| UpdaterError::Http(e.to_string()))?;

    if is_no_releases_status(resp.status().as_u16()) {
        return Ok(UpdateCheck::NoReleases);
    }

    if !resp.status().is_success() {
        return Err(UpdaterError::Http(format!(
            "GitHub API returned HTTP {}",
            resp.status()
        )));
    }

    let text = resp
        .text()
        .await
        .map_err(|e| UpdaterError::Http(e.to_string()))?;
    let release: GithubRelease =
        serde_json::from_str(&text).map_err(|e| UpdaterError::Parse(e.to_string()))?;

    if !is_newer_version(current_version, &release.tag_name) {
        return Ok(UpdateCheck::UpToDate);
    }

    let asset_name = expected_platform_asset_name();
    let bin_asset = release
        .assets
        .iter()
        .find(|a| a.name == asset_name)
        .ok_or_else(|| UpdaterError::AssetNotFound(asset_name.to_string()))?;

    let checksum_asset = release
        .assets
        .iter()
        .find(|a| a.name == CHECKSUMS_ASSET_NAME)
        .ok_or_else(|| UpdaterError::AssetNotFound(CHECKSUMS_ASSET_NAME.to_string()))?;

    let clean_version = release
        .tag_name
        .trim()
        .trim_start_matches(['v', 'V'])
        .to_string();

    Ok(UpdateCheck::Available(UpdateInfo {
        version: clean_version,
        notes: release.body.unwrap_or_default().trim().to_string(),
        download_url: bin_asset.browser_download_url.clone(),
        checksum_url: checksum_asset.browser_download_url.clone(),
        asset_name: bin_asset.name.clone(),
    }))
}

#[cfg(feature = "updater")]
fn private_update_staging_dir() -> PathBuf {
    if let Some(base) = directories::BaseDirs::new() {
        return base.cache_dir().join("norythmpasswd").join("updates");
    }
    std::env::temp_dir().join(format!("norythmpasswd-updates-{}", std::process::id()))
}

/// Download `SHA256SUMS.txt` and the release binary to a private staging file (`0o700` on Unix),
/// strictly verifying HTTPS GitHub hosts, safe asset names, and SHA-256 before returning the
/// verified executable path. Deletes the staged file on any mismatch.
#[cfg(feature = "updater")]
pub async fn download_and_verify_update(info: &UpdateInfo) -> Result<PathBuf, UpdaterError> {
    use rand::{rngs::OsRng, RngCore};
    use tokio::io::AsyncWriteExt;

    let clean_asset = validate_asset_name(&info.asset_name)?;
    validate_update_url(&info.checksum_url)?;
    validate_update_url(&info.download_url)?;

    let meta_client = build_http_client(30)?;
    let dl_client = build_http_client(300)?;

    // 1. Fetch & parse SHA256SUMS.txt
    let sums_resp = meta_client
        .get(&info.checksum_url)
        .send()
        .await
        .map_err(|e| UpdaterError::Http(e.to_string()))?;
    if !sums_resp.status().is_success() {
        return Err(UpdaterError::Http(format!(
            "failed to download {CHECKSUMS_ASSET_NAME}: HTTP {}",
            sums_resp.status()
        )));
    }
    let sums_text = sums_resp
        .text()
        .await
        .map_err(|e| UpdaterError::Http(e.to_string()))?;
    let expected_hash = parse_sha256sums(&sums_text, clean_asset)
        .ok_or_else(|| UpdaterError::ChecksumMissing(clean_asset.to_string()))?;

    // 2. Prepare private 0o700 staging file before streaming download
    let stage_dir = private_update_staging_dir();
    crate::vault::ensure_private_dir(&stage_dir).await?;

    let mut rand_bytes = [0u8; 8];
    OsRng.fill_bytes(&mut rand_bytes);
    let tmp_path = stage_dir.join(format!("update-{}-{clean_asset}", hex::encode(rand_bytes)));

    let mut opts = tokio::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        opts.mode(0o700);
    }
    let mut file = opts.open(&tmp_path).await?;

    // 3. Stream binary chunks to disk while computing incremental SHA-256
    let stream_res: Result<String, UpdaterError> = async {
        let mut bin_resp = dl_client
            .get(&info.download_url)
            .send()
            .await
            .map_err(|e| UpdaterError::Http(e.to_string()))?;
        if !bin_resp.status().is_success() {
            return Err(UpdaterError::Http(format!(
                "failed to download {clean_asset}: HTTP {}",
                bin_resp.status()
            )));
        }
        let mut hasher = Sha256::new();
        let mut total_bytes: u64 = 0;
        while let Some(chunk) = bin_resp
            .chunk()
            .await
            .map_err(|e| UpdaterError::Http(e.to_string()))?
        {
            total_bytes = total_bytes.saturating_add(chunk.len() as u64);
            if total_bytes > MAX_UPDATE_BINARY_BYTES {
                return Err(UpdaterError::Http(format!(
                    "update binary exceeds maximum allowed size ({MAX_UPDATE_BINARY_BYTES} bytes)"
                )));
            }
            hasher.update(&chunk);
            file.write_all(&chunk).await?;
        }
        file.sync_all().await?;
        Ok(hex::encode(hasher.finalize()))
    }
    .await;
    drop(file);

    let actual_hash = match stream_res {
        Ok(h) => h,
        Err(err) => {
            let _ = tokio::fs::remove_file(&tmp_path).await;
            return Err(err);
        }
    };

    let expected_lower = expected_hash.trim().to_ascii_lowercase();
    if actual_hash != expected_lower {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(UpdaterError::ChecksumMismatch {
            expected: expected_lower,
            actual: actual_hash,
        });
    }

    Ok(tmp_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_parsing_and_comparison() {
        assert_eq!(parse_semver("0.1.0"), Some((0, 1, 0)));
        assert_eq!(parse_semver("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(parse_semver("V2.10.4-rc1+build9"), Some((2, 10, 4)));
        assert_eq!(parse_semver("v1.2"), None);
        assert_eq!(parse_semver("not-a-version"), None);

        assert!(is_newer_version("0.1.0", "v0.1.1"));
        assert!(is_newer_version("0.1.9", "v0.2.0"));
        assert!(is_newer_version("0.9.9", "1.0.0"));
        assert!(!is_newer_version("1.2.3", "v1.2.3"));
        assert!(!is_newer_version("1.2.4", "v1.2.3"));
        assert!(!is_newer_version("1.2.0", "invalid"));
        // Pre-release SemVer precedence
        assert!(is_newer_version("1.0.0-rc.1", "1.0.0"));
        assert!(is_newer_version("1.0.0-rc.1", "1.0.0-rc.2"));
        assert!(!is_newer_version("1.0.0", "1.0.0-rc.1"));
    }

    #[test]
    fn sha256sums_parsing_handles_standard_and_binary_formats() {
        let hash_linux = "a".repeat(64);
        let hash_win = "B".repeat(64);
        let sums = format!(
            "# release checksums\n\
             malformed-single-token-line\n\
             {hash_linux}  norythmpasswd-linux-x86_64\n\
             {hash_win} *./norythmpasswd-windows-x86_64.exe\n\
             invalidshort  bad-asset\n"
        );

        assert_eq!(
            parse_sha256sums(&sums, "norythmpasswd-linux-x86_64").as_deref(),
            Some(hash_linux.as_str())
        );
        assert_eq!(
            parse_sha256sums(&sums, "norythmpasswd-windows-x86_64.exe").as_deref(),
            Some("b".repeat(64).as_str())
        );
        assert_eq!(parse_sha256sums(&sums, "missing-asset"), None);
        assert_eq!(parse_sha256sums(&sums, "bad-asset"), None);
    }

    #[test]
    fn sha256_verification_passes_and_rejects_tampered_payload() {
        let payload = b"NorythmPasswd-verified-binary-bytes";
        let expected = hex::encode(Sha256::digest(payload));

        assert!(verify_bytes_sha256(payload, &expected).is_ok());
        assert!(verify_bytes_sha256(payload, &expected.to_uppercase()).is_ok());

        let tampered = b"NorythmPasswd-TAMPERED-binary-bytes";
        let err = verify_bytes_sha256(tampered, &expected).expect_err("must reject tamper");
        assert!(matches!(err, UpdaterError::ChecksumMismatch { .. }));
    }

    #[test]
    fn http_404_classified_as_no_releases() {
        assert!(is_no_releases_status(404));
        assert!(!is_no_releases_status(200));
        assert!(!is_no_releases_status(500));
    }

    #[test]
    fn validates_update_urls_and_asset_names() {
        assert!(validate_update_url(
            "https://github.com/Norythm/NorythmPasswd/releases/download/v1.0.0/SHA256SUMS.txt"
        )
        .is_ok());
        assert!(validate_update_url(
            "https://objects.githubusercontent.com/github-production-release-asset-123/bin"
        )
        .is_ok());
        assert!(validate_update_url("http://github.com/Norythm/NorythmPasswd").is_err());
        assert!(validate_update_url("https://evil.example.com/payload").is_err());
        assert!(validate_update_url("https://github.com@evil.example.com/payload").is_err());

        assert_eq!(
            validate_asset_name("norythmpasswd-linux-x86_64").unwrap(),
            "norythmpasswd-linux-x86_64"
        );
        assert!(validate_asset_name("../evil").is_err());
        assert!(validate_asset_name("dir/bin").is_err());
        assert!(validate_asset_name(r"dir\bin.exe").is_err());
        assert!(validate_asset_name("").is_err());
    }
}
