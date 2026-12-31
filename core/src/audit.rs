use std::collections::HashMap;
use std::fmt;

pub use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use sha2::{Digest as Sha2Digest, Sha256};

use crate::passgen::{evaluate_strength, StrengthTier};
use crate::vault::VaultPayload;

pub const STALE_PASSWORD_DAYS: i64 = 180;

#[derive(Debug, Clone, PartialEq)]
pub struct WeakEntry {
    pub platform: String,
    pub entropy_bits: f64,
    pub tier: StrengthTier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReusedGroup {
    pub platforms: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaleEntry {
    pub platform: String,
    pub last_modified: String,
    pub age_days: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuditReport {
    pub score: u8,
    pub total_entries: usize,
    pub weak_entries: Vec<WeakEntry>,
    pub reused_groups: Vec<ReusedGroup>,
    pub stale_entries: Vec<StaleEntry>,
    pub missing_totp: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BreachedEntry {
    pub platform: String,
    pub breach_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuditError {
    Http(String),
    InvalidResponse(String),
}

impl fmt::Display for AuditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Http(e) => write!(f, "HIBP HTTP error: {e}"),
            Self::InvalidResponse(e) => write!(f, "invalid HIBP response: {e}"),
        }
    }
}

impl std::error::Error for AuditError {}

fn parse_last_modified(raw: &str) -> Option<DateTime<Utc>> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if let Ok(dt) = DateTime::parse_from_rfc3339(s) {
        return Some(dt.with_timezone(&Utc));
    }
    if let Ok(epoch) = s.parse::<i64>() {
        if epoch > 10_000_000_000 {
            return Utc.timestamp_millis_opt(epoch).single();
        }
        return Utc.timestamp_opt(epoch, 0).single();
    }
    if let Ok(date) = NaiveDate::parse_from_str(s, "%Y-%m-%d") {
        return date.and_hms_opt(0, 0, 0).map(|ndt| Utc.from_utc_datetime(&ndt));
    }
    None
}

pub fn audit_vault(payload: &VaultPayload, now_utc: DateTime<Utc>) -> AuditReport {
    let total_entries = payload.vault.len();
    if total_entries == 0 {
        return AuditReport {
            score: 100,
            total_entries: 0,
            weak_entries: Vec::new(),
            reused_groups: Vec::new(),
            stale_entries: Vec::new(),
            missing_totp: Vec::new(),
        };
    }

    let mut weak_entries = Vec::new();
    let mut password_groups: HashMap<[u8; 32], Vec<String>> = HashMap::new();
    let mut stale_entries = Vec::new();
    let mut missing_totp = Vec::new();

    for (platform, entry) in &payload.vault {
        let strength = evaluate_strength(&entry.password);
        if matches!(strength.tier, StrengthTier::VeryWeak | StrengthTier::Weak) {
            weak_entries.push(WeakEntry {
                platform: platform.clone(),
                entropy_bits: strength.entropy_bits,
                tier: strength.tier,
            });
        }

        if !entry.password.is_empty() {
            let digest: [u8; 32] = Sha256::digest(entry.password.as_bytes()).into();
            password_groups
                .entry(digest)
                .or_default()
                .push(platform.clone());
        }

        if let Some(modified_utc) = parse_last_modified(&entry.last_modified) {
            let age_days = (now_utc - modified_utc).num_days();
            if age_days > STALE_PASSWORD_DAYS {
                stale_entries.push(StaleEntry {
                    platform: platform.clone(),
                    last_modified: entry.last_modified.clone(),
                    age_days,
                });
            }
        }

        if entry.totp_secret.trim().is_empty() {
            missing_totp.push(platform.clone());
        }
    }

    weak_entries.sort_by(|a, b| {
        a.entropy_bits
            .total_cmp(&b.entropy_bits)
            .then_with(|| {
                crate::vault::natural_cmp_ignore_ascii_case(
                    payload.login_display_name(&a.platform),
                    payload.login_display_name(&b.platform),
                )
            })
            .then_with(|| a.platform.cmp(&b.platform))
    });

    let mut reused_groups: Vec<ReusedGroup> = password_groups
        .into_values()
        .filter(|platforms| platforms.len() >= 2)
        .map(|mut platforms| {
            platforms.sort_by(|a, b| {
                crate::vault::natural_cmp_ignore_ascii_case(
                    payload.login_display_name(a),
                    payload.login_display_name(b),
                )
                .then_with(|| a.cmp(b))
            });
            ReusedGroup { platforms }
        })
        .collect();
    reused_groups.sort_by(|a, b| a.platforms.cmp(&b.platforms));

    stale_entries.sort_by(|a, b| {
        b.age_days
            .cmp(&a.age_days)
            .then_with(|| {
                crate::vault::natural_cmp_ignore_ascii_case(
                    payload.login_display_name(&a.platform),
                    payload.login_display_name(&b.platform),
                )
            })
            .then_with(|| a.platform.cmp(&b.platform))
    });
    missing_totp.sort_by(|a, b| {
        crate::vault::natural_cmp_ignore_ascii_case(
            payload.login_display_name(a),
            payload.login_display_name(b),
        )
        .then_with(|| a.cmp(b))
    });

    let reused_entry_count: usize = reused_groups.iter().map(|g| g.platforms.len()).sum();
    let total_f = total_entries as f64;

    let weak_penalty = (((weak_entries.len() as f64) / total_f) * 40.0).ceil() as u8;
    let reused_penalty = (((reused_entry_count as f64) / total_f) * 30.0).ceil() as u8;
    let stale_penalty = (((stale_entries.len() as f64) / total_f) * 15.0).ceil() as u8;
    let totp_penalty = (((missing_totp.len() as f64) / total_f) * 15.0).ceil() as u8;

    let total_penalty = weak_penalty
        .min(40)
        .saturating_add(reused_penalty.min(30))
        .saturating_add(stale_penalty.min(15))
        .saturating_add(totp_penalty.min(15));
    let score = 100u8.saturating_sub(total_penalty);

    AuditReport {
        score,
        total_entries,
        weak_entries,
        reused_groups,
        stale_entries,
        missing_totp,
    }
}

#[cfg(feature = "hibp")]
mod hibp_impl {
    use std::collections::HashMap;
    use std::time::Duration;

