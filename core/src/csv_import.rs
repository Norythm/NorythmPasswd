use std::collections::HashMap;

use crate::audit::Utc;
use crate::vault::{VaultEntry, VaultPayload};

#[derive(Debug, Clone, Default)]
pub struct CsvImportStats {
    pub added: usize,
    pub updated: usize,
    pub skipped: usize,
}

/// Escape a single field according to RFC 4180.
pub fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

/// Parse an RFC 4180 CSV document into records (handles quoted fields, embedded commas,
/// escaped `""` quotes, and multiline quoted values).
pub fn parse_csv_records(input: &str) -> Vec<Vec<String>> {
    let text = input.strip_prefix('\u{feff}').unwrap_or(input);
    let mut records: Vec<Vec<String>> = Vec::new();
    let mut current_record: Vec<String> = Vec::new();
    let mut current_field = String::new();
    let mut in_quotes = false;
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if in_quotes {
            if ch == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current_field.push('"');
                } else {
                    in_quotes = false;
                }
            } else {
                current_field.push(ch);
            }
        } else {
            match ch {
                '"' if current_field.is_empty() => {
                    in_quotes = true;
                }
                ',' => {
                    current_record.push(std::mem::take(&mut current_field));
                }
                '\r' => {
                    if chars.peek() == Some(&'\n') {
                        chars.next();
                    }
                    current_record.push(std::mem::take(&mut current_field));
                    if !current_record.iter().all(|f| f.is_empty()) {
                        records.push(std::mem::take(&mut current_record));
                    } else {
                        current_record.clear();
                    }
                }
                '\n' => {
                    current_record.push(std::mem::take(&mut current_field));
                    if !current_record.iter().all(|f| f.is_empty()) {
                        records.push(std::mem::take(&mut current_record));
                    } else {
                        current_record.clear();
                    }
                }
                other => current_field.push(other),
            }
        }
    }

    if !current_field.is_empty() || !current_record.is_empty() {
        current_record.push(current_field);
        if !current_record.iter().all(|f| f.is_empty()) {
            records.push(current_record);
        }
    }

    records
}

fn host_from_url(url: &str) -> String {
    let mut s = url.trim();
    for prefix in ["https://", "http://"] {
        if let Some(rest) = s.strip_prefix(prefix) {
            s = rest;
            break;
        }
    }
    if let Some((host_port, _)) = s.split_once(['/', '?', '#']) {
        s = host_port;
    }
    if let Some((_, after_at)) = s.rsplit_once('@') {
        s = after_at;
    }
    if let Some((host, _)) = s.split_once(':') {
        s = host;
    }
    s.strip_prefix("www.").unwrap_or(s).trim().to_string()
}

