use std::fmt;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::crypto;

pub const REVOKED_LICENSE_IDS: &[&str] = &[];
pub const DEFAULT_ACTIVATION_ENDPOINT: &str =
    "https://norythmpasswd-license.hazemalgaml.workers.dev";
const DEVICE_HASH_DOMAIN_SEP: &str = "norythmpasswd-device-v1:";

/// Validate an activation API endpoint URL.
/// Requires `https://` in release builds (and only allows loopback `http://` in debug/test builds).
pub fn validate_activation_endpoint(raw: &str) -> Result<String, LicenseError> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(LicenseError::Network(
            "Activation endpoint cannot be empty".to_string(),
        ));
    }
    if let Some(rest) = trimmed.strip_prefix("https://") {
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if host.is_empty() || host.contains('@') {
            return Err(LicenseError::Network(format!(
                "Invalid activation endpoint URL: {trimmed}"
            )));
        }
        return Ok(trimmed.to_string());
    }
    #[cfg(debug_assertions)]
    {
        if let Some(rest) = trimmed.strip_prefix("http://") {
            let host = rest
                .split(['/', '?', '#'])
                .next()
                .unwrap_or("")
                .split(':')
                .next()
                .unwrap_or("");
            if matches!(host, "127.0.0.1" | "localhost") {
                return Ok(trimmed.to_string());
            }
        }
    }
    Err(LicenseError::Network(
        "Activation endpoint must use HTTPS".to_string(),
    ))
}