    use sha1::{Digest as Sha1Digest, Sha1};

    use super::{AuditError, BreachedEntry};
    use crate::vault::VaultPayload;

    const HIBP_RANGE_BASE_URL: &str = "https://api.pwnedpasswords.com/range";
    const USER_AGENT: &str = "NorythmPasswd-Audit/0.1";

    pub(super) fn sha1_hex_upper(password: &str) -> String {
        let digest = Sha1::digest(password.as_bytes());
        hex::encode_upper(digest)
    }

    pub(super) fn parse_hibp_range_response(body: &str, suffix_upper: &str) -> u64 {
        for line in body.lines() {
            let trimmed = line.trim();
            if let Some((suffix, count_str)) = trimmed.split_once(':') {
                if suffix.trim().eq_ignore_ascii_case(suffix_upper) {
                    if let Ok(count) = count_str.trim().parse::<u64>() {
                        if count > 0 {
                            return count;
                        }
                    }
                }
            }
        }
        0
    }

    fn build_client() -> Result<reqwest::Client, AuditError> {
        reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|e| AuditError::Http(e.to_string()))
    }

    async fn fetch_prefix_range(
        client: &reqwest::Client,
        base_url: &str,
        prefix: &str,
    ) -> Result<String, AuditError> {
        let url = format!("{}/{prefix}", base_url.trim_end_matches('/'));
        let resp = client
            .get(&url)
            .header("Add-Padding", "true")
            .send()
            .await
            .map_err(|e| AuditError::Http(e.to_string()))?;

        if !resp.status().is_success() {
            return Err(AuditError::InvalidResponse(format!(
                "unexpected HTTP status {}",
                resp.status()
            )));
        }
        resp.text()
            .await
            .map_err(|e| AuditError::Http(e.to_string()))
    }

    pub async fn check_password_hibp_with_base(
        password: &str,
        base_url: &str,
    ) -> Result<u64, AuditError> {
        if password.is_empty() {
            return Ok(0);
        }
        let hash = sha1_hex_upper(password);
        let (prefix, suffix) = hash.split_at(5);
        let client = build_client()?;
        let body = fetch_prefix_range(&client, base_url, prefix).await?;
        Ok(parse_hibp_range_response(&body, suffix))
    }