/// Parse browser (Chrome, Edge, Brave, Firefox) or Bitwarden / 1Password CSV login exports.
pub fn parse_logins_csv(content: &str) -> Result<Vec<(String, VaultEntry)>, String> {
    let records = parse_csv_records(content);
    if records.len() < 2 {
        return Err("CSV file contains no login rows".to_string());
    }

    let headers: HashMap<String, usize> = records[0]
        .iter()
        .enumerate()
        .map(|(i, h)| (h.trim().to_ascii_lowercase(), i))
        .collect();

    let find_col = |names: &[&str]| -> Option<usize> {
        names.iter().find_map(|n| headers.get(*n).copied())
    };

    let col_name = find_col(&["name", "title", "service", "account", "site"]);
    let col_url = find_col(&["login_uri", "url", "uri", "website", "origin", "hostname"]);
    let col_user = find_col(&["login_username", "username", "user", "login"]);
    let col_email = find_col(&["email", "e-mail"]);
    let col_pass = find_col(&["login_password", "password", "pass"]);
    let col_totp = find_col(&["login_totp", "totp", "otpauth", "otp", "2fa"]);
    let col_notes = find_col(&["notes", "note", "comment", "extra"]);
    let col_folder = find_col(&["folder", "section", "category", "group", "grouping"]);
    let col_fav = find_col(&["favorite", "starred", "fav"]);
    let col_type = find_col(&["type"]);
    let col_phone = find_col(&["phone"]);

    if col_pass.is_none() && col_user.is_none() && col_email.is_none() {
        return Err(
            "Unrecognized CSV header (expected Bitwarden, Chrome, Firefox, or standard login columns)"
                .to_string(),
        );
    }

    let get = |row: &[String], col: Option<usize>| -> String {
        col.and_then(|i| row.get(i))
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    };

    let now = Utc::now().to_rfc3339();
    let mut results: Vec<(String, VaultEntry)> = Vec::new();
    let mut used_names: HashMap<String, usize> = HashMap::new();

    for row in records.iter().skip(1) {
        let item_type = get(row, col_type).to_ascii_lowercase();
        if !item_type.is_empty() && item_type != "login" {
            continue;
        }

        let raw_name = get(row, col_name);
        let raw_url = get(row, col_url);
        let raw_user = get(row, col_user);
        let raw_email = get(row, col_email);
        let password = col_pass
            .and_then(|i| row.get(i))
            .cloned()
            .unwrap_or_default();
        let totp_secret = get(row, col_totp);
        let mut notes = col_notes
            .and_then(|i| row.get(i))
            .map(|s| s.trim_end().to_string())
            .unwrap_or_default();
        let folder = get(row, col_folder);
        let phone = get(row, col_phone);
        let fav_str = get(row, col_fav).to_ascii_lowercase();
        let starred = matches!(fav_str.as_str(), "1" | "true" | "yes");

        let base_name = if !raw_name.is_empty() {
            raw_name
        } else {
            host_from_url(&raw_url)
        };
        if base_name.is_empty() && raw_user.is_empty() && raw_email.is_empty() && password.is_empty()
        {
            continue;
        }
        let base_name = if base_name.is_empty() {
            "Imported Login".to_string()
        } else {
            base_name
        };

        let (email, username) = if !raw_email.is_empty() {
            (raw_email, raw_user)
        } else if raw_user.contains('@') {
            (raw_user, String::new())
        } else {
            (String::new(), raw_user)
        };

        if !raw_url.is_empty() && !notes.contains(&raw_url) && !base_name.eq_ignore_ascii_case(&raw_url)
        {
            if notes.is_empty() {
                notes = format!("URL: {raw_url}");
            } else {
                notes = format!("URL: {raw_url}\n{notes}");
            }
        }

        let section = if folder.eq_ignore_ascii_case("uncategorized") {
            String::new()
        } else {
            folder
        };

        // Ensure multiple accounts for the same site don't overwrite each other within one CSV
        let key_lower = base_name.to_ascii_lowercase();
        let seen_count = used_names.entry(key_lower).or_insert(0);
        *seen_count += 1;
        let final_name = if *seen_count == 1 {
            base_name
        } else {
            let disambig = if !email.is_empty() {
                email.as_str()
            } else if !username.is_empty() {
                username.as_str()
            } else {
                ""
            };
            if !disambig.is_empty() {
                format!("{base_name} ({disambig})")
            } else {
                format!("{base_name} ({})", *seen_count)
            }
        };

        let entry = VaultEntry {
            name: final_name.clone(),
            email,
            username,
            password,
            phone,
            notes,
            section,
            color: String::new(),
            custom_fields: Vec::new(),
            totp_secret,
            backup_codes: Vec::new(),
            starred,
            icon: None,
            last_modified: now.clone(),
        };
        results.push((final_name, entry));
    }

    if results.is_empty() {
        return Err("No login entries found in CSV".to_string());
    }

    Ok(results)
}

/// Merge parsed CSV logins into `payload`, registering categories automatically.
pub fn merge_csv_logins(
    payload: &mut VaultPayload,
    entries: Vec<(String, VaultEntry)>,
    overwrite: bool,
) -> CsvImportStats {
    let mut stats = CsvImportStats::default();
    for (name, entry) in entries {
        if !entry.section.trim().is_empty() {
            payload.add_category(&entry.section);
        }
        let existing_key = payload
            .vault
            .keys()
            .find(|k| k.eq_ignore_ascii_case(&name))
            .cloned();
        match existing_key {
            Some(k) if overwrite => {
                payload.vault.insert(k, entry);
                stats.updated += 1;
            }
            Some(_) => {
                stats.skipped += 1;
            }
            None => {
                payload.vault.insert(name, entry);
                stats.added += 1;
            }
        }
    }
    stats
}

