use std::collections::HashSet;

use zeroize::Zeroize;

#[derive(Debug, Clone, PartialEq, Eq, Zeroize)]
pub struct ExtractedBackupCodes {
    pub detected_service: Option<String>,
    pub detected_email: Option<String>,
    pub matched_account: Option<String>,
    pub codes: Vec<String>,
}

const KNOWN_SERVICES: &[(&str, &str)] = &[
    ("hackerone", "HackerOne"),
    ("github", "GitHub"),
    ("gitlab", "GitLab"),
    ("bitbucket", "Bitbucket"),
    ("discord", "Discord"),
    ("cloudflare", "Cloudflare"),
    ("epicgames", "Epic Games"),
    ("epic games", "Epic Games"),
    ("epic-games", "Epic Games"),
    ("epic_games", "Epic Games"),
    ("steam", "Steam"),
    ("microsoft", "Microsoft"),
    ("outlook", "Microsoft"),
    ("live.com", "Microsoft"),
    ("google", "Google"),
    ("gmail", "Google"),
    ("g.co", "Google"),
    ("amazon", "AWS"),
    ("aws", "AWS"),
    ("proton", "Proton"),
    ("icloud", "Apple"),
    ("apple", "Apple"),
    ("instagram", "Instagram"),
    ("facebook", "Meta"),
    ("meta", "Meta"),
    ("twitter", "X"),
    ("x.com", "X"),
    ("dropbox", "Dropbox"),
    ("stripe", "Stripe"),
    ("paypal", "PayPal"),
    ("binance", "Binance"),
    ("coinbase", "Coinbase"),
    ("reddit", "Reddit"),
    ("twitch", "Twitch"),
    ("digitalocean", "DigitalOcean"),
];

pub fn parse_backup_codes_file(
    filename: &str,
    content: &str,
    existing_accounts: &[(String, String)],
) -> ExtractedBackupCodes {
    let detected_email = extract_email(filename).or_else(|| extract_email(content));
    let detected_service = infer_service(filename).or_else(|| infer_service(content));
    let matched_account = match_existing_account(
        detected_service.as_deref(),
        detected_email.as_deref(),
        filename,
        existing_accounts,
    );

    let mut seen: HashSet<String> = HashSet::new();
    let mut codes: Vec<String> = Vec::new();

    for raw_line in content.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        let lower = line.to_lowercase();
        if lower.contains("http://")
            || lower.contains("https://")
            || lower.contains("www.")
            || lower.contains("g.co/")
            || lower.contains("save these")
            || lower.contains("keep these")
            || lower.contains("used once")
            || lower.contains("one-time")
            || lower.contains("recovery codes")
            || lower.contains("backup codes")
            || lower.contains("2fa codes")
            || lower.contains("generated on")
            || lower.contains("downloaded on")
            || lower.contains("(used)")
            || lower.ends_with(" used")
        {
            continue;
        }

        if is_spent_code_line(line) {
            continue;
        }

        let cleaned = strip_leading_marker(line);
        if cleaned.is_empty() || cleaned.contains('@') {
            continue;
        }

        // Split multi-space or tab-separated columns before trying space-grouped codes
        // so two-column rows like "1234 5678    9012 3456" yield two separate codes.
        let columns = split_multi_space_columns(cleaned);
        for col in columns {
            let col_cleaned = strip_leading_marker(col);
            if col_cleaned.is_empty() || col_cleaned.contains('@') || is_spent_code_line(col) {
                continue;
            }

            if let Some(grouped) = try_parse_space_grouped(col_cleaned) {
                if seen.insert(grouped.clone()) {
                    codes.push(grouped);
                }
                continue;
            }

            // Skip prose sentences (>= 4 whitespace tokens with majority pure alphabetic words)
            let words: Vec<&str> = col_cleaned.split_whitespace().collect();
            if words.len() >= 4 {
                let alpha_words = words
                    .iter()
                    .filter(|w| {
                        let t = trim_token_punct(w);
                        !t.is_empty() && t.chars().all(|c| c.is_ascii_alphabetic())
                    })
                    .count();
                if alpha_words * 2 >= words.len() {
                    continue;
                }
            }

            // Extract individual strict code tokens on the column
            let mut i = 0;
            let tokens: Vec<&str> = col_cleaned
                .split(|c: char| c.is_whitespace() || c == ',' || c == ';')
                .map(trim_token_punct)
                .filter(|s| !s.is_empty())
                .collect();

            while i < tokens.len() {
                if i + 1 < tokens.len()
                    && is_digit_group(tokens[i], 4)
                    && is_digit_group(tokens[i + 1], 4)
                {
                    let combined = format!("{} {}", tokens[i], tokens[i + 1]);
                    if seen.insert(combined.clone()) {
                        codes.push(combined);
                    }
                    i += 2;
                    continue;
                }

                let tok = tokens[i];
                if is_valid_code_token(tok) {
                    let owned = tok.to_string();
                    if seen.insert(owned.clone()) {
                        codes.push(owned);
                    }
                }
                i += 1;
            }
        }
    }

    ExtractedBackupCodes {
        detected_service,
        detected_email,
        matched_account,
        codes,
    }
}

