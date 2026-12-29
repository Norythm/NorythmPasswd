use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine as _;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[cfg(feature = "email-sync")]
use std::sync::Arc;
#[cfg(feature = "email-sync")]
use crate::vault::EmailSyncConfig;

#[cfg(feature = "email-sync")]
use std::time::Duration;

const SUBJECT_PREFIX: &str = "[NorythmPasswd] Encrypted Backup";
#[cfg(feature = "email-sync")]
const IMAP_CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
#[cfg(feature = "email-sync")]
const IMAP_OP_TIMEOUT: Duration = Duration::from_secs(45);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmailBackupInfo {
    pub uid: u32,
    pub subject: String,
    pub date: String,
    pub filename: String,
    pub size_bytes: usize,
}

#[derive(Debug)]
pub enum EmailSyncError {
    InvalidConfig(String),
    Tls(String),
    Io(std::io::Error),
    Auth(String),
    Imap(String),
    Mime(String),
    NotFound(String),
}

impl std::fmt::Display for EmailSyncError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidConfig(s) => write!(f, "invalid email sync config: {s}"),
            Self::Tls(s) => write!(f, "TLS error: {s}"),
            Self::Io(e) => write!(f, "network I/O error: {e}"),
            Self::Auth(s) => write!(f, "IMAP authentication failed: {s}"),
            Self::Imap(s) => write!(f, "IMAP protocol error: {s}"),
            Self::Mime(s) => write!(f, "MIME parse error: {s}"),
            Self::NotFound(s) => write!(f, "not found: {s}"),
        }
    }
}

impl std::error::Error for EmailSyncError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for EmailSyncError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

fn sanitize_header_value(raw: &str) -> String {
    raw.chars()
        .filter(|&c| c != '\r' && c != '\n' && c != '\0')
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| {
            c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_')
        })
        .collect();
    if cleaned.is_empty() {
        "vault_backup.npbak".to_string()
    } else if cleaned.ends_with(".npbak") {
        cleaned
    } else {
        format!("{cleaned}.npbak")
    }
}

fn wrap_base64_76(encoded: &str) -> String {
    let mut out = String::with_capacity(encoded.len() + (encoded.len() / 76) * 2 + 2);
    for chunk in encoded.as_bytes().chunks(76) {
        if let Ok(line) = std::str::from_utf8(chunk) {
            out.push_str(line);
            out.push_str("\r\n");
        }
    }
    out
}

/// Build an RFC 2822 multipart/mixed MIME message carrying an encrypted `.npbak` attachment.
/// Never embeds any plaintext secrets; `npbak_bytes` must already be NPV3-encrypted.
pub fn build_backup_mime_message(
    from_email: &str,
    filename: &str,
    npbak_bytes: &[u8],
    timestamp: DateTime<Utc>,
) -> Vec<u8> {
    let safe_email = sanitize_header_value(from_email);
    let safe_filename = sanitize_filename(filename);
    let date_hdr = timestamp.to_rfc2822();
    let subject = format!("{SUBJECT_PREFIX} ({safe_filename})");
    let boundary = format!(
        "----=_NorythmPasswd_{}_{}",
        timestamp.timestamp_millis(),
        npbak_bytes.len()
    );
    let b64_wrapped = wrap_base64_76(&BASE64.encode(npbak_bytes));

    let mut msg = String::with_capacity(b64_wrapped.len() + 1024);
    msg.push_str(&format!("From: {safe_email}\r\n"));
    msg.push_str(&format!("To: {safe_email}\r\n"));
    msg.push_str(&format!("Date: {date_hdr}\r\n"));
    msg.push_str(&format!("Subject: {subject}\r\n"));
    msg.push_str(&format!("X-NorythmPasswd-Filename: {safe_filename}\r\n"));
    msg.push_str(&format!(
        "X-NorythmPasswd-Backup-Size: {}\r\n",
        npbak_bytes.len()
    ));
    msg.push_str("MIME-Version: 1.0\r\n");
    msg.push_str(&format!(
        "Content-Type: multipart/mixed; boundary=\"{boundary}\"\r\n"
    ));
    msg.push_str("\r\n");

    // Plain-text informational part (contains zero vault data)
    msg.push_str(&format!("--{boundary}\r\n"));
    msg.push_str("Content-Type: text/plain; charset=\"utf-8\"\r\n");
    msg.push_str("Content-Transfer-Encoding: 7bit\r\n");
    msg.push_str("\r\n");
    msg.push_str("NorythmPasswd NPV3 encrypted vault backup.\r\n");
    msg.push_str(&format!("Attachment: {safe_filename}\r\n"));
    msg.push_str(&format!("UTC: {}\r\n", timestamp.to_rfc3339()));
    msg.push_str("\r\n");

    // Encrypted .npbak attachment part
    msg.push_str(&format!("--{boundary}\r\n"));
    msg.push_str(&format!(
        "Content-Type: application/octet-stream; name=\"{safe_filename}\"\r\n"
    ));
    msg.push_str(&format!(
        "Content-Disposition: attachment; filename=\"{safe_filename}\"\r\n"
    ));
    msg.push_str("Content-Transfer-Encoding: base64\r\n");
    msg.push_str("\r\n");
    msg.push_str(&b64_wrapped);
    msg.push_str(&format!("--{boundary}--\r\n"));

    msg.into_bytes()
}

