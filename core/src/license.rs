use chrono::{DateTime, Utc};
use ed25519_dalek::VerifyingKey;
use serde::{Deserialize, Serialize};

use crate::crypto;

pub const REVOKED_LICENSE_IDS: &[&str] = &[];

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
        return LicenseStatus::Invalid("invalid license format or Ed25519 signature".to_string());
    };

    let claims: LicenseClaims = match serde_json::from_str(&payload_json) {
        Ok(c) => c,
        Err(e) => return LicenseStatus::Invalid(format!("invalid license claims JSON: {e}")),
    };

    if claims.sub.trim().is_empty() {
        return LicenseStatus::Invalid("license subject is empty".to_string());
    }

    if revoked_ids
        .iter()
        .any(|id| id.trim().eq_ignore_ascii_case(claims.sub.trim()))
    {
        return LicenseStatus::Invalid("license has been revoked".to_string());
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
            None => LicenseStatus::Invalid(
                "time-limited license missing expires_at timestamp".to_string(),
            ),
        },
    }
}

pub fn verify_production_license(token: &str, now: DateTime<Utc>) -> LicenseStatus {
    if token.trim().is_empty() {
        return LicenseStatus::Unlicensed;
    }
    if crypto::PUBLIC_KEY_BYTES == [0u8; 32] {
        return LicenseStatus::Invalid("production Ed25519 public key not configured".to_string());
    }
    let Ok(verifying_key) = VerifyingKey::from_bytes(&crypto::PUBLIC_KEY_BYTES) else {
        return LicenseStatus::Invalid("invalid production Ed25519 public key".to_string());
    };
    verify_license(token, &verifying_key, now)
}

pub fn is_feature_enabled(status: &LicenseStatus, _feature: ProFeature) -> bool {
    matches!(
        status,
        LicenseStatus::Active(claims) if claims.tier == LicenseTier::Pro
    )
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
        };
        let token = sign_claims(&priv_hex, &claims);

        // Active before expiry
        let active_status = verify_license(&token, &vk, issued + Duration::days(15));
        assert_eq!(active_status, LicenseStatus::Active(claims.clone()));
        for feature in ALL_FEATURES {
            assert!(is_feature_enabled(&active_status, feature));
        }

        // Expired at/after expiry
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
        };
        let token = sign_claims(&priv_hex, &pro_claims);

        // Tamper signature byte
        let (p, s) = token.split_once('.').unwrap();
        let mut sig_chars: Vec<char> = s.chars().collect();
        sig_chars[0] = if sig_chars[0] == 'A' { 'B' } else { 'A' };
        let tampered = format!("{p}.{}", sig_chars.into_iter().collect::<String>());
        let tampered_status = verify_license(&tampered, &vk, now);
        assert!(matches!(tampered_status, LicenseStatus::Invalid(_)));
        assert!(!is_feature_enabled(&tampered_status, ProFeature::DigitalSafe));

        // Wrong verifying key
        let wrong_vk_status = verify_license(&token, &other_vk, now);
        assert!(matches!(wrong_vk_status, LicenseStatus::Invalid(_)));

        // Empty token -> Unlicensed
        let empty_status = verify_license("   ", &vk, now);
        assert_eq!(empty_status, LicenseStatus::Unlicensed);
        assert!(!is_feature_enabled(&empty_status, ProFeature::HibpScanner));

        // Active Free tier token does not enable Pro features
        let free_claims = LicenseClaims {
            sub: "user_free".to_string(),
            tier: LicenseTier::Free,
            plan: LicensePlan::Lifetime,
            issued_at: now,
            expires_at: None,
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
}