fn is_spent_code_line(line: &str) -> bool {
    let trimmed = line.trim();
    for spent_prefix in ["[x]", "[X]", "☑", "✓", "✔", "✗", "✘", "- [x]", "- [X]", "* [x]", "* [X]"] {
        if trimmed.starts_with(spent_prefix) {
            return true;
        }
    }
    let lower = trimmed.to_lowercase();
    lower.contains("(used)") || lower.contains("[used]") || lower.ends_with(" used")
}

fn split_multi_space_columns(line: &str) -> Vec<&str> {
    let bytes = line.as_bytes();
    let mut cols = Vec::new();
    let mut start = 0;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\t' {
            let slice = line[start..i].trim();
            if !slice.is_empty() {
                cols.push(slice);
            }
            i += 1;
            while i < bytes.len() && (bytes[i] == b'\t' || bytes[i] == b' ') {
                i += 1;
            }
            start = i;
        } else if bytes[i] == b' ' && i + 1 < bytes.len() && bytes[i + 1] == b' ' {
            let slice = line[start..i].trim();
            if !slice.is_empty() {
                cols.push(slice);
            }
            while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                i += 1;
            }
            start = i;
        } else {
            i += 1;
        }
    }
    let tail = line[start..].trim();
    if !tail.is_empty() {
        cols.push(tail);
    }
    if cols.is_empty() {
        vec![line]
    } else {
        cols
    }
}

fn strip_leading_marker(line: &str) -> &str {
    let mut s = line.trim();
    // Strip unchecked checkbox or bullet prefixes (spent prefixes are skipped earlier)
    for prefix in ["[ ]", "☐", "•", "▪", "-", "*"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest.trim_start();
        }
    }
    // Strip numbered prefixes like "1." or "12)"
    let digits_len = s.bytes().take_while(|b| b.is_ascii_digit()).count();
    if (1..=3).contains(&digits_len) {
        let rest = &s[digits_len..];
        if let Some(after) = rest
            .strip_prefix('.')
            .or_else(|| rest.strip_prefix(')'))
            .or_else(|| rest.strip_prefix(':'))
        {
            if after.is_empty() || after.starts_with(char::is_whitespace) {
                s = after.trim_start();
            }
        }
    }
    s
}

fn trim_token_punct(s: &str) -> &str {
    s.trim_matches(|c: char| matches!(c, '"' | '\'' | '`' | '(' | ')' | '[' | ']' | ',' | ';' | '.'))
}

fn is_digit_group(s: &str, len: usize) -> bool {
    s.len() == len && s.bytes().all(|b| b.is_ascii_digit())
}

fn try_parse_space_grouped(s: &str) -> Option<String> {
    let parts: Vec<&str> = s.split_whitespace().collect();
    if !(2..=4).contains(&parts.len()) {
        return None;
    }
    let first_len = parts[0].len();
    if !(4..=5).contains(&first_len) {
        return None;
    }
    if !parts
        .iter()
        .all(|p| p.len() == first_len && p.bytes().all(|b| b.is_ascii_alphanumeric()))
    {
        return None;
    }
    let has_digit = parts
        .iter()
        .any(|p| p.bytes().any(|b| b.is_ascii_digit()));
    if !has_digit {
        return None;
    }
    Some(parts.join(" "))
}

fn is_date_like(tok: &str) -> bool {
    let parts: Vec<&str> = tok.split('-').collect();
    if parts.len() == 3 && parts.iter().all(|p| p.bytes().all(|b| b.is_ascii_digit())) {
        let lens = (parts[0].len(), parts[1].len(), parts[2].len());
        if lens == (4, 2, 2) || lens == (2, 2, 4) {
            return true;
        }
    }
    // Pure 8-digit YYYYMMDD date
    if tok.len() == 8
        && tok.bytes().all(|b| b.is_ascii_digit())
        && (tok.starts_with("19") || tok.starts_with("20"))
    {
        if let (Ok(m), Ok(d)) = (tok[4..6].parse::<u32>(), tok[6..8].parse::<u32>()) {
            if (1..=12).contains(&m) && (1..=31).contains(&d) {
                return true;
            }
        }
    }
    false
}