fn split_headers_and_body(raw: &[u8]) -> Option<(&[u8], &[u8])> {
    for i in 0..raw.len() {
        if i + 4 <= raw.len() && &raw[i..i + 4] == b"\r\n\r\n" {
            return Some((&raw[..i], &raw[i + 4..]));
        }
        if i + 2 <= raw.len() && &raw[i..i + 2] == b"\n\n" {
            return Some((&raw[..i], &raw[i + 2..]));
        }
    }
    None
}

fn parse_headers(header_bytes: &[u8]) -> Vec<(String, String)> {
    let text = String::from_utf8_lossy(header_bytes);
    let mut headers: Vec<(String, String)> = Vec::new();
    for raw_line in text.split('\n') {
        let line = raw_line.trim_end_matches('\r');
        if line.starts_with(' ') || line.starts_with('\t') {
            if let Some((_, val)) = headers.last_mut() {
                val.push(' ');
                val.push_str(line.trim());
            }
            continue;
        }
        if let Some((name, val)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), val.trim().to_string()));
        }
    }
    headers
}

fn get_header<'a>(headers: &'a [(String, String)], name_lower: &str) -> Option<&'a str> {
    headers
        .iter()
        .find(|(k, _)| k == name_lower)
        .map(|(_, v)| v.as_str())
}

fn extract_param(header_val: &str, param_name_lower: &str) -> Option<String> {
    for segment in header_val.split(';').skip(1) {
        let seg = segment.trim();
        let Some((k, v)) = seg.split_once('=') else {
            continue;
        };
        if k.trim().eq_ignore_ascii_case(param_name_lower) {
            let trimmed = v.trim();
            let unquoted = trimmed
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(trimmed);
            if !unquoted.is_empty() {
                return Some(unquoted.to_string());
            }
        }
    }
    None
}

fn decode_base64_body(body: &[u8]) -> Result<Vec<u8>, EmailSyncError> {
    let cleaned: Vec<u8> = body
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    if cleaned.is_empty() {
        return Err(EmailSyncError::Mime("empty attachment payload".to_string()));
    }
    BASE64
        .decode(&cleaned)
        .map_err(|e| EmailSyncError::Mime(format!("invalid base64 attachment: {e}")))
}

fn find_subslice(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || needle.len() > haystack.len() {
        return None;
    }
    haystack.windows(needle.len()).position(|w| w == needle)
}

fn split_bytes_by_marker<'a>(mut data: &'a [u8], marker: &[u8]) -> Vec<&'a [u8]> {
    let mut parts = Vec::new();
    while let Some(pos) = find_subslice(data, marker) {
        parts.push(&data[..pos]);
        data = &data[pos + marker.len()..];
    }
    parts.push(data);
    parts
}

fn strip_trailing_crlf(bytes: &[u8]) -> &[u8] {
    if let Some(rest) = bytes.strip_suffix(b"\r\n") {
        rest
    } else if let Some(rest) = bytes.strip_suffix(b"\n") {
        rest
    } else {
        bytes
    }
}