    pub async fn check_password_hibp(password: &str) -> Result<u64, AuditError> {
        check_password_hibp_with_base(password, HIBP_RANGE_BASE_URL).await
    }

    pub async fn check_vault_hibp_with_base(
        payload: &VaultPayload,
        base_url: &str,
    ) -> Result<Vec<BreachedEntry>, AuditError> {
        // Deduplicate full hashes first, then group unique hashes by their 5-char prefix.
        let mut hash_to_platforms: HashMap<String, Vec<String>> = HashMap::new();
        for (platform, entry) in &payload.vault {
            if entry.password.is_empty() {
                continue;
            }
            let hash = sha1_hex_upper(&entry.password);
            hash_to_platforms
                .entry(hash)
                .or_default()
                .push(platform.clone());
        }

        if hash_to_platforms.is_empty() {
            return Ok(Vec::new());
        }

        let mut prefix_to_hashes: HashMap<String, Vec<String>> = HashMap::new();
        for hash in hash_to_platforms.keys() {
            let prefix = hash[..5].to_string();
            prefix_to_hashes
                .entry(prefix)
                .or_default()
                .push(hash.clone());
        }

        let client = build_client()?;
        let mut breached = Vec::new();

        for (prefix, hashes) in prefix_to_hashes {
            let body = fetch_prefix_range(&client, base_url, &prefix).await?;
            for hash in hashes {
                let suffix = &hash[5..];
                let count = parse_hibp_range_response(&body, suffix);
                if count > 0 {
                    if let Some(platforms) = hash_to_platforms.get(&hash) {
                        for platform in platforms {
                            breached.push(BreachedEntry {
                                platform: platform.clone(),
                                breach_count: count,
                            });
                        }
                    }
                }
            }
        }

        breached.sort_by(|a, b| {
            b.breach_count
                .cmp(&a.breach_count)
                .then_with(|| a.platform.cmp(&b.platform))
        });

        Ok(breached)
    }

    pub async fn check_vault_hibp(payload: &VaultPayload) -> Result<Vec<BreachedEntry>, AuditError> {
        check_vault_hibp_with_base(payload, HIBP_RANGE_BASE_URL).await
    }
}

