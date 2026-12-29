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

/// Parse a `vX.Y.Z` or `X.Y.Z` semver tag (ignoring optional pre-release/build suffix).
pub fn parse_semver(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core = stripped.split(['-', '+']).next()?.trim();
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next()?.parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Returns `true` iff `latest` is strictly newer than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    match (parse_semver(current), parse_semver(latest)) {
        (Some(cur), Some(lat)) => lat > cur,
        _ => false,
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
        let hash = parts.next()?;
        let name = parts.next()?;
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
fn build_http_client() -> Result<reqwest::Client, UpdaterError> {
    reqwest::Client::builder()
        .user_agent("NorythmPasswd")
        .timeout(std::time::Duration::from_secs(30))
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
    let client = build_http_client()?;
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

/// Download `SHA256SUMS.txt` and the release binary to a temporary file, strictly verifying
/// SHA-256 before returning the verified executable path. Deletes the temp file on any mismatch.
#[cfg(feature = "updater")]
pub async fn download_and_verify_update(info: &UpdateInfo) -> Result<PathBuf, UpdaterError> {
    let client = build_http_client()?;

    // 1. Fetch & parse SHA256SUMS.txt
    let sums_resp = client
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
    let expected_hash = parse_sha256sums(&sums_text, &info.asset_name)
        .ok_or_else(|| UpdaterError::ChecksumMissing(info.asset_name.clone()))?;

    // 2. Download binary bytes
    let bin_resp = client
        .get(&info.download_url)
        .send()
        .await
        .map_err(|e| UpdaterError::Http(e.to_string()))?;
    if !bin_resp.status().is_success() {
        return Err(UpdaterError::Http(format!(
            "failed to download {}: HTTP {}",
            info.asset_name,
            bin_resp.status()
        )));
    }
    let bytes = bin_resp
        .bytes()
        .await
        .map_err(|e| UpdaterError::Http(e.to_string()))?;

    // 3. Write to temp file and strictly verify SHA-256 (delete temp file on mismatch)
    let tmp_path = std::env::temp_dir().join(format!(
        "norythmpasswd-update-{}-{}",
        std::process::id(),
        info.asset_name
    ));
    tokio::fs::write(&tmp_path, &bytes).await?;

    if let Err(err) = verify_bytes_sha256(&bytes, &expected_hash) {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err);
    }

    // Re-read from disk to guarantee on-disk bytes match expected SHA-256
    let on_disk = tokio::fs::read(&tmp_path).await?;
    if let Err(err) = verify_bytes_sha256(&on_disk, &expected_hash) {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err);
    }

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        tokio::fs::set_permissions(&tmp_path, perms).await?;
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
    }

    #[test]
    fn sha256sums_parsing_handles_standard_and_binary_formats() {
        let hash_linux = "a".repeat(64);
        let hash_win = "B".repeat(64);
        let sums = format!(
            "# release checksums\n\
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
}