/// Extract the `.npbak` filename and raw encrypted bytes from an RFC 2822 MIME message.
pub fn extract_npbak_from_mime(raw_rfc822: &[u8]) -> Result<(String, Vec<u8>), EmailSyncError> {
    let (hdr_bytes, body_bytes) = split_headers_and_body(raw_rfc822)
        .ok_or_else(|| EmailSyncError::Mime("malformed RFC 2822 message (missing body)".into()))?;
    let top_headers = parse_headers(hdr_bytes);
    let fallback_name = get_header(&top_headers, "x-norythmpasswd-filename")
        .map(|s| s.to_string())
        .unwrap_or_else(|| "vault_backup.npbak".to_string());

    let content_type = get_header(&top_headers, "content-type").unwrap_or("");

    // Single-part octet-stream fallback (if an email provider flattens MIME)
    if content_type
        .to_ascii_lowercase()
        .starts_with("application/octet-stream")
    {
        let filename = get_header(&top_headers, "content-disposition")
            .and_then(|d| extract_param(d, "filename"))
            .or_else(|| extract_param(content_type, "name"))
            .unwrap_or(fallback_name);
        let encoding = get_header(&top_headers, "content-transfer-encoding").unwrap_or("");
        let bytes = if encoding.eq_ignore_ascii_case("base64") {
            decode_base64_body(body_bytes)?
        } else {
            body_bytes.to_vec()
        };
        if bytes.is_empty() {
            return Err(EmailSyncError::Mime("empty .npbak attachment".to_string()));
        }
        return Ok((sanitize_filename(&filename), bytes));
    }

    let boundary = extract_param(content_type, "boundary").ok_or_else(|| {
        EmailSyncError::Mime("missing multipart boundary in Content-Type".to_string())
    })?;
    let marker = format!("--{boundary}");

    let mut fallback_octet: Option<(String, Vec<u8>)> = None;

    for raw_part in split_bytes_by_marker(body_bytes, marker.as_bytes())
        .into_iter()
        .skip(1)
    {
        if raw_part.starts_with(b"--") {
            break;
        }
        let part_trimmed = raw_part
            .strip_prefix(b"\r\n")
            .or_else(|| raw_part.strip_prefix(b"\n"))
            .unwrap_or(raw_part);
        let Some((p_hdr_bytes, p_body_raw)) = split_headers_and_body(part_trimmed) else {
            continue;
        };
        let p_body_bytes = strip_trailing_crlf(p_body_raw);
        let p_headers = parse_headers(p_hdr_bytes);
        let p_ct = get_header(&p_headers, "content-type").unwrap_or("");
        let p_cd = get_header(&p_headers, "content-disposition").unwrap_or("");
        let p_enc = get_header(&p_headers, "content-transfer-encoding").unwrap_or("");

        let part_filename = extract_param(p_cd, "filename")
            .or_else(|| extract_param(p_ct, "name"));

        let is_npbak_name = part_filename
            .as_deref()
            .map(|n| n.to_ascii_lowercase().ends_with(".npbak"))
            .unwrap_or(false);
        let is_octet = p_ct
            .to_ascii_lowercase()
            .starts_with("application/octet-stream")
            || p_cd.to_ascii_lowercase().starts_with("attachment");

        if is_npbak_name || is_octet {
            let decoded = if p_enc.eq_ignore_ascii_case("base64") {
                decode_base64_body(p_body_bytes)?
            } else {
                p_body_bytes.to_vec()
            };
            let fname = sanitize_filename(
                part_filename
                    .as_deref()
                    .unwrap_or(fallback_name.as_str()),
            );
            if is_npbak_name {
                return Ok((fname, decoded));
            }
            if fallback_octet.is_none() {
                fallback_octet = Some((fname, decoded));
            }
        }
    }

    fallback_octet.ok_or_else(|| {
        EmailSyncError::Mime("no .npbak encrypted backup attachment found in message".to_string())
    })
}

#[cfg(feature = "email-sync")]
type ImapTlsStream = tokio_rustls::client::TlsStream<tokio::net::TcpStream>;

