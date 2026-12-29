use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use totp_rs::{Algorithm, Secret, TOTP};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TotpAlgorithm {
    Sha1,
    Sha256,
    Sha512,
}

impl From<Algorithm> for TotpAlgorithm {
    fn from(alg: Algorithm) -> Self {
        match alg {
            Algorithm::SHA1 => Self::Sha1,
            Algorithm::SHA256 => Self::Sha256,
            Algorithm::SHA512 => Self::Sha512,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct ParsedOtpAuth {
    pub secret: Vec<u8>,
    #[zeroize(skip)]
    pub algorithm: TotpAlgorithm,
    #[zeroize(skip)]
    pub digits: usize,
    #[zeroize(skip)]
    pub period: u64,
    pub issuer: Option<String>,
    pub account_name: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TotpCode {
    pub code: String,
    pub remaining_secs: u64,
    pub period: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TotpError {
    EmptySecret,
    InvalidUri(String),
    InvalidSecret,
    GenerationFailed(String),
}

impl fmt::Display for TotpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySecret => write!(f, "TOTP secret is empty"),
            Self::InvalidUri(e) => write!(f, "invalid otpauth URI: {e}"),
            Self::InvalidSecret => write!(f, "invalid base32 TOTP secret"),
            Self::GenerationFailed(e) => write!(f, "TOTP generation failed: {e}"),
        }
    }
}

impl std::error::Error for TotpError {}

fn build_totp_from_uri(uri: &str) -> Result<TOTP, TotpError> {
    TOTP::from_url(uri)
        .or_else(|_| TOTP::from_url_unchecked(uri))
        .map_err(|e| TotpError::InvalidUri(e.to_string()))
}

pub fn parse_otpauth_uri(uri: &str) -> Result<ParsedOtpAuth, TotpError> {
    let trimmed = uri.trim();
    if !trimmed.to_lowercase().starts_with("otpauth://") {
        return Err(TotpError::InvalidUri("URI must start with otpauth://".to_string()));
    }
    let t = build_totp_from_uri(trimmed)?;
    Ok(ParsedOtpAuth {
        secret: t.secret,
        algorithm: t.algorithm.into(),
        digits: t.digits,
        period: t.step,
        issuer: t.issuer,
        account_name: t.account_name,
    })
}

fn build_totp(secret_or_uri: &str) -> Result<TOTP, TotpError> {
    let s = secret_or_uri.trim();
    if s.is_empty() {
        return Err(TotpError::EmptySecret);
    }
    if s.to_lowercase().starts_with("otpauth://") {
        return build_totp_from_uri(s);
    }

    let clean = Zeroizing::new(
        s.chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .collect::<String>()
            .trim_end_matches('=')
            .to_uppercase(),
    );

    if clean.is_empty() {
        return Err(TotpError::EmptySecret);
    }

    let bytes = base32::decode(base32::Alphabet::Rfc4648 { padding: false }, clean.as_str())
        .or_else(|| base32::decode(base32::Alphabet::Rfc4648 { padding: true }, s))
        .or_else(|| base32::decode(base32::Alphabet::Crockford, clean.as_str()))
        .or_else(|| Secret::Encoded((*clean).clone()).to_bytes().ok())
        .ok_or(TotpError::InvalidSecret)?;

    Ok(TOTP::new_unchecked(
        Algorithm::SHA1,
        6,
        1,
        30,
        bytes,
        None,
        String::new(),
    ))
}

pub fn generate_totp_at(secret_or_uri: &str, unix_time: u64) -> Result<TotpCode, TotpError> {
    let t = build_totp(secret_or_uri)?;
    let period = t.step.max(1);
    let code = t.generate(unix_time);
    let remaining_secs = period - (unix_time % period);
    Ok(TotpCode {
        code,
        remaining_secs,
        period,
    })
}

pub fn generate_totp(secret_or_uri: &str) -> Result<TotpCode, TotpError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| TotpError::GenerationFailed(e.to_string()))?
        .as_secs();
    generate_totp_at(secret_or_uri, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_sha1_test_vector() {
        // RFC 6238 Appendix B SHA-1 test seed "12345678901234567890"
        // Base32("12345678901234567890") = GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ
        // Expected 8-digit TOTP at t=59 is 94287082 -> 6-digit truncation is 287082
        let secret_b32 = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
        let res = generate_totp_at(secret_b32, 59).expect("totp at t=59");
        assert_eq!(res.code, "287082");
        assert_eq!(res.period, 30);
        assert_eq!(res.remaining_secs, 1);

        // 8-digit via otpauth URI matches full RFC 6238 vector at t=59 and t=1111111109
        let uri = format!(
            "otpauth://totp/Example:alice@example.com?secret={secret_b32}&issuer=Example&algorithm=SHA1&digits=8&period=30"
        );
        let v1 = generate_totp_at(&uri, 59).expect("rfc6238 t=59");
        assert_eq!(v1.code, "94287082");

        let v2 = generate_totp_at(&uri, 1_111_111_109).expect("rfc6238 t=1111111109");
        assert_eq!(v2.code, "07081804");
    }

    #[test]
    fn parses_otpauth_uri_fields() {
        let uri = "otpauth://totp/GitHub:norythm?secret=JBSWY3DPEHPK3PXP&issuer=GitHub&algorithm=SHA256&digits=6&period=30";
        let parsed = parse_otpauth_uri(uri).expect("parse otpauth");
        assert_eq!(parsed.issuer.as_deref(), Some("GitHub"));
        assert_eq!(parsed.account_name, "norythm");
        assert_eq!(parsed.algorithm, TotpAlgorithm::Sha256);
        assert_eq!(parsed.digits, 6);
        assert_eq!(parsed.period, 30);
        assert_eq!(parsed.secret, b"Hello!\xDE\xAD\xBE\xEF");
    }

    #[test]
    fn rejects_empty_and_invalid_inputs() {
        assert_eq!(generate_totp_at("", 0), Err(TotpError::EmptySecret));
        assert!(matches!(
            parse_otpauth_uri("https://example.com"),
            Err(TotpError::InvalidUri(_))
        ));
    }
}
