use std::fmt;

use rand::{rngs::OsRng, Rng};

const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{}";
const AMBIGUOUS: &[u8] = b"0Oo1lI|";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PasswordOptions {
    pub length: usize,
    pub uppercase: bool,
    pub lowercase: bool,
    pub digits: bool,
    pub symbols: bool,
    pub exclude_ambiguous: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StrengthTier {
    VeryWeak,
    Weak,
    Fair,
    Strong,
    VeryStrong,
}

impl fmt::Display for StrengthTier {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::VeryWeak => write!(f, "Very Weak"),
            Self::Weak => write!(f, "Weak"),
            Self::Fair => write!(f, "Fair"),
            Self::Strong => write!(f, "Strong"),
            Self::VeryStrong => write!(f, "Very Strong"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PasswordStrength {
    pub entropy_bits: f64,
    pub tier: StrengthTier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PassgenError {
    ZeroLength,
    EmptyCharset,
}

impl fmt::Display for PassgenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ZeroLength => write!(f, "password length must be greater than zero"),
            Self::EmptyCharset => write!(f, "at least one character class must be enabled"),
        }
    }
}

impl std::error::Error for PassgenError {}

fn filter_class(chars: &[u8], exclude_ambiguous: bool) -> Vec<u8> {
    if exclude_ambiguous {
        chars
            .iter()
            .copied()
            .filter(|c| !AMBIGUOUS.contains(c))
            .collect()
    } else {
        chars.to_vec()
    }
}

pub fn generate_password(opts: &PasswordOptions) -> Result<String, PassgenError> {
    if opts.length == 0 {
        return Err(PassgenError::ZeroLength);
    }

    let mut classes: Vec<Vec<u8>> = Vec::new();
    if opts.uppercase {
        let c = filter_class(UPPERCASE, opts.exclude_ambiguous);
        if !c.is_empty() {
            classes.push(c);
        }
    }
    if opts.lowercase {
        let c = filter_class(LOWERCASE, opts.exclude_ambiguous);
        if !c.is_empty() {
            classes.push(c);
        }
    }
    if opts.digits {
        let c = filter_class(DIGITS, opts.exclude_ambiguous);
        if !c.is_empty() {
            classes.push(c);
        }
    }
    if opts.symbols {
        let c = filter_class(SYMBOLS, opts.exclude_ambiguous);
        if !c.is_empty() {
            classes.push(c);
        }
    }

    if classes.is_empty() {
        return Err(PassgenError::EmptyCharset);
    }

    let pool: Vec<u8> = classes.iter().flatten().copied().collect();
    let mut rng = OsRng;
    let mut out: Vec<u8> = Vec::with_capacity(opts.length);

    if opts.length >= classes.len() {
        for class in &classes {
            let idx = rng.gen_range(0..class.len());
            out.push(class[idx]);
        }
    }

    while out.len() < opts.length {
        let idx = rng.gen_range(0..pool.len());
        out.push(pool[idx]);
    }

    // Fisher-Yates shuffle with OsRng
    for i in (1..out.len()).rev() {
        let j = rng.gen_range(0..=i);
        out.swap(i, j);
    }

    Ok(String::from_utf8(out).expect("ASCII charset"))
}

pub fn evaluate_strength(password: &str) -> PasswordStrength {
    let len = password.chars().count();
    if len == 0 {
        return PasswordStrength {
            entropy_bits: 0.0,
            tier: StrengthTier::VeryWeak,
        };
    }

    let mut has_lower = false;
    let mut has_upper = false;
    let mut has_digit = false;
    let mut has_symbol = false;
    let mut has_non_ascii = false;

    for ch in password.chars() {
        if ch.is_ascii_lowercase() {
            has_lower = true;
        } else if ch.is_ascii_uppercase() {
            has_upper = true;
        } else if ch.is_ascii_digit() {
            has_digit = true;
        } else if ch.is_ascii() {
            has_symbol = true;
        } else {
            has_non_ascii = true;
        }
    }

    let mut pool: usize = 0;
    if has_lower {
        pool += 26;
    }
    if has_upper {
        pool += 26;
    }
    if has_digit {
        pool += 10;
    }
    if has_symbol {
        pool += 32;
    }
    if has_non_ascii {
        pool += 64;
    }

    let entropy_bits = if pool > 1 {
        (len as f64) * (pool as f64).log2()
    } else {
        0.0
    };

    let tier = if entropy_bits < 28.0 {
        StrengthTier::VeryWeak
    } else if entropy_bits < 36.0 {
        StrengthTier::Weak
    } else if entropy_bits < 60.0 {
        StrengthTier::Fair
    } else if entropy_bits < 100.0 {
        StrengthTier::Strong
    } else {
        StrengthTier::VeryStrong
    };

    PasswordStrength { entropy_bits, tier }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_charset_and_length_constraints() {
        let opts = PasswordOptions {
            length: 24,
            uppercase: true,
            lowercase: true,
            digits: true,
            symbols: false,
            exclude_ambiguous: true,
        };
        let pw = generate_password(&opts).expect("generate");
        assert_eq!(pw.len(), 24);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
        assert!(pw.bytes().all(|b| !SYMBOLS.contains(&b)));
        assert!(pw.bytes().all(|b| !AMBIGUOUS.contains(&b)));
    }

    #[test]
    fn digits_only_charset() {
        let opts = PasswordOptions {
            length: 12,
            uppercase: false,
            lowercase: false,
            digits: true,
            symbols: false,
            exclude_ambiguous: false,
        };
        let pw = generate_password(&opts).expect("generate digits");
        assert_eq!(pw.len(), 12);
        assert!(pw.chars().all(|c| c.is_ascii_digit()));
    }

    #[test]
    fn rejects_invalid_options() {
        let zero = PasswordOptions {
            length: 0,
            ..Default::default()
        };
        assert_eq!(generate_password(&zero), Err(PassgenError::ZeroLength));

        let empty = PasswordOptions {
            length: 16,
            uppercase: false,
            lowercase: false,
            digits: false,
            symbols: false,
            exclude_ambiguous: false,
        };
        assert_eq!(generate_password(&empty), Err(PassgenError::EmptyCharset));
    }

    #[test]
    fn evaluates_entropy_and_tiers() {
        assert_eq!(evaluate_strength("").tier, StrengthTier::VeryWeak);
        assert_eq!(evaluate_strength("123456").tier, StrengthTier::VeryWeak);
        let strong = evaluate_strength("CorrectHorse99!Battery");
        assert!(strong.entropy_bits > 100.0);
        assert_eq!(strong.tier, StrengthTier::VeryStrong);
    }
}