#[cfg(feature = "hibp")]
pub use hibp_impl::{check_password_hibp, check_vault_hibp};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vault::VaultEntry;

    fn make_entry(password: &str, totp: &str, last_modified: &str) -> VaultEntry {
        let mut entry = VaultEntry::default();
        entry.email = "user@example.com".to_string();
        entry.password = password.to_string();
        entry.totp_secret = totp.to_string();
        entry.last_modified = last_modified.to_string();
        entry
    }

    #[test]
    fn empty_vault_scores_100() {
        let now = Utc.with_ymd_and_hms(2026, 6, 1, 0, 0, 0).unwrap();
        let report = audit_vault(&VaultPayload::default(), now);
        assert_eq!(report.score, 100);
        assert_eq!(report.total_entries, 0);
        assert!(report.weak_entries.is_empty());
        assert!(report.reused_groups.is_empty());
        assert!(report.stale_entries.is_empty());
        assert!(report.missing_totp.is_empty());
    }

    #[test]
    fn offline_audit_detects_weak_reused_stale_and_missing_totp() {
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
        let mut payload = VaultPayload::default();

        // Strong, unique, fresh, with TOTP
        payload.vault.insert(
            "GitHub".to_string(),
            make_entry(
                "X9!kL2#mP8$vQ4@wR7z",
                "JBSWY3DPEHPK3PXP",
                "2026-11-15T00:00:00Z",
            ),
        );
        // Weak + reused + stale (RFC3339 > 180 days) + missing TOTP
        payload.vault.insert(
            "ForumA".to_string(),
            make_entry("123456", "", "2025-01-01T00:00:00Z"),
        );
        // Same weak password (reused) + stale (unix timestamp > 180 days) + has TOTP
        payload.vault.insert(
            "ForumB".to_string(),
            make_entry("123456", "JBSWY3DPEHPK3PXP", "1704067200"),
        );

        let report = audit_vault(&payload, now);
        assert_eq!(report.total_entries, 3);
        assert!(report.score < 100);
        assert_eq!(report.weak_entries.len(), 2);
        assert_eq!(report.reused_groups.len(), 1);
        assert_eq!(
            report.reused_groups[0].platforms,
            vec!["ForumA".to_string(), "ForumB".to_string()]
        );
        assert_eq!(report.stale_entries.len(), 2);
        assert_eq!(report.missing_totp, vec!["ForumA".to_string()]);
    }

    #[test]
    fn clean_vault_scores_100() {
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
        let mut payload = VaultPayload::default();
        payload.vault.insert(
            "ServiceA".to_string(),
            make_entry(
                "A1!b2@C3#d4$E5%f6^G7",
                "JBSWY3DPEHPK3PXP",
                "2026-11-20T00:00:00Z",
            ),
        );
        payload.vault.insert(
            "ServiceB".to_string(),
            make_entry(
                "Z9*y8&X7(w6)V5_u4+T3",
                "GEZDGNBVGY3TQOJQ",
                "2026-10-01T00:00:00Z",
            ),
        );

        let report = audit_vault(&payload, now);
        assert_eq!(report.score, 100);
        assert!(report.weak_entries.is_empty());
        assert!(report.reused_groups.is_empty());
        assert!(report.stale_entries.is_empty());
        assert!(report.missing_totp.is_empty());
    }

    #[cfg(feature = "hibp")]
    #[test]
    fn hibp_sha1_and_padding_parser() {
        // SHA1("password") = 5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8
        let hash = hibp_impl::sha1_hex_upper("password");
        assert_eq!(hash, "5BAA61E4C9B93F3F0682250B6CF8331B7EE68FD8");
        let suffix = &hash[5..];

        let body = format!(
            "00000000000000000000000000000000000:0\r\n{suffix}:3861493\r\nFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFF:0\r\n"
        );
        assert_eq!(
            hibp_impl::parse_hibp_range_response(&body, suffix),
            3_861_493
        );
        // Zero-count padding entry must be ignored
        assert_eq!(
            hibp_impl::parse_hibp_range_response(&body, "00000000000000000000000000000000000"),
            0
        );
    }

    #[cfg(feature = "hibp")]
    #[tokio::test]
    async fn hibp_vault_check_deduplicates_prefixes_and_sends_padding_header() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("local_addr");
        let req_count = Arc::new(AtomicUsize::new(0));
        let req_count_srv = Arc::clone(&req_count);

        let pw_hash = hibp_impl::sha1_hex_upper("password");
        let pw_suffix = pw_hash[5..].to_string();

        let server = tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else {
                    break;
                };
                req_count_srv.fetch_add(1, Ordering::SeqCst);
                let mut buf = [0u8; 2048];
                let n = sock.read(&mut buf).await.unwrap_or(0);
                let req = String::from_utf8_lossy(&buf[..n]).to_string();
                let lower = req.to_lowercase();
                assert!(
                    lower.contains("add-padding: true"),
                    "missing Add-Padding header: {req}"
                );
                let body = if req.contains("/range/5BAA6") {
                    format!(
                        "{pw_suffix}:12345\r\n00000000000000000000000000000000000:0\r\n"
                    )
                } else {
                    "00000000000000000000000000000000000:0\r\n".to_string()
                };
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = sock.write_all(resp.as_bytes()).await;
            }
        });

        let mut payload = VaultPayload::default();
        // Two entries sharing the exact same password -> must query prefix 5BAA6 only once
        payload
            .vault
            .insert("Site1".to_string(), make_entry("password", "", ""));
        payload
            .vault
            .insert("Site2".to_string(), make_entry("password", "", ""));
        payload
            .vault
            .insert("Site3".to_string(), make_entry("UniqueCleanPass!98765", "", ""));

        let base_url = format!("http://{addr}/range");
        let breached = hibp_impl::check_vault_hibp_with_base(&payload, &base_url)
            .await
            .expect("hibp check");
        server.abort();

        // Exactly 2 unique prefixes queried (not 3)
        assert_eq!(req_count.load(Ordering::SeqCst), 2);
        assert_eq!(
            breached,
            vec![
                BreachedEntry {
                    platform: "Site1".to_string(),
                    breach_count: 12_345,
                },
                BreachedEntry {
                    platform: "Site2".to_string(),
                    breach_count: 12_345,
                },
            ]
        );
    }
}