#[cfg(feature = "email-sync")]
fn validate_config(cfg: &EmailSyncConfig, app_password: &str) -> Result<(), EmailSyncError> {
    if cfg.host.trim().is_empty() {
        return Err(EmailSyncError::InvalidConfig(
            "IMAP host is required".to_string(),
        ));
    }
    if cfg.port == 0 {
        return Err(EmailSyncError::InvalidConfig(
            "IMAP port must be non-zero".to_string(),
        ));
    }
    if cfg.email.trim().is_empty() {
        return Err(EmailSyncError::InvalidConfig(
            "email address is required".to_string(),
        ));
    }
    if cfg.mailbox.trim().is_empty() {
        return Err(EmailSyncError::InvalidConfig(
            "mailbox name is required".to_string(),
        ));
    }
    if app_password.trim().is_empty() {
        return Err(EmailSyncError::InvalidConfig(
            "IMAP app password is required".to_string(),
        ));
    }
    Ok(())
}

#[cfg(feature = "email-sync")]
async fn with_timeout<T, F>(dur: Duration, label: &str, fut: F) -> Result<T, EmailSyncError>
where
    F: std::future::Future<Output = Result<T, EmailSyncError>>,
{
    tokio::time::timeout(dur, fut).await.map_err(|_| {
        EmailSyncError::Io(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            format!("{label} timed out after {}s", dur.as_secs()),
        ))
    })?
}

#[cfg(feature = "email-sync")]
fn is_missing_mailbox_error(err_msg: &str) -> bool {
    let lower = err_msg.to_ascii_lowercase();
    lower.contains("nonexistent")
        || lower.contains("doesn't exist")
        || lower.contains("does not exist")
        || lower.contains("no such mailbox")
        || lower.contains("not found")
        || lower.contains("trycreate")
}

#[cfg(feature = "email-sync")]
async fn connect_imap_session(
    cfg: &EmailSyncConfig,
    app_password: &str,
) -> Result<async_imap::Session<ImapTlsStream>, EmailSyncError> {
    use tokio_rustls::rustls::{ClientConfig, OwnedTrustAnchor, RootCertStore, ServerName};
    use tokio_rustls::TlsConnector;

    validate_config(cfg, app_password)?;
    let host = cfg.host.trim().to_string();
    let addr = format!("{host}:{}", cfg.port);

    let tcp = with_timeout(IMAP_CONNECT_TIMEOUT, "IMAP TCP connect", async {
        tokio::net::TcpStream::connect(&addr)
            .await
            .map_err(EmailSyncError::Io)
    })
    .await?;

    let mut root_store = RootCertStore::empty();
    root_store.add_trust_anchors(webpki_roots::TLS_SERVER_ROOTS.iter().map(|ta| {
        OwnedTrustAnchor::from_subject_spki_name_constraints(
            ta.subject,
            ta.spki,
            ta.name_constraints,
        )
    }));

    let tls_cfg = ClientConfig::builder()
        .with_safe_defaults()
        .with_root_certificates(root_store)
        .with_no_client_auth();
    let connector = TlsConnector::from(Arc::new(tls_cfg));

    let server_name = ServerName::try_from(host.as_str())
        .map_err(|_| EmailSyncError::Tls(format!("invalid TLS server name: {host}")))?;

    let tls_stream = with_timeout(IMAP_CONNECT_TIMEOUT, "IMAP TLS handshake", async {
        connector
            .connect(server_name, tcp)
            .await
            .map_err(|e| EmailSyncError::Tls(e.to_string()))
    })
    .await?;

    let mut client = async_imap::Client::new(tls_stream);
    with_timeout(IMAP_CONNECT_TIMEOUT, "IMAP greeting", async {
        client
            .read_response()
            .await
            .map_err(|e| EmailSyncError::Imap(e.to_string()))?
            .ok_or_else(|| EmailSyncError::Imap("server closed connection before greeting".into()))
    })
    .await?;

    with_timeout(IMAP_CONNECT_TIMEOUT, "IMAP login", async {
        client
            .login(cfg.email.trim(), app_password.trim())
            .await
            .map_err(|(e, _)| EmailSyncError::Auth(e.to_string()))
    })
    .await
}