fn is_valid_code_token(tok: &str) -> bool {
    if tok.len() < 6 || tok.len() > 36 {
        return false;
    }
    if !tok
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return false;
    }
    if tok.starts_with('-') || tok.ends_with('-') || tok.contains("--") {
        return false;
    }
    if is_date_like(tok) {
        return false;
    }

    if tok.contains('-') {
        let parts: Vec<&str> = tok.split('-').collect();
        if !(2..=6).contains(&parts.len()) {
            return false;
        }
        if !parts
            .iter()
            .all(|p| (3..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric()))
        {
            return false;
        }
        let alnum_len: usize = parts.iter().map(|p| p.len()).sum();
        if !(6..=32).contains(&alnum_len) {
            return false;
        }
        let has_digit = tok.bytes().any(|b| b.is_ascii_digit());
        let all_hex = parts
            .iter()
            .all(|p| p.len() >= 4 && p.bytes().all(|b| b.is_ascii_hexdigit()));
        let uniform_alpha_groups = parts.iter().all(|p| {
            p.len() == parts[0].len()
                && (4..=6).contains(&p.len())
                && p.bytes().all(|b| b.is_ascii_alphabetic())
        }) && (parts.len() >= 3
            || tok.bytes().all(|b| b.is_ascii_uppercase() || b == b'-'));
        return has_digit || all_hex || uniform_alpha_groups;
    }

    // Ungrouped standalone token: 8..=32 ASCII alnum
    if !(8..=32).contains(&tok.len()) {
        return false;
    }
    // Reject Unix timestamps (10 or 13 digits starting with 16/17/18/19)
    if (tok.len() == 10 || tok.len() == 13)
        && tok.bytes().all(|b| b.is_ascii_digit())
        && (tok.starts_with("16") || tok.starts_with("17") || tok.starts_with("18"))
    {
        return false;
    }

    let has_digit = tok.bytes().any(|b| b.is_ascii_digit());
    let all_hex = tok.len() >= 12 && tok.bytes().all(|b| b.is_ascii_hexdigit());
    has_digit || all_hex
}

fn extract_email(text: &str) -> Option<String> {
    for raw in text.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';'
            )
    }) {
        let cand = raw.trim_matches(|c: char| c == '.' || c == ':');
        if let Some((local, domain)) = cand.split_once('@') {
            if !local.is_empty()
                && !domain.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && !cand.contains('/')
                && cand.len() <= 120
            {
                return Some(cand.to_string());
            }
        }
    }
    None
}

fn infer_service(text: &str) -> Option<String> {
    // Strip email tokens so an account email like `alice@gmail.com` inside a generic file
    // does not falsely force the detected service to "Google".
    let filtered: String = text
        .split(|c: char| {
            c.is_whitespace() || matches!(c, '<' | '>' | '(' | ')' | '[' | ']' | '"' | '\'' | ',' | ';')
        })
        .filter(|tok| !tok.contains('@'))
        .collect::<Vec<_>>()
        .join(" ");
    let lower = filtered.to_lowercase();
    for &(needle, canonical) in KNOWN_SERVICES {
        if lower.contains(needle) {
            return Some(canonical.to_string());
        }
    }
    None
}

fn normalize_name(s: &str) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect()
}