pub fn resolved_activation_endpoint() -> String {
    if let Ok(env_ep) = std::env::var("NP_LICENSE_API") {
        if let Ok(valid) = validate_activation_endpoint(&env_ep) {
            return valid;
        }
    }
    DEFAULT_ACTIVATION_ENDPOINT.to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicenseTier {
    Free,
    Pro,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LicensePlan {
    Monthly,
    Yearly,
    Lifetime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LicenseClaims {
    pub sub: String,
    pub tier: LicenseTier,
    pub plan: LicensePlan,
    pub issued_at: DateTime<Utc>,
    #[serde(default)]
    pub expires_at: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_hash: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device_name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseStatus {
    Active(LicenseClaims),
    Expired(LicenseClaims),
    Unlicensed,
    Invalid(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProFeature {
    Themes,
    HibpScanner,
    GranularBackups,
    DigitalSafe,
    Wallets,
    MultiVault,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenseError {
    DeviceMismatch,
    InvalidKey(String),
    SwapCooldown {
        retry_after_days: u32,
        message: String,
    },
    Network(String),
    Server(String),
    Parse(String),
}

impl fmt::Display for LicenseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeviceMismatch => write!(
                f,
                "This license is activated on a different device. Activate on this device to use Pro."
            ),
            Self::InvalidKey(msg) => write!(f, "{msg}"),
            Self::SwapCooldown {
                retry_after_days,
                message,
            } => {
                if message.trim().is_empty() {
                    write!(
                        f,
                        "Monthly device swap limit reached. Try again in {retry_after_days} day(s)."
                    )
                } else {
                    write!(f, "{message}")
                }
            }
            Self::Network(e) => write!(f, "Could not reach activation server: {e}"),
            Self::Server(e) => write!(f, "Activation server error: {e}"),
            Self::Parse(e) => write!(f, "Unexpected activation response: {e}"),
        }
    }
}

impl std::error::Error for LicenseError {}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActiveDeviceSlot {
    pub device_hash: String,
    pub device_name: String,
    pub activated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivationResult {
    Activated {
        token: String,
        claims: LicenseClaims,
        active_devices: Vec<ActiveDeviceSlot>,
        max_devices: u32,
    },
    SlotsFull {
        active_devices: Vec<ActiveDeviceSlot>,
        max_devices: u32,
        swaps_remaining: u32,
        cooldown_days: u32,
    },
}

/// Privacy-preserving SHA-256 hash of an external device ID (e.g. Android ANDROID_ID).
pub fn hash_external_device_id(raw_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(DEVICE_HASH_DOMAIN_SEP.as_bytes());
    hasher.update(raw_id.trim().as_bytes());
    hex::encode(hasher.finalize())
}

fn read_local_machine_id() -> String {
    #[cfg(target_os = "linux")]
    {
        for path in ["/etc/machine-id", "/var/lib/dbus/machine-id"] {
            if let Ok(content) = std::fs::read_to_string(path) {
                let trimmed = content.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
        if let Ok(host) = std::fs::read_to_string("/etc/hostname") {
            let trimmed = host.trim();
            if !trimmed.is_empty() {
                return format!("linux-host:{trimmed}");
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SOFTWARE\Microsoft\Cryptography",
                "/v",
                "MachineGuid",
            ])
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    if line.contains("MachineGuid") {
                        if let Some(val) = line.split_whitespace().last() {
                            if !val.trim().is_empty() {
                                return val.trim().to_string();
                            }
                        }
                    }
                }
            }
        }
        if let Ok(name) = std::env::var("COMPUTERNAME") {
            if !name.trim().is_empty() {
                return format!("win-host:{}", name.trim());
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = std::process::Command::new("ioreg")
            .args(["-rd1", "-c", "IOPlatformExpertDevice"])
            .output()
        {
            if output.status.success() {
                let stdout = String::from_utf8_lossy(&output.stdout);
                for line in stdout.lines() {
                    if line.contains("IOPlatformUUID") {
                        if let Some((_, rhs)) = line.split_once('=') {
                            let uuid = rhs.trim().trim_matches('"');
                            if !uuid.is_empty() {
                                return uuid.to_string();
                            }
                        }
                    }
                }
            }
        }
    }

    let host = std::env::var("HOSTNAME")
        .or_else(|_| std::env::var("COMPUTERNAME"))
        .unwrap_or_else(|_| "unknown-host".to_string());
    let user = std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "user".to_string());
    format!("fallback:{}:{host}:{user}", std::env::consts::OS)
}

/// Compute a privacy-preserving local device hash (`SHA-256("norythmpasswd-device-v1:" + machine_id)`).
pub fn compute_local_device_hash() -> String {
    hash_external_device_id(&read_local_machine_id())
}

/// Human-readable label for the current desktop/OS device (shown in device slot lists).
pub fn local_device_name() -> String {
    let raw_host = {
        #[cfg(target_os = "linux")]
        {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or_else(|| std::env::var("HOSTNAME").ok())
        }
        #[cfg(target_os = "windows")]
        {
            std::env::var("COMPUTERNAME").ok()
        }
        #[cfg(not(any(target_os = "linux", target_os = "windows")))]
        {
            std::env::var("HOSTNAME").ok()
        }
    }
    .unwrap_or_else(|| "My Device".to_string());

    let os_label = match std::env::consts::OS {
        "linux" => "Linux",
        "windows" => "Windows",
        "macos" => "macOS",
        other => other,
    };
    format!("{raw_host} ({os_label})")
}

pub fn verify_license(
    token: &str,
    verifying_key: &VerifyingKey,
    now: DateTime<Utc>,
) -> LicenseStatus {
    verify_license_with_revocations(token, verifying_key, now, REVOKED_LICENSE_IDS)
}

pub fn verify_license_with_revocations(
    token: &str,
    verifying_key: &VerifyingKey,
    now: DateTime<Utc>,
    revoked_ids: &[&str],
) -> LicenseStatus {
    let trimmed = token.trim();
    if trimmed.is_empty() {
        return LicenseStatus::Unlicensed;
    }

    let Some(payload_json) = crypto::verify_license_key_with(trimmed, verifying_key) else {
        return LicenseStatus::Invalid("Invalid license key or signature".to_string());
    };

    let claims: LicenseClaims = match serde_json::from_str(&payload_json) {
        Ok(c) => c,
        Err(e) => return LicenseStatus::Invalid(format!("Invalid license data: {e}")),
    };

    if claims.sub.trim().is_empty() {
        return LicenseStatus::Invalid("License owner is empty".to_string());
    }

    if revoked_ids
        .iter()
        .any(|id| id.trim().eq_ignore_ascii_case(claims.sub.trim()))
    {
        return LicenseStatus::Invalid("License has been revoked".to_string());
    }

    match claims.plan {
        LicensePlan::Lifetime => {
            if let Some(exp) = claims.expires_at {
                if now >= exp {
                    return LicenseStatus::Expired(claims);
                }
            }
            LicenseStatus::Active(claims)
        }
        LicensePlan::Monthly | LicensePlan::Yearly => match claims.expires_at {
            Some(exp) if now >= exp => LicenseStatus::Expired(claims),
            Some(_) => LicenseStatus::Active(claims),
            None => LicenseStatus::Invalid("License missing expiration date".to_string()),
        },
    }
}

/// Strictly verify a signed license token against `verifying_key`, revocations, expiry,
/// AND mandatory device binding (`claims.device_hash` must be present and match `current_device_hash`).
pub fn verify_license_for_device_with(
    token: &str,
    verifying_key: &VerifyingKey,
    now: DateTime<Utc>,
    current_device_hash: &str,
    revoked_ids: &[&str],
) -> Result<LicenseStatus, LicenseError> {
    let status = verify_license_with_revocations(token, verifying_key, now, revoked_ids);
    if let LicenseStatus::Active(ref claims) = status {
        let current = current_device_hash.trim();
        if current.is_empty() {
            return Err(LicenseError::DeviceMismatch);
        }
        match claims.device_hash.as_deref().map(str::trim) {
            Some(expected) if !expected.is_empty() && expected.eq_ignore_ascii_case(current) => {}
            _ => return Err(LicenseError::DeviceMismatch),
        }
    }
    Ok(status)
}

pub fn verify_production_license(token: &str, now: DateTime<Utc>) -> LicenseStatus {
    if token.trim().is_empty() {
        return LicenseStatus::Unlicensed;
    }
    if crypto::PUBLIC_KEY_BYTES == [0u8; 32] {
        return LicenseStatus::Invalid("License verification key not configured".to_string());
    }
    let Ok(verifying_key) = VerifyingKey::from_bytes(&crypto::PUBLIC_KEY_BYTES) else {
        return LicenseStatus::Invalid("Invalid verification key".to_string());
    };
    verify_license(token, &verifying_key, now)
}

/// Production offline verification with strict device-binding enforcement.
pub fn verify_license_for_device(
    token: &str,
    current_device_hash: &str,
) -> Result<LicenseStatus, LicenseError> {
    if token.trim().is_empty() {
        return Ok(LicenseStatus::Unlicensed);
    }
    if crypto::PUBLIC_KEY_BYTES == [0u8; 32] {
        return Ok(LicenseStatus::Invalid(
            "License verification key not configured".to_string(),
        ));
    }
    let Ok(verifying_key) = VerifyingKey::from_bytes(&crypto::PUBLIC_KEY_BYTES) else {
        return Ok(LicenseStatus::Invalid("Invalid verification key".to_string()));
    };
    verify_license_for_device_with(
        token,
        &verifying_key,
        Utc::now(),
        current_device_hash,
        REVOKED_LICENSE_IDS,
    )
}

pub fn is_feature_enabled(status: &LicenseStatus, _feature: ProFeature) -> bool {
    matches!(
        status,
        LicenseStatus::Active(claims) if claims.tier == LicenseTier::Pro
    )
}

#[derive(Debug, Deserialize)]
struct ApiActivationPayload {
    #[serde(default)]
    status: String,
    #[serde(default)]
    token: Option<String>,
    #[serde(default)]
    claims: Option<LicenseClaims>,
    #[serde(default)]
    active_devices: Vec<ActiveDeviceSlot>,
    #[serde(default)]
    max_devices: u32,
    #[serde(default)]
    swaps_remaining: u32,
    #[serde(default)]
    cooldown_days: u32,
    #[serde(default)]
    retry_after_days: Option<u32>,
    #[serde(default)]
    error: Option<String>,
    #[serde(default)]
    message: Option<String>,
}

fn decode_claims_from_token_unverified(token: &str) -> Result<LicenseClaims, LicenseError> {
    let (payload_b64, _) = token
        .trim()
        .split_once('.')
        .ok_or_else(|| LicenseError::Parse("malformed activation token".to_string()))?;
    let bytes = BASE64
        .decode(payload_b64.trim())
        .map_err(|e| LicenseError::Parse(format!("invalid token base64: {e}")))?;
    serde_json::from_slice(&bytes)
        .map_err(|e| LicenseError::Parse(format!("invalid token claims JSON: {e}")))
}

/// Parse an activation server JSON response into `ActivationResult` or a typed `LicenseError`.
pub fn parse_activation_response(
    status_code: u16,
    body: &str,
) -> Result<ActivationResult, LicenseError> {
    let parsed: ApiActivationPayload = serde_json::from_str(body)
        .map_err(|e| LicenseError::Parse(format!("HTTP {status_code}: {e}")))?;

    if status_code == 429 || parsed.error.as_deref() == Some("SWAP_COOLDOWN") {
        return Err(LicenseError::SwapCooldown {
            retry_after_days: parsed
                .retry_after_days
                .unwrap_or(parsed.cooldown_days.max(1)),
            message: parsed
                .message
                .unwrap_or_else(|| "Monthly device swap limit reached.".to_string()),
        });
    }

    if status_code == 409 || parsed.status == "slots_full" {
        return Ok(ActivationResult::SlotsFull {
            active_devices: parsed.active_devices,
            max_devices: parsed.max_devices.max(1),
            swaps_remaining: parsed.swaps_remaining,
            cooldown_days: parsed.cooldown_days,
        });
    }

    if (200..300).contains(&status_code) && parsed.status == "activated" {
        let token = parsed
            .token
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| LicenseError::Parse("missing token in activation response".into()))?;
        let claims = match parsed.claims {
            Some(c) => c,
            None => decode_claims_from_token_unverified(&token)?,
        };
        return Ok(ActivationResult::Activated {
            token,
            claims,
            active_devices: parsed.active_devices,
            max_devices: parsed.max_devices.max(1),
        });
    }

    let msg = parsed
        .message
        .or(parsed.error)
        .unwrap_or_else(|| format!("Activation rejected (HTTP {status_code})"));
    if matches!(status_code, 400 | 401 | 403 | 404) {
        Err(LicenseError::InvalidKey(msg))
    } else {
        Err(LicenseError::Server(msg))
    }
}

#[cfg(feature = "license-online")]
fn build_license_http_client() -> Result<reqwest::Client, LicenseError> {
    reqwest::Client::builder()
        .user_agent("NorythmPasswd")
        .timeout(std::time::Duration::from_secs(20))
        .build()
        .map_err(|e| LicenseError::Network(e.to_string()))
}

#[cfg(feature = "license-online")]
#[derive(Serialize)]
struct ActivateRequest<'a> {
    key: &'a str,
    device_hash: &'a str,
    device_name: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    replace_device_id: Option<&'a str>,
}

#[cfg(feature = "license-online")]
#[derive(Serialize)]
struct DeactivateRequest<'a> {
    key: &'a str,
    device_hash: &'a str,
}

/// One-time online device activation against the Cloudflare Worker activation API (pure-Rust rustls).
#[cfg(feature = "license-online")]
pub async fn activate_license_online(
    endpoint: &str,
    key: &str,
    device_hash: &str,
    device_name: &str,
    replace_device_id: Option<&str>,
) -> Result<ActivationResult, LicenseError> {
    let trimmed_key = key.trim();
    if trimmed_key.is_empty() {
        return Err(LicenseError::InvalidKey(
            "Please enter your license key.".to_string(),
        ));
    }

    let base_endpoint = validate_activation_endpoint(endpoint)?;
    let url = format!("{base_endpoint}/v1/activate");
    let payload = serde_json::to_string(&ActivateRequest {
        key: trimmed_key,
        device_hash: device_hash.trim(),
        device_name: device_name.trim(),
        replace_device_id: replace_device_id.map(str::trim).filter(|s| !s.is_empty()),
    })
    .map_err(|e| LicenseError::Parse(e.to_string()))?;

    let client = build_license_http_client()?;
    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(payload)
        .send()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;

    let code = resp.status().as_u16();
    let body = resp
        .text()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;

    match parse_activation_response(code, &body)? {
        ActivationResult::Activated {
            token,
            active_devices,
            max_devices,
            ..
        } => match verify_license_for_device(&token, device_hash)? {
            LicenseStatus::Active(verified_claims) => Ok(ActivationResult::Activated {
                token,
                claims: verified_claims,
                active_devices,
                max_devices,
            }),
            LicenseStatus::Expired(_) => Err(LicenseError::InvalidKey(
                "Activated license token is expired.".to_string(),
            )),
            LicenseStatus::Invalid(reason) => Err(LicenseError::InvalidKey(reason)),
            LicenseStatus::Unlicensed => Err(LicenseError::Parse(
                "Activation response contained empty token.".to_string(),
            )),
        },
        other => Ok(other),
    }
}

/// Deactivate `device_hash` from the key's active device slots (freeing a slot immediately).
#[cfg(feature = "license-online")]
pub async fn deactivate_license_online(
    endpoint: &str,
    key: &str,
    device_hash: &str,
) -> Result<(), LicenseError> {
    let trimmed_key = key.trim();
    if trimmed_key.is_empty() {
        return Err(LicenseError::InvalidKey(
            "License key is required to deactivate.".to_string(),
        ));
    }

    let base_endpoint = validate_activation_endpoint(endpoint)?;
    let url = format!("{base_endpoint}/v1/deactivate");
    let payload = serde_json::to_string(&DeactivateRequest {
        key: trimmed_key,
        device_hash: device_hash.trim(),
    })
    .map_err(|e| LicenseError::Parse(e.to_string()))?;

    let client = build_license_http_client()?;
    let resp = client
        .post(&url)
        .header("Content-Type", "application/json")
        .body(payload)
        .send()
        .await
        .map_err(|e| LicenseError::Network(e.to_string()))?;

    if resp.status().is_success() {
        return Ok(());
    }
    let code = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    let msg = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.get("message").and_then(|m| m.as_str()).map(String::from))
        .unwrap_or_else(|| format!("Deactivation failed (HTTP {code})"));
    if matches!(code, 400 | 401 | 403 | 404) {
        Err(LicenseError::InvalidKey(msg))
    } else {
        Err(LicenseError::Server(msg))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Duration, TimeZone};
    use ed25519_dalek::SigningKey;
    use rand::{rngs::OsRng, RngCore};
    use zeroize::Zeroizing;

    const ALL_FEATURES: [ProFeature; 6] = [
        ProFeature::Themes,
        ProFeature::HibpScanner,
        ProFeature::GranularBackups,
        ProFeature::DigitalSafe,
        ProFeature::Wallets,
        ProFeature::MultiVault,
    ];

    fn generate_ephemeral_keypair() -> (Zeroizing<String>, VerifyingKey) {
        let mut secret = Zeroizing::new([0u8; 32]);
        OsRng.fill_bytes(secret.as_mut());
        let signing_key = SigningKey::from_bytes(&secret);
        let verifying_key = signing_key.verifying_key();
        let priv_hex = Zeroizing::new(hex::encode(secret.as_ref()));
        (priv_hex, verifying_key)
    }

    fn sign_claims(priv_hex: &str, claims: &LicenseClaims) -> String {
        let payload = serde_json::to_string(claims).expect("serialize claims");
        crypto::sign_license_key_ed25519(priv_hex, &payload).expect("sign claims")
    }

    #[test]
    fn valid_lifetime_pro_license_enables_all_features() {
        let (priv_hex, vk) = generate_ephemeral_keypair();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
        let claims = LicenseClaims {
            sub: "user_lifetime_01".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Lifetime,
            issued_at: now - Duration::days(30),
            expires_at: None,
            device_hash: None,
            device_name: None,
        };
        let token = sign_claims(&priv_hex, &claims);

        let status = verify_license(&token, &vk, now);
        assert_eq!(status, LicenseStatus::Active(claims));
        for feature in ALL_FEATURES {
            assert!(is_feature_enabled(&status, feature));
        }

        // Production placeholder key ([0u8; 32]) rejects tokens safely
        assert!(matches!(
            verify_production_license(&token, now),
            LicenseStatus::Invalid(_)
        ));
    }

    #[test]
    fn active_monthly_and_expired_tokens_gate_features() {
        let (priv_hex, vk) = generate_ephemeral_keypair();
        let issued = Utc.with_ymd_and_hms(2026, 11, 1, 0, 0, 0).unwrap();
        let expires = issued + Duration::days(30);
        let claims = LicenseClaims {
            sub: "user_monthly_01".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Monthly,
            issued_at: issued,
            expires_at: Some(expires),
            device_hash: None,
            device_name: None,
        };
        let token = sign_claims(&priv_hex, &claims);

        let active_status = verify_license(&token, &vk, issued + Duration::days(15));
        assert_eq!(active_status, LicenseStatus::Active(claims.clone()));
        for feature in ALL_FEATURES {
            assert!(is_feature_enabled(&active_status, feature));
        }

        let expired_status = verify_license(&token, &vk, expires + Duration::seconds(1));
        assert_eq!(expired_status, LicenseStatus::Expired(claims));
        for feature in ALL_FEATURES {
            assert!(!is_feature_enabled(&expired_status, feature));
        }
    }

    #[test]
    fn tampered_signature_wrong_key_unlicensed_and_free_tier_denied() {
        let (priv_hex, vk) = generate_ephemeral_keypair();
        let (_, other_vk) = generate_ephemeral_keypair();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();

        let pro_claims = LicenseClaims {
            sub: "user_tamper".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Yearly,
            issued_at: now - Duration::days(1),
            expires_at: Some(now + Duration::days(364)),
            device_hash: None,
            device_name: None,
        };
        let token = sign_claims(&priv_hex, &pro_claims);

        let (p, s) = token.split_once('.').unwrap();
        let mut sig_chars: Vec<char> = s.chars().collect();
        sig_chars[0] = if sig_chars[0] == 'A' { 'B' } else { 'A' };
        let tampered = format!("{p}.{}", sig_chars.into_iter().collect::<String>());
        let tampered_status = verify_license(&tampered, &vk, now);
        assert!(matches!(tampered_status, LicenseStatus::Invalid(_)));
        assert!(!is_feature_enabled(&tampered_status, ProFeature::DigitalSafe));

        let wrong_vk_status = verify_license(&token, &other_vk, now);
        assert!(matches!(wrong_vk_status, LicenseStatus::Invalid(_)));

        let empty_status = verify_license("   ", &vk, now);
        assert_eq!(empty_status, LicenseStatus::Unlicensed);
        assert!(!is_feature_enabled(&empty_status, ProFeature::HibpScanner));

        let free_claims = LicenseClaims {
            sub: "user_free".to_string(),
            tier: LicenseTier::Free,
            plan: LicensePlan::Lifetime,
            issued_at: now,
            expires_at: None,
            device_hash: None,
            device_name: None,
        };
        let free_token = sign_claims(&priv_hex, &free_claims);
        let free_status = verify_license(&free_token, &vk, now);
        assert_eq!(free_status, LicenseStatus::Active(free_claims));
        for feature in ALL_FEATURES {
            assert!(!is_feature_enabled(&free_status, feature));
        }
    }

    #[test]
    fn revoked_license_id_rejected_and_features_disabled() {
        let (priv_hex, vk) = generate_ephemeral_keypair();
        let now = Utc.with_ymd_and_hms(2026, 12, 1, 0, 0, 0).unwrap();
        let claims = LicenseClaims {
            sub: "user_revoked_42".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Lifetime,
            issued_at: now - Duration::days(10),
            expires_at: None,
            device_hash: None,
            device_name: None,
        };
        let token = sign_claims(&priv_hex, &claims);

        assert_eq!(
            verify_license_with_revocations(&token, &vk, now, &[]),
            LicenseStatus::Active(claims)
        );

        let revoked = verify_license_with_revocations(&token, &vk, now, &["user_revoked_42"]);
        assert!(matches!(revoked, LicenseStatus::Invalid(_)));
        for feature in ALL_FEATURES {
            assert!(!is_feature_enabled(&revoked, feature));
        }
    }

    #[test]
    fn device_bound_token_succeeds_on_bound_device_and_rejects_mismatch() {
        let (priv_hex, vk) = generate_ephemeral_keypair();
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 0, 0, 0).unwrap();
        let dev_a = hash_external_device_id("machine-alpha-001");
        let dev_b = hash_external_device_id("machine-beta-002");
        assert_eq!(dev_a.len(), 64);
        assert_ne!(dev_a, dev_b);

        let claims = LicenseClaims {
            sub: "alice@example.com".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Lifetime,
            issued_at: now,
            expires_at: None,
            device_hash: Some(dev_a.clone()),
            device_name: Some("Arch Workstation (Linux)".to_string()),
        };
        let token = sign_claims(&priv_hex, &claims);

        // Matches bound device
        let ok = verify_license_for_device_with(&token, &vk, now, &dev_a, &[])
            .expect("matching device should succeed");
        assert_eq!(ok, LicenseStatus::Active(claims));

        // Fails on any other device with DeviceMismatch
        let mismatch = verify_license_for_device_with(&token, &vk, now, &dev_b, &[]);
        assert_eq!(mismatch, Err(LicenseError::DeviceMismatch));
    }

    #[test]
    fn activation_api_json_deserializes_activated_slots_full_and_cooldown() {
        let (priv_hex, _) = generate_ephemeral_keypair();
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 12, 0, 0).unwrap();
        let dev_hash = hash_external_device_id("pixel-9-pro");
        let claims = LicenseClaims {
            sub: "pro@example.com".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Lifetime,
            issued_at: now,
            expires_at: None,
            device_hash: Some(dev_hash.clone()),
            device_name: Some("Pixel 9 Pro".to_string()),
        };
        let token = sign_claims(&priv_hex, &claims);

        let activated_json = serde_json::json!({
            "status": "activated",
            "token": token,
            "active_devices": [
                {
                    "device_hash": dev_hash,
                    "device_name": "Pixel 9 Pro",
                    "activated_at": "2026-12-29T12:00:00Z"
                }
            ],
            "max_devices": 3
        })
        .to_string();

        match parse_activation_response(200, &activated_json).expect("activated") {
            ActivationResult::Activated {
                claims: parsed_claims,
                active_devices,
                max_devices,
                ..
            } => {
                assert_eq!(parsed_claims.sub, "pro@example.com");
                assert_eq!(parsed_claims.device_name.as_deref(), Some("Pixel 9 Pro"));
                assert_eq!(active_devices.len(), 1);
                assert_eq!(max_devices, 3);
            }
            other => panic!("expected Activated, got {other:?}"),
        }

        let slots_full_json = r#"{
            "status": "slots_full",
            "active_devices": [
                {"device_hash": "aaa", "device_name": "Desktop Linux", "activated_at": "2026-11-01T10:00:00Z"},
                {"device_hash": "bbb", "device_name": "Work Laptop", "activated_at": "2026-11-15T09:00:00Z"},
                {"device_hash": "ccc", "device_name": "Pixel 9", "activated_at": "2026-12-01T08:00:00Z"}
            ],
            "max_devices": 3,
            "swaps_remaining": 2,
            "cooldown_days": 0
        }"#;

        match parse_activation_response(409, slots_full_json).expect("slots full") {
            ActivationResult::SlotsFull {
                active_devices,
                max_devices,
                swaps_remaining,
                cooldown_days,
            } => {
                assert_eq!(active_devices.len(), 3);
                assert_eq!(max_devices, 3);
                assert_eq!(swaps_remaining, 2);
                assert_eq!(cooldown_days, 0);
            }
            other => panic!("expected SlotsFull, got {other:?}"),
        }

        let cooldown_json = r#"{
            "error": "SWAP_COOLDOWN",
            "retry_after_days": 14,
            "message": "Monthly swap limit reached. Retry in 14 days."
        }"#;
        assert!(matches!(
            parse_activation_response(429, cooldown_json),
            Err(LicenseError::SwapCooldown {
                retry_after_days: 14,
                ..
            })
        ));
    }

    #[test]
    fn worker_webcrypto_signed_token_verifies_byte_for_byte() {
        // Real token signed by Node / Cloudflare Worker native Web Crypto Ed25519
        // using license-server/src/index.ts's exact PKCS#8 + canonical `{b64(json)}.{b64(sig)}` format
        let pub_bytes: [u8; 32] = hex::decode(
            "23ac0770a1060241604a8e60a47166e3e5b4034d4ee321dbe19b342e85b21544",
        )
        .expect("hex pub")
        .try_into()
        .expect("32-byte pub");
        let vk = VerifyingKey::from_bytes(&pub_bytes).expect("valid Ed25519 pubkey");

        let expected_dev_hash = hash_external_device_id("cross-check-device-01");
        assert_eq!(
            expected_dev_hash,
            "82d00ea14c45a562240a294c9ba868877ff428f61f420fd0d2222ad634cdd547"
        );

        let worker_token = "eyJzdWIiOiJjcm9zc2NoZWNrQG5vcnl0aG1wYXNzd2QuZGV2IiwidGllciI6InBybyIsInBsYW4iOiJsaWZldGltZSIsImlzc3VlZF9hdCI6IjIwMjYtMTItMjlUMTI6MDA6MDBaIiwiZXhwaXJlc19hdCI6bnVsbCwiZGV2aWNlX2hhc2giOiI4MmQwMGVhMTRjNDVhNTYyMjQwYTI5NGM5YmE4Njg4NzdmZjQyOGY2MWY0MjBmZDBkMjIyMmFkNjM0Y2RkNTQ3IiwiZGV2aWNlX25hbWUiOiJBcmNoIExpbnV4IFdvcmtzdGF0aW9uIn0=.xU5t1F4O5Abq9mrVxkNI1IMKySuPOZGgvdA0zk5wAkQcuJQOoFTVVNs+26e7zA156JzWR7Brt0v1ksSd16n3CA==";
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 13, 0, 0).unwrap();

        let status = verify_license_for_device_with(worker_token, &vk, now, &expected_dev_hash, &[])
            .expect("Worker Web Crypto token must verify byte-for-byte in Rust");
        match status {
            LicenseStatus::Active(claims) => {
                assert_eq!(claims.sub, "crosscheck@norythmpasswd.dev");
                assert_eq!(claims.tier, LicenseTier::Pro);
                assert_eq!(claims.plan, LicensePlan::Lifetime);
                assert_eq!(claims.device_name.as_deref(), Some("Arch Linux Workstation"));
            }
            other => panic!("expected Active, got {other:?}"),
        }

        // Copying the same Worker-signed token to any other device fails with DeviceMismatch
        let other_dev = hash_external_device_id("other-machine-99");
        assert_eq!(
            verify_license_for_device_with(worker_token, &vk, now, &other_dev, &[]),
            Err(LicenseError::DeviceMismatch)
        );
    }

    #[test]
    fn device_bound_verification_rejects_unbound_tokens_and_empty_device_hash() {
        let (priv_hex, vk) = generate_ephemeral_keypair();
        let now = Utc.with_ymd_and_hms(2026, 12, 29, 0, 0, 0).unwrap();
        let dev = hash_external_device_id("machine-alpha");

        let unbound_claims = LicenseClaims {
            sub: "unbound@example.com".to_string(),
            tier: LicenseTier::Pro,
            plan: LicensePlan::Lifetime,
            issued_at: now,
            expires_at: None,
            device_hash: None,
            device_name: None,
        };
        let unbound_token = sign_claims(&priv_hex, &unbound_claims);
        assert_eq!(
            verify_license_for_device_with(&unbound_token, &vk, now, &dev, &[]),
            Err(LicenseError::DeviceMismatch)
        );

        let bound_claims = LicenseClaims {
            device_hash: Some(dev.clone()),
            ..unbound_claims
        };
        let bound_token = sign_claims(&priv_hex, &bound_claims);
        assert_eq!(
            verify_license_for_device_with(&bound_token, &vk, now, "   ", &[]),
            Err(LicenseError::DeviceMismatch)
        );
    }

    #[test]
    fn activation_endpoint_validation_enforces_https() {
        assert!(validate_activation_endpoint(DEFAULT_ACTIVATION_ENDPOINT).is_ok());
        assert!(validate_activation_endpoint("http://evil.example.com").is_err());
        assert!(validate_activation_endpoint("https://user@evil.example.com").is_err());
        assert!(validate_activation_endpoint("").is_err());
    }
}