#[cfg(feature = "email-sync")]
fn parse_filename_from_subject(subject: &str, uid: u32) -> String {
    if let (Some(open), Some(close)) = (subject.rfind('('), subject.rfind(')')) {
        if close > open + 1 {
            let candidate = subject[open + 1..close].trim();
            if candidate.ends_with(".npbak") {
                return sanitize_filename(candidate);
            }
        }
    }
    format!("backup_{uid}.npbak")
}

/// Push an already-encrypted `.npbak` snapshot to the configured IMAP mailbox over pure-Rust TLS.
#[cfg(feature = "email-sync")]
pub async fn push_backup_to_imap(
    cfg: &EmailSyncConfig,
    app_password: &str,
    filename: &str,
    npbak_bytes: &[u8],
) -> Result<EmailBackupInfo, EmailSyncError> {
    if npbak_bytes.is_empty() {
        return Err(EmailSyncError::InvalidConfig(
            "backup payload cannot be empty".to_string(),
        ));
    }

    let safe_filename = sanitize_filename(filename);
    let now = Utc::now();
    let mime = build_backup_mime_message(&cfg.email, &safe_filename, npbak_bytes, now);
    let mailbox = cfg.mailbox.trim();

    let mut session = connect_imap_session(cfg, app_password).await?;

    with_timeout(IMAP_OP_TIMEOUT, "IMAP push backup", async {
        if session.select(mailbox).await.is_err() {
            let _ = session.create(mailbox).await;
            session.select(mailbox).await.map_err(|e| {
                EmailSyncError::Imap(format!("failed to select mailbox '{mailbox}': {e}"))
            })?;
        }

        session
            .append(mailbox, Some("(\\Seen)"), None, &mime)
            .await
            .map_err(|e| EmailSyncError::Imap(format!("IMAP APPEND failed: {e}")))?;

        // Re-select so the server reflects the newly appended message UID
        let _ = session.select(mailbox).await;
        let uid = session
            .uid_search("SUBJECT \"[NorythmPasswd]\"")
            .await
            .ok()
            .and_then(|set| set.into_iter().max())
            .unwrap_or(0);

        let _ = session.logout().await;

        Ok(EmailBackupInfo {
            uid,
            subject: format!("{SUBJECT_PREFIX} ({safe_filename})"),
            date: now.to_rfc3339(),
            filename: safe_filename,
            size_bytes: npbak_bytes.len(),
        })
    })
    .await
}

/// List encrypted backups stored in `cfg.mailbox`, sorted newest first (highest UID first).
#[cfg(feature = "email-sync")]
pub async fn list_imap_backups(
    cfg: &EmailSyncConfig,
    app_password: &str,
) -> Result<Vec<EmailBackupInfo>, EmailSyncError> {
    use futures::TryStreamExt;

    let mailbox = cfg.mailbox.trim();
    let mut session = connect_imap_session(cfg, app_password).await?;

    with_timeout(IMAP_OP_TIMEOUT, "IMAP list backups", async {
        if let Err(err) = session.select(mailbox).await {
            let msg = err.to_string();
            let _ = session.logout().await;
            if is_missing_mailbox_error(&msg) {
                return Ok(Vec::new());
            }
            return Err(EmailSyncError::Imap(format!(
                "failed to select mailbox '{mailbox}': {msg}"
            )));
        }

        let uid_set = match session.uid_search("SUBJECT \"[NorythmPasswd]\"").await {
            Ok(set) => set,
            Err(_) => session
                .uid_search("ALL")
                .await
                .map_err(|e| EmailSyncError::Imap(format!("UID SEARCH failed: {e}")))?,
        };
        if uid_set.is_empty() {
            let _ = session.logout().await;
            return Ok(Vec::new());
        }

        let mut uids: Vec<u32> = uid_set.into_iter().collect();
        uids.sort_unstable_by(|a, b| b.cmp(a));
        uids.truncate(100);

        let query_uids = uids
            .iter()
            .map(|u| u.to_string())
            .collect::<Vec<_>>()
            .join(",");

        let mut items: Vec<EmailBackupInfo> = Vec::new();
        {
            let mut fetches = session
                .uid_fetch(
                    &query_uids,
                    "(UID RFC822.SIZE BODY.PEEK[HEADER.FIELDS (SUBJECT DATE X-NORYTHMPASSWD-FILENAME X-NORYTHMPASSWD-BACKUP-SIZE)])",
                )
                .await
                .map_err(|e| EmailSyncError::Imap(format!("UID FETCH headers failed: {e}")))?;

            while let Some(fetch) = fetches
                .try_next()
                .await
                .map_err(|e| EmailSyncError::Imap(e.to_string()))?
            {
                let Some(uid) = fetch.uid else {
                    continue;
                };
                let headers = fetch.header().map(parse_headers).unwrap_or_default();
                let subject = get_header(&headers, "subject")
                    .unwrap_or("")
                    .to_string();
                let date = get_header(&headers, "date").unwrap_or("").to_string();
                let x_filename = get_header(&headers, "x-norythmpasswd-filename");
                let x_size = get_header(&headers, "x-norythmpasswd-backup-size")
                    .and_then(|s| s.parse::<usize>().ok());

                let looks_like_backup = x_filename.is_some()
                    || subject.contains("[NorythmPasswd]")
                    || subject.to_ascii_lowercase().contains(".npbak");
                if !looks_like_backup {
                    continue;
                }

                let filename = x_filename
                    .map(sanitize_filename)
                    .unwrap_or_else(|| parse_filename_from_subject(&subject, uid));
                let size_bytes = x_size.unwrap_or_else(|| fetch.size.unwrap_or(0) as usize);

                items.push(EmailBackupInfo {
                    uid,
                    subject,
                    date,
                    filename,
                    size_bytes,
                });
            }
        }

        let _ = session.logout().await;
        items.sort_unstable_by_key(|a| std::cmp::Reverse(a.uid));
        Ok(items)
    })
    .await
}