/// Export vault logins into RFC 4180 Bitwarden-compatible CSV.
pub fn export_logins_bitwarden_csv(payload: &VaultPayload) -> String {
    let mut out = String::from(
        "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n",
    );
    let mut sorted: Vec<(&String, &VaultEntry)> = payload.vault.iter().collect();
    sorted.sort_by(|a, b| crate::vault::compare_login_entries(a.0, a.1, b.0, b.1));

    for (id, item) in sorted {
        let name = item.display_name(id);
        let folder = if item.section.trim().is_empty() {
            "Uncategorized"
        } else {
            item.section.trim()
        };
        let fav = if item.starred { "1" } else { "0" };
        let mut notes_parts = Vec::new();
        if !item.phone.is_empty() {
            notes_parts.push(format!("Phone: {}", item.phone));
        }
        if !item.email.is_empty() && !item.username.is_empty() {
            notes_parts.push(format!("Username: {}", item.username));
        }
        if !item.notes.is_empty() {
            notes_parts.push(item.notes.clone());
        }
        for cf in &item.custom_fields {
            notes_parts.push(format!("{}: {}", cf.key, cf.value));
        }
        let codes = payload.get_backup_codes_for(name);
        if !codes.is_empty() {
            notes_parts.push("=== 2FA BACKUP CODES ===".to_string());
            notes_parts.extend(codes);
        }
        let login_user = if !item.email.is_empty() {
            item.email.as_str()
        } else {
            item.username.as_str()
        };
        let notes = notes_parts.join("\n");
        let cols = [
            csv_escape(folder),
            fav.to_string(),
            "login".to_string(),
            csv_escape(name),
            csv_escape(&notes),
            String::new(),
            "0".to_string(),
            String::new(),
            csv_escape(login_user),
            csv_escape(&item.password),
            csv_escape(&item.totp_secret),
        ];
        out.push_str(&cols.join(","));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc4180_parser_handles_commas_quotes_and_multiline_notes() {
        let csv = "\
folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp
\"Work, Core\",1,login,\"GitHub, Inc.\",\"Line 1, with comma\nLine 2 \"\"quoted\"\"\",\"\",0,https://github.com,dev@example.com,\"p@ss,word\"\"1\",JBSWY3DPEHPK3PXP
Personal,0,note,My Secure Note,not a login,,,,,,
";
        let entries = parse_logins_csv(csv).expect("parse bitwarden csv");
        assert_eq!(entries.len(), 1);
        let (name, e) = &entries[0];
        assert_eq!(name, "GitHub, Inc.");
        assert_eq!(e.section, "Work, Core");
        assert!(e.starred);
        assert_eq!(e.email, "dev@example.com");
        assert_eq!(e.password, "p@ss,word\"1");
        assert_eq!(e.totp_secret, "JBSWY3DPEHPK3PXP");
        assert!(e.notes.contains("Line 1, with comma\nLine 2 \"quoted\""));
    }

    #[test]
    fn parses_chrome_and_firefox_exports_and_disambiguates_duplicate_sites() {
        let chrome = "\
name,url,username,password,note
Example,https://www.example.com/login,alice@example.com,SecPass1!,first account
Example,https://www.example.com/login,bob_handle,SecPass2!,second account
";
        let entries = parse_logins_csv(chrome).expect("parse chrome csv");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].0, "Example");
        assert_eq!(entries[0].1.email, "alice@example.com");
        assert_eq!(entries[1].0, "Example (bob_handle)");
        assert_eq!(entries[1].1.username, "bob_handle");

        let firefox = "\
\"url\",\"username\",\"password\",\"httpRealm\",\"formActionOrigin\",\"guid\",\"timeCreated\",\"timeLastUsed\",\"timePasswordChanged\"
\"https://accounts.reddit.com\",\"u_fox\",\"F0xPass!\",\"\",\"https://accounts.reddit.com\",\"{1}\",\"1\",\"2\",\"3\"
";
        let ff = parse_logins_csv(firefox).expect("parse firefox csv");
        assert_eq!(ff.len(), 1);
        assert_eq!(ff[0].0, "accounts.reddit.com");
        assert_eq!(ff[0].1.username, "u_fox");
        assert_eq!(ff[0].1.password, "F0xPass!");
    }

    #[test]
    fn bitwarden_csv_export_and_reimport_roundtrips_special_characters() {
        let mut payload = VaultPayload::default();
        let mut e = VaultEntry::default();
        e.email = "a@b.com".to_string();
        e.password = "a,b\"c\nd".to_string();
        e.section = "Finance, EU".to_string();
        e.notes = "note, \"quoted\"\nsecond line".to_string();
        e.totp_secret = "JBSWY3DPEHPK3PXP".to_string();
        e.starred = true;
        payload.vault.insert("Bank, Corp".to_string(), e);

        let csv = export_logins_bitwarden_csv(&payload);
        let parsed = parse_logins_csv(&csv).expect("reimport exported csv");
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].0, "Bank, Corp");
        assert_eq!(parsed[0].1.password, "a,b\"c\nd");
        assert_eq!(parsed[0].1.section, "Finance, EU");
        assert!(parsed[0].1.starred);
    }
}