fn match_existing_account(
    detected_service: Option<&str>,
    detected_email: Option<&str>,
    filename: &str,
    existing_accounts: &[(String, String)],
) -> Option<String> {
    if existing_accounts.is_empty() {
        return None;
    }

    if let (Some(svc), Some(email)) = (detected_service, detected_email) {
        let svc_norm = normalize_name(svc);
        if let Some((name, _)) = existing_accounts.iter().find(|(n, e)| {
            e.eq_ignore_ascii_case(email) && normalize_name(n).contains(&svc_norm)
        }) {
            return Some(name.clone());
        }
    }

    if let Some(svc) = detected_service {
        let svc_norm = normalize_name(svc);
        if let Some((name, _)) = existing_accounts
            .iter()
            .find(|(n, _)| normalize_name(n) == svc_norm)
        {
            return Some(name.clone());
        }
        if let Some((name, _)) = existing_accounts
            .iter()
            .find(|(n, _)| normalize_name(n).contains(&svc_norm))
        {
            return Some(name.clone());
        }
    }

    if let Some(email) = detected_email {
        let email_matches: Vec<&String> = existing_accounts
            .iter()
            .filter(|(_, e)| e.eq_ignore_ascii_case(email))
            .map(|(n, _)| n)
            .collect();
        if email_matches.len() == 1 {
            return Some(email_matches[0].clone());
        }
    }

    let file_norm = normalize_name(filename);
    if !file_norm.is_empty() {
        if let Some((name, _)) = existing_accounts.iter().find(|(n, _)| {
            let n_norm = normalize_name(n);
            n_norm.len() >= 3 && file_norm.contains(&n_norm)
        }) {
            return Some(name.clone());
        }
    }

    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_accounts() -> Vec<(String, String)> {
        vec![
            ("Google".to_string(), "alice@gmail.com".to_string()),
            ("GitHub".to_string(), "alice@dev.io".to_string()),
            ("Discord".to_string(), "alice@gmail.com".to_string()),
            ("HackerOne".to_string(), "sec@hacker.io".to_string()),
        ]
    }

    #[test]
    fn parses_noisy_google_backup_codes_txt() {
        let content = "\
SAVE YOUR BACKUP CODES
Keep these backup codes somewhere safe but accessible.

1. 1234 5678          6. 9012 3456
2. 2345 6789          7. 0123 4567
3. 3456 7890          8. 1111 2222
4. 4567 8901          9. 3333 4444
5. 5678 9012         10. 5555 6666

(alice@gmail.com)

* You can only use each backup code once.
* Need more? Visit https://g.co/2sv
* These codes were generated on: 2026-03-14.
";
        let res = parse_backup_codes_file("Backup-codes-alice.txt", content, &sample_accounts());
        assert_eq!(res.detected_service.as_deref(), Some("Google"));
        assert_eq!(res.detected_email.as_deref(), Some("alice@gmail.com"));
        assert_eq!(res.matched_account.as_deref(), Some("Google"));
        assert_eq!(
            res.codes,
            vec![
                "1234 5678",
                "9012 3456",
                "2345 6789",
                "0123 4567",
                "3456 7890",
                "1111 2222",
                "4567 8901",
                "3333 4444",
                "5678 9012",
                "5555 6666",
            ]
        );
    }

    #[test]
    fn parses_github_recovery_codes_txt() {
        let content = "\
a1b2c-d3e4f
12345-67890
f0e1d-c2b3a
a1b2c-d3e4f
99aa8-77bb6
";
        let res = parse_backup_codes_file("github-recovery-codes.txt", content, &sample_accounts());
        assert_eq!(res.detected_service.as_deref(), Some("GitHub"));
        assert_eq!(res.matched_account.as_deref(), Some("GitHub"));
        assert_eq!(
            res.codes,
            vec!["a1b2c-d3e4f", "12345-67890", "f0e1d-c2b3a", "99aa8-77bb6"]
        );
    }

    #[test]
    fn parses_discord_backup_codes_and_ignores_used_or_prose() {
        let content = "\
These are your Discord backup codes for account alice@gmail.com. Keep them safe!
Each code can only be used once.

* 1a2b-3c4d
* 5e6f-7890
* dead-beef
* 9999-8888 (used)
* abcd-1234
Generated on 2026-05-01 at 14:22:10
";
        let res = parse_backup_codes_file("discord_backup_codes.txt", content, &sample_accounts());
        assert_eq!(res.detected_service.as_deref(), Some("Discord"));
        assert_eq!(res.matched_account.as_deref(), Some("Discord"));
        assert_eq!(
            res.codes,
            vec!["1a2b-3c4d", "5e6f-7890", "dead-beef", "abcd-1234"]
        );
    }

    #[test]
    fn parses_hackerone_16_char_hex_codes() {
        let content = "\
HackerOne Two-Factor Recovery Codes
Store these recovery codes in a password manager.

1) a3f90b21c4e87d10
2) 0123456789abcdef
3) deadbeefcafebabe
4) 9f8e7d6c5b4a3210

Visit https://hackerone.com/settings/two_factor for help.
Timestamp: 1735424800
";
        let res = parse_backup_codes_file("hackerone-codes.txt", content, &sample_accounts());
        assert_eq!(res.detected_service.as_deref(), Some("HackerOne"));
        assert_eq!(res.matched_account.as_deref(), Some("HackerOne"));
        assert_eq!(
            res.codes,
            vec![
                "a3f90b21c4e87d10",
                "0123456789abcdef",
                "deadbeefcafebabe",
                "9f8e7d6c5b4a3210",
            ]
        );
    }

    #[test]
    fn skips_spent_checkbox_codes_splits_columns_ignores_email_domain_and_accepts_alpha_groups() {
        let content = "\
Account: alice@gmail.com
[x] 1111-2222
☑ 3333-4444
[ ] 5555-6666    7777-8888
1234 5678    9012 3456
WXYZ-MNOP
abcd-efgh-ijkl
Do not parse one-time or step-back prose words.
";
        let res = parse_backup_codes_file("recovery_export.txt", content, &sample_accounts());
        // Email domain alice@gmail.com must NOT force detected_service to "Google"
        assert_eq!(res.detected_service, None);
        assert_eq!(res.detected_email.as_deref(), Some("alice@gmail.com"));
        assert_eq!(
            res.codes,
            vec![
                "5555-6666",
                "7777-8888",
                "1234 5678",
                "9012 3456",
                "WXYZ-MNOP",
                "abcd-efgh-ijkl",
            ]
        );
    }
}