/// Pull a specific encrypted backup message by IMAP UID and extract its `.npbak` bytes.
#[cfg(feature = "email-sync")]
pub async fn pull_imap_backup(
    cfg: &EmailSyncConfig,
    app_password: &str,
    uid: u32,
) -> Result<(String, Vec<u8>), EmailSyncError> {
    use futures::TryStreamExt;

    let mailbox = cfg.mailbox.trim();
    let mut session = connect_imap_session(cfg, app_password).await?;

    let raw_body = with_timeout(IMAP_OP_TIMEOUT, "IMAP pull backup", async {
        session.select(mailbox).await.map_err(|e| {
            EmailSyncError::Imap(format!("failed to select mailbox '{mailbox}': {e}"))
        })?;

        let raw_body: Option<Vec<u8>> = {
            let mut fetches = session
                .uid_fetch(uid.to_string(), "RFC822")
                .await
                .map_err(|e| EmailSyncError::Imap(format!("UID FETCH RFC822 failed: {e}")))?;

            let mut found = None;
            while let Some(fetch) = fetches
                .try_next()
                .await
                .map_err(|e| EmailSyncError::Imap(e.to_string()))?
            {
                if let Some(body) = fetch.body() {
                    found = Some(body.to_vec());
                    break;
                }
            }
            found
        };

        let _ = session.logout().await;
        Ok(raw_body)
    })
    .await?;

    let raw = raw_body
        .ok_or_else(|| EmailSyncError::NotFound(format!("no backup message found for UID {uid}")))?;
    extract_npbak_from_mime(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{
        encode_encrypted_backup_with_password, restore_encrypted_backup_bytes, BackupData,
        BackupScope,
    };
    use crate::vault::{VaultEntry, VaultPayload};

    #[test]
    fn mime_build_extract_roundtrip_and_zero_plaintext_leak() {
        let mut payload = VaultPayload::default();
        let mut entry = VaultEntry::default();
        entry.email = "alice-secret@proton.me".to_string();
        entry.password = "UltraSecret-MailSync-Pw!99".to_string();
        entry.totp_secret = "JBSWY3DPEHPK3PXP".to_string();
        payload.vault.insert("GitHub".to_string(), entry);
        payload.backups.insert(
            "GitHub".to_string(),
            vec!["RECOV-1111-2222".to_string()],
        );

        let backup_pw = "SeparateBackupPassphrase!42";
        let npbak = encode_encrypted_backup_with_password(
            &payload,
            BackupScope::FullVault,
            backup_pw,
        )
        .expect("encode encrypted backup");

        let ts = DateTime::parse_from_rfc3339("2026-12-29T12:00:00Z")
            .unwrap()
            .with_timezone(&Utc);
        let raw_mime = build_backup_mime_message(
            "owner@gmail.com",
            "vault_20261229.npbak",
            &npbak,
            ts,
        );

        // Assert ZERO plaintext secrets appear anywhere in the generated MIME payload
        let mime_str = String::from_utf8_lossy(&raw_mime);
        assert!(!mime_str.contains("UltraSecret-MailSync-Pw!99"));
        assert!(!mime_str.contains("alice-secret@proton.me"));
        assert!(!mime_str.contains("JBSWY3DPEHPK3PXP"));
        assert!(!mime_str.contains("RECOV-1111-2222"));
        assert!(!mime_str.contains(backup_pw));

        // Extract and verify exact byte roundtrip + full decryption
        let (filename, extracted) =
            extract_npbak_from_mime(&raw_mime).expect("extract npbak from mime");
        assert_eq!(filename, "vault_20261229.npbak");
        assert_eq!(extracted, npbak);

        let env = restore_encrypted_backup_bytes(&extracted, backup_pw)
            .expect("decrypt extracted npbak");
        match &env.data {
            BackupData::FullVault(restored) => {
                assert_eq!(
                    restored.vault["GitHub"].password,
                    "UltraSecret-MailSync-Pw!99"
                );
                assert_eq!(restored.backups["GitHub"], vec!["RECOV-1111-2222"]);
            }
            other => panic!("expected FullVault, got {other:?}"),
        }
    }

    #[test]
    fn extract_handles_folded_headers_and_rejects_missing_attachment() {
        let payload = b"NPV3-mock-encrypted-bytes-1234567890";
        let b64 = BASE64.encode(payload);
        let folded_mime = format!(
            "From: a@b.com\r\n\
             Content-Type: multipart/mixed;\r\n\
             \tboundary=\"bnd_fold_42\"\r\n\
             \r\n\
             --bnd_fold_42\r\n\
             Content-Type: text/plain\r\n\
             \r\n\
             hello\r\n\
             --bnd_fold_42\r\n\
             Content-Type: application/octet-stream;\r\n\
             \tname=\"snap.npbak\"\r\n\
             Content-Disposition: attachment;\r\n\
             \tfilename=\"snap.npbak\"\r\n\
             Content-Transfer-Encoding: base64\r\n\
             \r\n\
             {b64}\r\n\
             --bnd_fold_42--\r\n"
        );
        let (fname, bytes) =
            extract_npbak_from_mime(folded_mime.as_bytes()).expect("folded extract");
        assert_eq!(fname, "snap.npbak");
        assert_eq!(bytes, payload);

        let no_attach = b"From: a@b.com\r\nContent-Type: text/plain\r\n\r\njust text";
        assert!(extract_npbak_from_mime(no_attach).is_err());
    }

    #[test]
    fn extract_preserves_raw_non_utf8_binary_multipart_bytes() {
        let binary_payload: Vec<u8> = vec![0x4E, 0x50, 0x56, 0x33, 0xFF, 0xFE, 0x00, 0x80, 0xAB, 0xCD];
        let mut mime = Vec::new();
        mime.extend_from_slice(
            b"From: a@b.com\r\nContent-Type: multipart/mixed; boundary=\"bnd_bin\"\r\n\r\n\
              --bnd_bin\r\nContent-Type: application/octet-stream; name=\"raw.npbak\"\r\n\
              Content-Disposition: attachment; filename=\"../evil/raw.npbak\"\r\n\
              Content-Transfer-Encoding: binary\r\n\r\n",
        );
        mime.extend_from_slice(&binary_payload);
        mime.extend_from_slice(b"\r\n--bnd_bin--\r\n");

        let (fname, bytes) = extract_npbak_from_mime(&mime).expect("binary multipart extract");
        assert_eq!(fname, "..evilraw.npbak");
        assert!(!fname.contains('/'));
        assert_eq!(bytes, binary_payload);
    }
}
