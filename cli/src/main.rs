use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use arboard::Clipboard;
use base64::Engine as _;
use clap::{Parser, Subcommand};
use colored::*;
use masterpasswd_core::audit;
use masterpasswd_core::backup::{self, BackupScope};
use masterpasswd_core::crypto::{self, Argon2Params, SALT_LEN};
use masterpasswd_core::csv_import;
use masterpasswd_core::license::{self, ActivationResult, LicenseStatus, ProFeature};
use masterpasswd_core::passgen::{self, PasswordOptions};
use masterpasswd_core::safe;
use masterpasswd_core::totp;
use masterpasswd_core::vault::{
    self, load_vault_with_password, save_vault, LoadedVault, VaultEntry, VaultPayload, Wallet,
    WalletField,
};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

static PASSWORD_FROM_STDIN: AtomicBool = AtomicBool::new(false);

#[derive(Parser)]
#[command(
    name = "np",
    author = "Norythm",
    version,
    about = "NorythmPasswd: Fast, secure local vault CLI"
)]
struct Cli {
    /// Path to vault.enc (defaults to XDG data dir ~/.local/share/norythmpasswd/vault.enc or ./vault.enc)
    #[arg(short, long, global = true)]
    vault: Option<PathBuf>,

    /// Read the master password from stdin instead of an interactive TTY prompt
    #[arg(long = "password-stdin", global = true)]
    password_stdin: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// List all or filtered accounts
    #[command(alias = "ls")]
    List {
        /// Optional search query (matches service name, username, or section)
        query: Option<String>,
        /// Filter by specific section
        #[arg(short, long)]
        section: Option<String>,
    },

    /// List all vault categories/sections with account counts
    Sections,

    /// Get account details and copy password to clipboard
    Get {
        /// Name of the service to look up
        #[arg(num_args = 1..)]
        service: Vec<String>,
        /// Print password directly to terminal instead of copying to clipboard
        #[arg(short, long)]
        show: bool,
        /// Copy email to clipboard instead of password
        #[arg(short, long)]
        email: bool,
        /// Copy live 2FA code to clipboard instead of password
        #[arg(short, long, alias = "2fa")]
        totp: bool,
        /// View or copy 2FA backup recovery codes
        #[arg(short, long)]
        codes: bool,
    },

    /// Manage 2FA emergency backup recovery codes
    #[command(alias = "backup-codes", alias = "backupcodes")]
    Codes {
        /// Optional service name to view or copy
        #[arg(num_args = 0..)]
        service: Vec<String>,
        /// Copy the first available backup code to clipboard
        #[arg(short, long)]
        copy: bool,
        /// Add backup codes for this service
        #[arg(short, long)]
        add: bool,
        /// Remove backup codes for this service
        #[arg(short, long)]
        rm: bool,
    },

    /// Generate live 6-digit 2FA / TOTP code and copy to clipboard
    #[command(alias = "2fa")]
    Totp {
        /// Name of the service
        #[arg(num_args = 1..)]
        service: Vec<String>,
    },

    /// Add a new account to the vault
    Add {
        /// Service name
        #[arg(num_args = 0..)]
        service: Vec<String>,
    },

    /// Edit an existing account
    Edit {
        /// Service name
        #[arg(num_args = 0..)]
        service: Vec<String>,
    },

    /// Remove an account from the vault
    #[command(alias = "delete")]
    Rm {
        /// Service name
        #[arg(num_args = 1..)]
        service: Vec<String>,
        /// Skip confirmation prompt
        #[arg(short, long)]
        force: bool,
    },

    /// Create a timestamped encrypted vault backup (.vault); use 'np export' for plaintext formats
    Backup {
        /// Destination folder (defaults to <vault_dir>/ENCRYPTED-BACKUPS/)
        destination: Option<PathBuf>,
    },

    /// Import accounts from a backup file (.json, .vault, .enc, or .csv)
    Import {
        /// Path to backup file (.json, .vault, .enc, or .csv)
        file: PathBuf,
    },

    /// Export vault accounts to text, CSV, JSON, or encrypted vault
    Export {
        /// Export to readable Markdown
        #[arg(long)]
        md: Option<PathBuf>,
        /// Export to plaintext
        #[arg(long)]
        txt: Option<PathBuf>,
        /// Export to Bitwarden-compatible CSV
        #[arg(long)]
        csv: Option<PathBuf>,
        /// Export to raw decrypted JSON
        #[arg(long)]
        json: Option<PathBuf>,
        /// Export to encrypted standalone vault (.vault or .enc)
        #[arg(long, alias = "enc")]
        vault: Option<PathBuf>,
    },

    /// Generate a strong random password
    #[command(alias = "gen")]
    Passgen {
        /// Password length
        #[arg(short, long, default_value_t = 20)]
        length: usize,
        /// Exclude uppercase letters
        #[arg(long = "no-upper")]
        no_upper: bool,
        /// Exclude numeric digits
        #[arg(long = "no-digits")]
        no_digits: bool,
        /// Exclude special symbols
        #[arg(long = "no-symbols")]
        no_symbols: bool,
        /// Exclude visually ambiguous characters (0, O, 1, l, I)
        #[arg(long = "exclude-ambiguous")]
        exclude_ambiguous: bool,
    },

    /// Immediately clear the system clipboard
    Clear,

    /// View, activate, or deactivate a NorythmPasswd Pro license
    License {
        #[command(subcommand)]
        action: LicenseAction,
    },

    /// View or change the persistent runtime vault location
    Path {
        /// New path for runtime vault.enc (e.g. /path/to/vault.enc)
        new_path: Option<PathBuf>,
        /// Reset runtime path back to system default (~/.local/share/norythmpasswd/vault.enc)
        #[arg(long)]
        reset: bool,
    },

    /// Sync vault and backups with remote Git repository
    Sync,

    /// Run offline vault security audit and optional HIBP k-anonymity breach check
    Audit {
        /// Query Have I Been Pwned k-anonymity API (SHA-1 5-char prefix only)
        #[arg(long)]
        hibp: bool,
    },

    /// Export encrypted granular backups (.npbak) into a target directory
    #[command(name = "sync-backup")]
    SyncBackup {
        /// Target directory for organized encrypted backups
        dir: PathBuf,
        /// Export full vault, all sections, TOTP secrets, and backup codes
        #[arg(long, conflicts_with_all = ["section", "totp", "codes"])]
        all: bool,
        /// Export a single section snapshot
        #[arg(long)]
        section: Option<String>,
        /// Export 2FA/TOTP secrets snapshot
        #[arg(long)]
        totp: bool,
        /// Export 2FA backup recovery codes snapshot
        #[arg(long)]
        codes: bool,
    },

    /// Decrypt and merge an encrypted .npbak backup into the active vault
    #[command(name = "restore-backup")]
    RestoreBackup {
        /// Path to encrypted .npbak backup file
        file: PathBuf,
        /// Overwrite existing entries, TOTP secrets, or backup codes on conflict
        #[arg(long)]
        overwrite: bool,
    },

    /// Manage encrypted wallets (crypto, bank cards, identities)
    Wallet {
        #[command(subcommand)]
        action: WalletAction,
    },

    /// Manage Encrypted Digital Safe files (.npsafe)
    Safe {
        #[command(subcommand)]
        action: SafeAction,
    },

    /// Change the vault master password (re-encrypts vault.enc and Digital Safe files)
    #[command(alias = "change-password")]
    Passwd,

    /// Push, list, or pull encrypted .npbak backups via Gmail / IMAP
    #[command(name = "email-backup")]
    EmailBackup {
        #[command(subcommand)]
        action: EmailBackupAction,
    },
}

#[derive(Subcommand)]
enum LicenseAction {
    /// Display current Pro license status and device ID
    Status,
    /// Activate a NORY-XXXX-XXXX-XXXX key online or verify an offline signed token
    Activate {
        /// Activation key or offline signed token
        key: String,
    },
    /// Deactivate this device and free its license slot
    Deactivate,
}

#[derive(Subcommand)]
enum EmailBackupAction {
    /// Encrypt and push a full vault backup (.npbak) to Gmail / IMAP
    Push {
        /// Encrypt with a separate backup password (Authy-style)
        #[arg(long = "backup-password")]
        backup_password: bool,
    },
    /// List encrypted backups stored in the configured IMAP mailbox
    #[command(alias = "ls")]
    List,
    /// Pull, decrypt, and merge an encrypted backup by IMAP UID
    Pull {
        /// IMAP UID reported by `np email-backup list`
        uid: u32,
        /// Overwrite existing entries, TOTP secrets, or backup codes on conflict
        #[arg(long)]
        overwrite: bool,
    },
}

#[derive(Subcommand)]
enum WalletAction {
    /// List all wallets in the vault
    #[command(alias = "ls")]
    List,
    /// Add a new wallet
    Add {
        /// Wallet display name
        #[arg(long)]
        name: Option<String>,
        /// Wallet type (e.g. CRYPTO, CARD, BANK, ID)
        #[arg(long = "type")]
        wallet_type: Option<String>,
        /// Optional hex/named color tag
        #[arg(long)]
        color: Option<String>,
    },
    /// View wallet details
    Get {
        /// Wallet ID or name
        #[arg(num_args = 1..)]
        query: Vec<String>,
        /// Reveal secret fields instead of masking them
        #[arg(short, long)]
        show: bool,
    },
    /// Remove a wallet
    #[command(alias = "delete")]
    Rm {
        /// Wallet ID or name
        #[arg(num_args = 1..)]
        query: Vec<String>,
        /// Skip confirmation prompt
        #[arg(short, long)]
        force: bool,
    },
}

#[derive(Subcommand)]
enum SafeAction {
    /// List all encrypted files stored in the Digital Safe
    #[command(alias = "ls")]
    List,
    /// Encrypt and add a file to the Digital Safe
    Add {
        /// Path to file to encrypt into the safe
        file: PathBuf,
        /// Optional description / notes
        #[arg(short, long)]
        notes: Option<String>,
    },
    /// Decrypt and export a safe file to disk (verifies SHA-256)
    Export {
        /// Safe file ID (or unique prefix) or original filename
        id_or_name: String,
        /// Destination file path or directory
        dest: PathBuf,
    },
    /// Delete a file from the Digital Safe
    #[command(alias = "delete")]
    Rm {
        /// Safe file ID (or unique prefix) or original filename
        id_or_name: String,
        /// Skip confirmation prompt
        #[arg(short, long)]
        force: bool,
    },
}

fn license_key_path() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        return b.config_dir().join("norythmpasswd").join("license.key");
    }
    PathBuf::from(".license.key")
}

fn legacy_license_key_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.config_dir().join("masterpasswd").join("license.key"))
}

fn license_ref_path() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        return b.config_dir().join("norythmpasswd").join("license.ref");
    }
    PathBuf::from(".license.ref")
}

fn legacy_license_ref_path() -> Option<PathBuf> {
    directories::BaseDirs::new().map(|b| b.config_dir().join("masterpasswd").join("license.ref"))
}

fn load_license_key_file() -> Option<String> {
    let content = std::fs::read_to_string(license_key_path())
        .ok()
        .or_else(|| legacy_license_key_path().and_then(|p| std::fs::read_to_string(p).ok()))?;
    let trimmed = content.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn load_license_ref_file() -> Option<String> {
    let content = std::fs::read_to_string(license_ref_path())
        .ok()
        .or_else(|| legacy_license_ref_path().and_then(|p| std::fs::read_to_string(p).ok()))?;
    let trimmed = content.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

fn remove_license_files() {
    for p in [
        Some(license_key_path()),
        legacy_license_key_path(),
        Some(license_ref_path()),
        legacy_license_ref_path(),
    ]
    .into_iter()
    .flatten()
    {
        if p.exists() {
            let _ = std::fs::remove_file(p);
        }
    }
}

fn current_license_status() -> LicenseStatus {
    let device_hash = license::compute_local_device_hash();
    match load_license_key_file() {
        Some(tok) => match license::verify_license_for_device(&tok, &device_hash) {
            Ok(status) => status,
            Err(e) => LicenseStatus::Invalid(e.to_string()),
        },
        None => LicenseStatus::Unlicensed,
    }
}

fn require_pro_feature(feature: ProFeature, feature_label: &str) {
    if cfg!(feature = "dev-pro") {
        return;
    }
    let status = current_license_status();
    if !license::is_feature_enabled(&status, feature) {
        eprintln!(
            "{}: {} requires an active NorythmPasswd Pro license. Run 'np license activate <KEY>'.",
            "Pro Required".yellow().bold(),
            feature_label
        );
        std::process::exit(1);
    }
}

fn clear_clipboard_now() -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var("WAYLAND_DISPLAY").is_ok() {
            if let Ok(status) = std::process::Command::new("wl-copy")
                .arg("-c")
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
            {
                if status.success() {
                    return Ok(());
                }
            }
        }
        if std::env::var("DISPLAY").is_ok() {
            if let Ok(mut child) = std::process::Command::new("xclip")
                .args(["-selection", "clipboard"])
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    return Ok(());
                }
            }
            if let Ok(status) = std::process::Command::new("xsel")
                .args(["--clipboard", "--clear"])
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
            {
                if status.success() {
                    return Ok(());
                }
            }
        }
    }
    let mut cb = Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    cb.clear()
        .or_else(|_| cb.set_text(""))
        .map_err(|e| format!("Failed to clear clipboard: {e}"))
}

fn get_config_path() -> PathBuf {
    if let Some(b) = directories::BaseDirs::new() {
        let np_path = b.config_dir().join("norythmpasswd").join("config.json");
        if np_path.exists() {
            return np_path;
        }
        let mp_path = b.config_dir().join("masterpasswd").join("config.json");
        if mp_path.exists() {
            return mp_path;
        }
        return np_path;
    }
    PathBuf::from(".np_config.json")
}

fn resolve_vault_paths(custom_vault: Option<&PathBuf>) -> (PathBuf, PathBuf) {
    if let Some(p) = custom_vault {
        let abs = resolve_destination_path(p);
        let salt = abs.with_extension("salt");
        return (abs, salt);
    }
    if let Ok(env_path) = std::env::var("NP_VAULT").or_else(|_| std::env::var("MP_VAULT")) {
        if !env_path.trim().is_empty() {
            let p = resolve_destination_path(&PathBuf::from(env_path.trim()));
            let salt = p.with_extension("salt");
            return (p, salt);
        }
    }
    let cfg_path = get_config_path();
    if cfg_path.exists() {
        if let Ok(content) = std::fs::read_to_string(&cfg_path) {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(s) = val.get("vault_path").and_then(|x| x.as_str()) {
                    if !s.trim().is_empty() {
                        let p = resolve_destination_path(&PathBuf::from(s.trim()));
                        let salt = p.with_extension("salt");
                        return (p, salt);
                    }
                }
            }
        }
    }
    let cwd_vault = PathBuf::from("vault.enc");
    if cwd_vault.exists() {
        return (cwd_vault, PathBuf::from("vault.salt"));
    }
    let base = directories::BaseDirs::new()
        .map(|b| {
            let mp_base = b.data_local_dir().join("masterpasswd");
            let np_base = b.data_local_dir().join("norythmpasswd");
            if mp_base.join("vault.enc").exists() && !np_base.join("vault.enc").exists() {
                mp_base
            } else {
                np_base
            }
        })
        .unwrap_or_else(|| PathBuf::from(".norythmpasswd"));
    let _ = std::fs::create_dir_all(&base);
    (base.join("vault.enc"), base.join("vault.salt"))
}

fn read_legacy_salt(salt_path: &Path) -> Option<Vec<u8>> {
    if salt_path.exists() {
        if let Ok(content) = std::fs::read_to_string(salt_path) {
            let hex_clean = content.trim();
            if let Ok(bytes) = hex::decode(hex_clean) {
                if bytes.len() == SALT_LEN {
                    return Some(bytes);
                }
            }
        }
    }
    None
}

fn prompt_password(prompt: &str) -> String {
    if PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
        let mut buf = String::new();
        let _ = io::stdin().read_line(&mut buf);
        while buf.ends_with('\n') || buf.ends_with('\r') {
            buf.pop();
        }
        return buf;
    }
    rpassword::prompt_password(prompt).unwrap_or_default()
}

fn prompt_line(prompt: &str) -> String {
    print!("{}", prompt);
    let _ = io::stdout().flush();
    let mut buf = String::new();
    let _ = io::stdin().read_line(&mut buf);
    buf.trim().to_string()
}

fn generate_totp_code(secret: &str) -> Option<(String, u64)> {
    totp::generate_totp(secret)
        .ok()
        .map(|t| (t.code, t.remaining_secs))
}

fn resolve_destination_path(p: &Path) -> PathBuf {
    if p.is_absolute() {
        p.to_path_buf()
    } else if let Ok(cwd) = std::env::current_dir() {
        cwd.join(p)
    } else {
        p.to_path_buf()
    }
}

fn create_vault_archive(path: &Path, salt_hex: &str, enc_bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let file = std::fs::File::create(path).map_err(|e| format!("Failed to create file: {e}"))?;
    let mut zip = zip::ZipWriter::new(file);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    zip.start_file("security_cfg.json", options)
        .map_err(|e| format!("Zip error: {e}"))?;
    let sec_json = serde_json::json!({
        "salt": salt_hex,
        "hash": ""
    });
    let sec_b64 = base64::engine::general_purpose::STANDARD.encode(sec_json.to_string());
    zip.write_all(sec_b64.as_bytes())
        .map_err(|e| format!("Zip write error: {e}"))?;

    zip.start_file("vault.enc", options)
        .map_err(|e| format!("Zip error: {e}"))?;
    zip.write_all(enc_bytes)
        .map_err(|e| format!("Zip write error: {e}"))?;

    zip.finish().map_err(|e| format!("Zip finish error: {e}"))?;
    Ok(())
}

fn read_vault_archive(path: &Path) -> Result<(String, Vec<u8>), String> {
    let file = std::fs::File::open(path).map_err(|e| format!("Failed to open file: {e}"))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| format!("Invalid zip archive: {e}"))?;

    let mut salt_hex = String::new();
    let mut enc_bytes = Vec::new();

    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| format!("Zip read error: {e}"))?;
        let name = file.name().to_string();
        if name.ends_with("security_cfg.json") || name.ends_with(".sysconfig") {
            let mut content = String::new();
            let _ = file.read_to_string(&mut content);
            if let Some(cfg) = crypto::decode_sys_config(&content) {
                if let Some(s) = cfg.get("salt").and_then(|x| x.as_str()) {
                    salt_hex = s.to_string();
                }
            } else if let Ok(cfg) = serde_json::from_str::<serde_json::Value>(&content) {
                if let Some(s) = cfg.get("salt").and_then(|x| x.as_str()) {
                    salt_hex = s.to_string();
                }
            }
        } else if name.ends_with("vault.enc") {
            let _ = file.read_to_end(&mut enc_bytes);
        }
    }

    if salt_hex.is_empty() || enc_bytes.is_empty() {
        return Err("Archive does not contain valid security_cfg.json and vault.enc".into());
    }
    Ok((salt_hex, enc_bytes))
}

fn format_txt_vault(payload: &VaultPayload) -> String {
    let mut out = format!("=== PASSWORDS VAULT (Total: {}) ===\n\n", payload.vault.len());
    let mut sorted: Vec<(&String, &VaultEntry)> = payload.vault.iter().collect();
    sorted.sort_by(|a, b| {
        a.1.section
            .cmp(&b.1.section)
            .then_with(|| vault::compare_login_entries(a.0, a.1, b.0, b.1))
    });

    let mut current_sec = String::new();
    for (id, entry) in sorted {
        let name = entry.display_name(id);
        let sec = if entry.section.is_empty() { "Uncategorized".to_string() } else { entry.section.clone() };
        if sec != current_sec {
            current_sec = sec;
            out.push_str(&format!("========================================\nSECTION: {}\n========================================\n\n", current_sec));
        }
        let star = if entry.starred { "[*] " } else { "" };
        out.push_str(&format!("Service     : {}{}\n", star, name));
        if !entry.email.is_empty() {
            out.push_str(&format!("User/Email  : {}\n", entry.email));
        }
        if !entry.password.is_empty() {
            out.push_str(&format!("Password    : {}\n", entry.password));
        }
        if !entry.totp_secret.is_empty() {
            out.push_str(&format!("2FA/TOTP    : {}\n", entry.totp_secret));
        }
        if !entry.phone.is_empty() {
            out.push_str(&format!("Phone       : {}\n", entry.phone));
        }
        if !entry.notes.is_empty() {
            out.push_str(&format!("Notes       : {}\n", entry.notes));
        }
        for cf in &entry.custom_fields {
            out.push_str(&format!("{:<12}: {}\n", cf.key, cf.value));
        }
        let codes = payload.get_backup_codes_for(id);
        if !codes.is_empty() {
            out.push_str(&format!("Backup Codes: {}\n", codes.join(", ")));
        }
        out.push_str("----------------------------------------\n\n");
    }

    let standalone_codes: Vec<(&String, &Vec<String>)> = payload
        .backups
        .iter()
        .filter(|(s, _)| !payload.vault.contains_key(*s))
        .collect();

    if !standalone_codes.is_empty() {
        out.push_str("========================================\nSECTION: Standalone 2FA Backup Codes\n========================================\n\n");
        for (s, codes) in standalone_codes {
            out.push_str(&format!("Service     : {}\n", s));
            out.push_str(&format!("Backup Codes: {}\n", codes.join(", ")));
            out.push_str("----------------------------------------\n\n");
        }
    }

    out
}

fn format_md_vault(payload: &VaultPayload) -> String {
    let mut out = format!("# Complete Passwords & 2FA Vault\n\n> Total Accounts: {}\n\n", payload.vault.len());
    let mut sorted: Vec<(&String, &VaultEntry)> = payload.vault.iter().collect();
    sorted.sort_by(|a, b| {
        a.1.section
            .cmp(&b.1.section)
            .then_with(|| vault::compare_login_entries(a.0, a.1, b.0, b.1))
    });

    let mut current_sec = String::new();
    for (id, entry) in sorted {
        let name = entry.display_name(id);
        let sec = if entry.section.is_empty() { "Uncategorized".to_string() } else { entry.section.clone() };
        if sec != current_sec {
            current_sec = sec;
            out.push_str(&format!("## {}\n\n", current_sec));
        }
        let star = if entry.starred { "⭐ " } else { "" };
        out.push_str(&format!("### {}{}\n", star, name));
        if !entry.email.is_empty() {
            out.push_str(&format!("- **Username / Email**: `{}`\n", entry.email));
        }
        if !entry.password.is_empty() {
            out.push_str(&format!("- **Password**: `{}`\n", entry.password));
        }
        if !entry.totp_secret.is_empty() {
            out.push_str(&format!("- **🔑 2FA / TOTP Secret**: `{}`\n", entry.totp_secret));
        }
        if !entry.phone.is_empty() {
            out.push_str(&format!("- **Phone**: `{}`\n", entry.phone));
        }
        if !entry.notes.is_empty() {
            out.push_str(&format!("- **Notes**: {}\n", entry.notes));
        }
        for cf in &entry.custom_fields {
            out.push_str(&format!("- **{}**: `{}`\n", cf.key, cf.value));
        }
        let codes = payload.get_backup_codes_for(id);
        if !codes.is_empty() {
            out.push_str("- **🛡️ 2FA Backup Recovery Codes**:\n");
            for c in codes {
                out.push_str(&format!("  - `{}`\n", c));
            }
        }
        out.push('\n');
    }

    let standalone_codes: Vec<(&String, &Vec<String>)> = payload
        .backups
        .iter()
        .filter(|(s, _)| !payload.vault.contains_key(*s))
        .collect();

    if !standalone_codes.is_empty() {
        out.push_str("## Standalone 2FA Backup Codes\n\n");
        for (s, codes) in standalone_codes {
            out.push_str(&format!("### 🛡️ {}\n\n", s));
            out.push_str("- **Recovery Codes**:\n");
            for c in codes {
                out.push_str(&format!("  - `{}`\n", c));
            }
            out.push('\n');
        }
    }

    out
}

fn update_config_vault_path(cfg_path: &Path, new_vault_path: Option<&str>) -> Result<(), String> {
    let mut obj = std::fs::read_to_string(cfg_path)
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&s).ok())
        .unwrap_or_default();

    match new_vault_path {
        Some(p) => {
            obj.insert(
                "vault_path".to_string(),
                serde_json::Value::String(p.to_string()),
            );
        }
        None => {
            obj.remove("vault_path");
        }
    }

    let serialized = serde_json::to_string_pretty(&serde_json::Value::Object(obj))
        .map_err(|e| e.to_string())?;
    vault::write_file_atomic_private_sync(cfg_path, serialized.as_bytes())
        .map_err(|e| e.to_string())
}

fn format_csv_vault(payload: &VaultPayload) -> String {
    csv_import::export_logins_bitwarden_csv(payload)
}

fn generate_random_password(len: usize) -> String {
    let opts = PasswordOptions {
        length: len.max(1),
        ..Default::default()
    };
    passgen::generate_password(&opts).expect("non-empty default charset")
}

async fn get_unlocked_vault(
    vault_path: &Path,
    salt_path: &Path,
) -> Result<LoadedVault, String> {
    if !vault_path.exists() {
        println!("{}", "No vault found. Creating a new one.".yellow());
        let mut pass1 = prompt_password("Set Master Password: ");
        if pass1.is_empty() {
            return Err("Password cannot be empty".into());
        }
        if !PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
            let mut pass2 = prompt_password("Confirm Master Password: ");
            if pass1 != pass2 {
                pass1.zeroize();
                pass2.zeroize();
                return Err("Passwords do not match".into());
            }
            pass2.zeroize();
        }
        let salt = crypto::generate_salt();
        let params = Argon2Params::default();
        let key = crypto::derive_key_argon2id_with_params(pass1.as_bytes(), &salt, params)
            .map_err(|e| format!("Failed to derive key: {e}"))?;
        pass1.zeroize();
        let payload = VaultPayload::default();
        save_vault(vault_path, key.as_ref(), salt, params, &payload)
            .await
            .map_err(|e| format!("Failed to initialize vault: {e}"))?;
        println!("{}", "Vault created successfully with V3 Argon2id encryption.".green());
        return Ok(LoadedVault {
            payload,
            key,
            salt,
            params,
            upgraded: false,
        });
    }

    let legacy_salt = read_legacy_salt(salt_path);
    let max_attempts: usize = if PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
        1
    } else {
        3
    };

    let mut loaded_opt = None;
    for attempt in 1..=max_attempts {
        let mut pass = prompt_password("Master Password: ");
        match load_vault_with_password(vault_path, &pass, legacy_salt.as_deref()).await {
            Ok(loaded) => {
                pass.zeroize();
                loaded_opt = Some(loaded);
                break;
            }
            Err(_) => {
                pass.zeroize();
                let remaining = max_attempts - attempt;
                if remaining > 0 {
                    eprintln!(
                        "{}: Incorrect password — {} {} left.",
                        "Error".red().bold(),
                        remaining,
                        if remaining == 1 { "attempt" } else { "attempts" }
                    );
                } else {
                    return Err("Incorrect password — 0 attempts left. Exiting.".to_string());
                }
            }
        }
    }
    let mut loaded = loaded_opt.ok_or_else(|| "Vault unlock failed.".to_string())?;

    if loaded.upgraded {
        let _ = save_vault(
            vault_path,
            loaded.key.as_ref(),
            loaded.salt,
            loaded.params,
            &loaded.payload,
        )
        .await;
        loaded.upgraded = false;
    }

    Ok(loaded)
}

fn normalize_service_name(s: &str) -> String {
    s.trim().to_lowercase().replace([' ', '_'], "-")
}

fn format_cli_account_label(payload: &VaultPayload, id: &str) -> String {
    let Some(entry) = payload.vault.get(id) else {
        return id.to_string();
    };
    let disp = entry.display_name(id);
    let duplicate_count = payload
        .vault
        .iter()
        .filter(|(k, e)| e.display_name(k).eq_ignore_ascii_case(disp))
        .count();
    if duplicate_count <= 1 {
        return disp.to_string();
    }
    let mut meta = Vec::new();
    if !entry.email.is_empty() {
        meta.push(entry.email.as_str());
    } else if !entry.username.is_empty() {
        meta.push(entry.username.as_str());
    }
    if !entry.section.is_empty() {
        meta.push(entry.section.as_str());
    }
    if meta.is_empty() {
        format!("{disp} ({id})")
    } else {
        format!("{disp} ({})", meta.join(" · "))
    }
}

fn find_vault_account<'a>(
    vault: &'a HashMap<String, VaultEntry>,
    query: &str,
) -> Option<(&'a String, &'a VaultEntry)> {
    let q = query.trim();
    if q.is_empty() {
        return None;
    }
    // Exact internal ID match resolves unambiguously (e.g. LOGIN_... copied from `np list`)
    if q.starts_with("LOGIN_") {
        if let Some(pair) = vault.get_key_value(q) {
            return Some(pair);
        }
    }

    let norm = normalize_service_name(q);
    let mut exact_matches: Vec<(&'a String, &'a VaultEntry)> = vault
        .iter()
        .filter(|(k, e)| {
            let disp = e.display_name(k);
            k.eq_ignore_ascii_case(q)
                || disp.eq_ignore_ascii_case(q)
                || normalize_service_name(k) == norm
                || normalize_service_name(disp) == norm
        })
        .collect();
    exact_matches.sort_by(|a, b| vault::compare_login_entries(a.0, a.1, b.0, b.1));

    let matches = if !exact_matches.is_empty() {
        exact_matches
    } else {
        let lower = q.to_lowercase();
        let mut partial: Vec<(&'a String, &'a VaultEntry)> = vault
            .iter()
            .filter(|(k, e)| {
                let disp = e.display_name(k);
                k.to_lowercase().contains(&lower)
                    || disp.to_lowercase().contains(&lower)
                    || normalize_service_name(k).contains(&norm)
                    || normalize_service_name(disp).contains(&norm)
            })
            .collect();
        partial.sort_by(|a, b| vault::compare_login_entries(a.0, a.1, b.0, b.1));
        partial
    };

    if matches.len() == 1 {
        Some(matches[0])
    } else if matches.is_empty() {
        None
    } else {
        println!("\n{}", format!("Multiple accounts found for '{}':", query).yellow().bold());
        for (i, (m_id, m_entry)) in matches.iter().enumerate() {
            let disp = m_entry.display_name(m_id);
            let email_str = if !m_entry.email.is_empty() {
                format!(" ({})", m_entry.email)
            } else if !m_entry.username.is_empty() {
                format!(" ({})", m_entry.username)
            } else {
                String::new()
            };
            let sec_str = if m_entry.section.is_empty() {
                String::new()
            } else {
                format!(" [{}]", m_entry.section.magenta())
            };
            let id_str = if m_id.as_str() != disp {
                format!(" {{{}}}", m_id.dimmed())
            } else {
                String::new()
            };
            println!(
                "  [{}] {}{}{}{}",
                i + 1,
                disp.cyan().bold(),
                email_str.dimmed(),
                sec_str,
                id_str
            );
        }
        let choice = prompt_line(&format!("\nSelect account [1-{}] (default: 1): ", matches.len()));
        let sel_idx = choice.parse::<usize>().unwrap_or(1);
        let sel_idx = if sel_idx > 0 && sel_idx <= matches.len() {
            sel_idx - 1
        } else {
            0
        };
        Some(matches[sel_idx])
    }
}

async fn save_vault_and_sync(
    vault_path: &Path,
    _salt_path: &Path,
    loaded: &LoadedVault,
) -> Result<(), String> {
    save_vault(
        vault_path,
        loaded.key.as_ref(),
        loaded.salt,
        loaded.params,
        &loaded.payload,
    )
    .await
    .map_err(|e| format!("Failed to save vault: {e}"))?;

    let parent_dir = vault_path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|| PathBuf::from("."));
    let _ = vault::ensure_private_dir_sync(&parent_dir);

    let enc_dir = parent_dir.join("ENCRYPTED-BACKUPS");
    let _ = vault::ensure_private_dir_sync(&enc_dir);

    let salt_hex = hex::encode(loaded.salt);
    let enc_archive = enc_dir.join("1_VAULT_ALL_IN_ONE.vault");
    if let Ok(raw_json_bytes) = serde_json::to_vec(&loaded.payload).map(Zeroizing::new) {
        if let Ok(enc_bytes) = crypto::encrypt_vault_v3_with_key(
            &raw_json_bytes,
            loaded.key.as_ref(),
            loaded.salt,
            loaded.params,
        ) {
            let _ = create_vault_archive(&enc_archive, &salt_hex, &enc_bytes);
        }
    }

    let enc_codes_archive = enc_dir.join("2_BACKUP_CODES.vault");
    if let Ok(raw_codes_bytes) = serde_json::to_vec(&loaded.payload.backups).map(Zeroizing::new) {
        if let Ok(enc_codes_bytes) = crypto::encrypt_vault_v3_with_key(
            &raw_codes_bytes,
            loaded.key.as_ref(),
            loaded.salt,
            loaded.params,
        ) {
            let _ = create_vault_archive(&enc_codes_archive, &salt_hex, &enc_codes_bytes);
        }
    }

    Ok(())
}

fn copy_to_clipboard_with_timeout(secret: &str, service_name: &str, timeout_secs: u64) {
    let mut copied = false;
    let secret_hash = hex::encode(Sha256::digest(secret.as_bytes()));

    #[cfg(target_os = "linux")]
    {
        if std::env::var("WAYLAND_DISPLAY").is_ok() {
            let mut wl_ok = false;
            for args in [vec!["-n", "--sensitive"], vec!["-n"]] {
                if let Ok(mut child) = std::process::Command::new("wl-copy")
                    .args(&args)
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(secret.as_bytes());
                    }
                    if child.wait().map(|s| s.success()).unwrap_or(false) {
                        wl_ok = true;
                        break;
                    }
                }
            }
            if wl_ok {
                copied = true;
                let script = format!(
                    "sleep {timeout_secs}; cur=$(wl-paste -n 2>/dev/null | sha256sum | cut -d' ' -f1); [ \"$cur\" = \"{secret_hash}\" ] && wl-copy -c"
                );
                let _ = std::process::Command::new("sh")
                    .args(["-c", &script])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn();
            }
        }

        if !copied && std::env::var("DISPLAY").is_ok() {
            if let Ok(mut child) = std::process::Command::new("xclip")
                .args(["-selection", "clipboard"])
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                if let Some(mut stdin) = child.stdin.take() {
                    let _ = stdin.write_all(secret.as_bytes());
                }
                if child.wait().map(|s| s.success()).unwrap_or(false) {
                    copied = true;
                    let script = format!(
                        "sleep {timeout_secs}; cur=$(xclip -o -selection clipboard 2>/dev/null | sha256sum | cut -d' ' -f1); [ \"$cur\" = \"{secret_hash}\" ] && xclip -selection clipboard </dev/null"
                    );
                    let _ = std::process::Command::new("sh")
                        .args(["-c", &script])
                        .stdin(std::process::Stdio::null())
                        .stdout(std::process::Stdio::null())
                        .stderr(std::process::Stdio::null())
                        .spawn();
                }
            }

            if !copied {
                if let Ok(mut child) = std::process::Command::new("xsel")
                    .args(["--clipboard", "--input"])
                    .stdin(std::process::Stdio::piped())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                {
                    if let Some(mut stdin) = child.stdin.take() {
                        let _ = stdin.write_all(secret.as_bytes());
                    }
                    if child.wait().map(|s| s.success()).unwrap_or(false) {
                        copied = true;
                        let script = format!(
                            "sleep {timeout_secs}; cur=$(xsel --clipboard --output 2>/dev/null | sha256sum | cut -d' ' -f1); [ \"$cur\" = \"{secret_hash}\" ] && xsel --clipboard --clear"
                        );
                        let _ = std::process::Command::new("sh")
                            .args(["-c", &script])
                            .stdin(std::process::Stdio::null())
                            .stdout(std::process::Stdio::null())
                            .stderr(std::process::Stdio::null())
                            .spawn();
                    }
                }
            }
        }
    }

    if !copied {
        if let Ok(mut cb) = Clipboard::new() {
            if cb.set_text(secret).is_ok() {
                copied = true;
                #[cfg(target_os = "windows")]
                {
                    use std::os::windows::process::CommandExt;
                    let ps = format!(
                        "Start-Sleep -Seconds {timeout_secs}; $c = Get-Clipboard -Raw; if ($null -ne $c) {{ $h = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash([Text.Encoding]::UTF8.GetBytes($c))).Replace('-','').ToLower(); if ($h -eq '{secret_hash}') {{ Set-Clipboard -Value '' }} }}"
                    );
                    let _ = std::process::Command::new("powershell")
                        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
                        .creation_flags(0x08000000)
                        .spawn();
                }
                #[cfg(not(target_os = "windows"))]
                {
                    let _ = &secret_hash;
                }
            }
        }
    }

    if copied {
        println!(
            "{} Copied '{}' to clipboard! (auto-clears in {}s)",
            "✔".green().bold(),
            service_name.cyan(),
            timeout_secs
        );
    } else {
        eprintln!(
            "{} Could not copy to clipboard. Use '--show' or '-s' to reveal.",
            "Warning:".yellow().bold()
        );
    }
}

#[tokio::main]
async fn main() {
    #[cfg(target_os = "windows")]
    {
        let _ = colored::control::set_virtual_terminal(true);
    }

    let cli = Cli::parse();
    PASSWORD_FROM_STDIN.store(cli.password_stdin, Ordering::Relaxed);
    let (vault_path, salt_path) = resolve_vault_paths(cli.vault.as_ref());

    match cli.command {
        Commands::Passgen {
            length,
            no_upper,
            no_digits,
            no_symbols,
            exclude_ambiguous,
        } => {
            let opts = PasswordOptions {
                length: length.max(1),
                uppercase: !no_upper,
                lowercase: true,
                digits: !no_digits,
                symbols: !no_symbols,
                exclude_ambiguous,
            };
            let pass = match passgen::generate_password(&opts) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let strength = passgen::evaluate_strength(&pass);
            println!(
                "Generated Password: {} ({}, {:.1} bits)",
                pass.bold().green(),
                strength.tier,
                strength.entropy_bits
            );
        }

        Commands::Clear => match clear_clipboard_now() {
            Ok(()) => println!("{} Clipboard cleared.", "✔".green().bold()),
            Err(e) => {
                eprintln!("{}: {}", "Error".red().bold(), e);
                std::process::exit(1);
            }
        },

        Commands::License { action } => match action {
            LicenseAction::Status => {
                let device_name = license::local_device_name();
                let status = current_license_status();
                println!("\n{}", "=== NORYTHMPASSWD LICENSE ===".bold().cyan());
                println!("Device : {}", device_name.cyan());
                match status {
                    LicenseStatus::Active(claims) => {
                        println!("Status : {}", "Pro Active".green().bold());
                        println!("Holder : {}", claims.sub);
                        println!("Plan   : {:?}", claims.plan);
                        if let Some(exp) = claims.expires_at {
                            println!("Expires: {}", exp.format("%Y-%m-%d"));
                        }
                    }
                    LicenseStatus::Expired(claims) => {
                        println!("Status : {}", "Expired".yellow().bold());
                        println!("Holder : {}", claims.sub);
                    }
                    LicenseStatus::Unlicensed => {
                        println!("Status : {}", "Free (Unlicensed)".dimmed());
                    }
                    LicenseStatus::Invalid(reason) => {
                        println!("Status : {} ({reason})", "Invalid".red().bold());
                    }
                }
                println!();
            }

            LicenseAction::Activate { key } => {
                let raw = key.trim();
                if raw.is_empty() {
                    eprintln!("{}: License key cannot be empty.", "Error".red().bold());
                    std::process::exit(1);
                }
                let device_hash = license::compute_local_device_hash();
                let device_name = license::local_device_name();

                if raw.contains('.') {
                    match license::verify_license_for_device(raw, &device_hash) {
                        Ok(LicenseStatus::Active(claims)) => {
                            if let Err(e) = vault::write_file_atomic_private_sync(
                                &license_key_path(),
                                raw.as_bytes(),
                            ) {
                                eprintln!("{}: Failed to save license: {}", "Error".red().bold(), e);
                                std::process::exit(1);
                            }
                            for rp in [Some(license_ref_path()), legacy_license_ref_path()]
                                .into_iter()
                                .flatten()
                            {
                                let _ = std::fs::remove_file(rp);
                            }
                            println!(
                                "{} Offline Pro license activated for {}!",
                                "✔".green().bold(),
                                claims.sub.cyan()
                            );
                        }
                        Ok(other) => {
                            eprintln!("{}: License not active ({other:?}).", "Error".red().bold());
                            std::process::exit(1);
                        }
                        Err(e) => {
                            eprintln!("{}: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    }
                } else {
                    let endpoint = license::resolved_activation_endpoint();
                    match license::activate_license_online(
                        &endpoint,
                        raw,
                        &device_hash,
                        &device_name,
                        None,
                    )
                    .await
                    {
                        Ok(ActivationResult::Activated { token, .. }) => {
                            match license::verify_license_for_device(&token, &device_hash) {
                                Ok(LicenseStatus::Active(claims)) => {
                                    if let Err(e) = vault::write_file_atomic_private_sync(
                                        &license_key_path(),
                                        token.as_bytes(),
                                    ) {
                                        eprintln!("{}: Failed to save license: {}", "Error".red().bold(), e);
                                        std::process::exit(1);
                                    }
                                    let _ = vault::write_file_atomic_private_sync(
                                        &license_ref_path(),
                                        raw.as_bytes(),
                                    );
                                    println!(
                                        "{} Pro license activated for {}!",
                                        "✔".green().bold(),
                                        claims.sub.cyan()
                                    );
                                }
                                Ok(other) => {
                                    eprintln!("{}: Verified license is not active ({other:?}).", "Error".red().bold());
                                    std::process::exit(1);
                                }
                                Err(e) => {
                                    eprintln!("{}: {}", "Error".red().bold(), e);
                                    std::process::exit(1);
                                }
                            }
                        }
                        Ok(ActivationResult::SlotsFull {
                            active_devices,
                            max_devices,
                            swaps_remaining,
                            ..
                        }) => {
                            eprintln!(
                                "{}: Device limit reached ({}/{} slots used, {} swaps remaining this month). Use the desktop app Settings -> Pro License to swap a slot.",
                                "Error".red().bold(),
                                active_devices.len(),
                                max_devices,
                                swaps_remaining
                            );
                            std::process::exit(1);
                        }
                        Err(e) => {
                            eprintln!("{}: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    }
                }
            }

            LicenseAction::Deactivate => {
                if let Some(ref_key) = load_license_ref_file() {
                    let endpoint = license::resolved_activation_endpoint();
                    let device_hash = license::compute_local_device_hash();
                    if let Err(e) =
                        license::deactivate_license_online(&endpoint, &ref_key, &device_hash).await
                    {
                        eprintln!(
                            "{}: Online deactivation failed ({}). Local license was kept intact.",
                            "Error".red().bold(),
                            e
                        );
                        std::process::exit(1);
                    }
                }
                remove_license_files();
                println!("{} Device deactivated.", "✔".green().bold());
            }
        },

        Commands::Path { new_path, reset } => {
            let cfg_path = get_config_path();
            if reset {
                if cfg_path.exists() {
                    if let Err(e) = update_config_vault_path(&cfg_path, None) {
                        eprintln!("{}: Failed to update configuration: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                }
                println!("{} Reset runtime vault path to default.", "✔".green().bold());
                let (default_v, default_s) = resolve_vault_paths(None);
                println!("Active Vault: {}", default_v.display().to_string().cyan());
                println!("Active Salt : {}", default_s.display().to_string().cyan());
                return;
            }

            if let Some(np) = new_path {
                let abs = resolve_destination_path(&np);
                let salt_target = abs.with_extension("salt");
                if let Some(parent) = abs.parent() {
                    let _ = vault::ensure_private_dir_sync(parent);
                }

                if !abs.exists() && vault_path.exists() {
                    let _ = std::fs::copy(&vault_path, &abs);
                    if salt_path.exists() {
                        let _ = std::fs::copy(&salt_path, &salt_target);
                    }
                    println!("{} Migrated existing vault data to new location!", "✔".green().bold());
                }

                if let Err(e) = update_config_vault_path(&cfg_path, Some(&abs.to_string_lossy())) {
                    eprintln!("{}: Failed to save configuration: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
                println!("{} Runtime vault path updated to {}", "✔".green().bold(), abs.display().to_string().cyan());
                println!("  Salt file: {}", salt_target.display().to_string().cyan());
                println!("  Config saved to: {}", cfg_path.display());
            } else {
                let (cur_v, cur_s) = resolve_vault_paths(None);
                println!("\n{}", "=== NP RUNTIME VAULT LOCATION ===".bold().cyan());
                println!("Vault File: {}", cur_v.display().to_string().green());
                println!("Salt File : {}", cur_s.display().to_string().green());
                println!("Config    : {}", cfg_path.display());
                println!("\nℹ️  Status: Active. You can relocate anytime via '{}'.", "np path <custom_path>".cyan().bold());
            }
        }

        Commands::Sync => {
            let parent_dir = match vault_path.parent() {
                Some(p) => p.to_path_buf(),
                None => PathBuf::from("."),
            };
            if !parent_dir.join(".git").exists() {
                eprintln!("{}: Vault directory is not a Git repository.", "Error".red().bold());
                std::process::exit(1);
            }
            println!("{}", "Syncing vault with Git repository...".cyan());
            let pull = std::process::Command::new("git")
                .arg("-C")
                .arg(&parent_dir)
                .args(["pull", "--rebase", "origin", "main"])
                .output();
            if let Ok(p) = pull {
                if !p.status.success() {
                    eprintln!("{}: Git pull warning: {}", "Warning".yellow().bold(), String::from_utf8_lossy(&p.stderr).trim());
                }
            }
            let _ = std::process::Command::new("git")
                .arg("-C")
                .arg(&parent_dir)
                .args(["add", "-A"])
                .output();
            let _ = std::process::Command::new("git")
                .arg("-C")
                .arg(&parent_dir)
                .args(["commit", "-m", "sync: vault update"])
                .output();
            let push = std::process::Command::new("git")
                .arg("-C")
                .arg(&parent_dir)
                .args(["push", "origin", "main"])
                .output();
            match push {
                Ok(out) if out.status.success() => {
                    println!("{} Vault synced successfully with remote Git repository!", "✔".green().bold());
                }
                Ok(out) => {
                    eprintln!("{}: Git push failed: {}", "Error".red().bold(), String::from_utf8_lossy(&out.stderr).trim());
                    std::process::exit(1);
                }
                Err(e) => {
                    eprintln!("{}: Failed to run git: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            }
        }

        Commands::List { query, section } => {
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let payload = loaded.payload;

            let q = query.as_deref().unwrap_or("").to_lowercase();
            let sec_filter = section.as_deref().unwrap_or("").to_lowercase();

            let mut matched: Vec<(&String, &VaultEntry)> = payload
                .vault
                .iter()
                .filter(|(id, entry)| {
                    let disp = entry.display_name(id);
                    let matches_q = q.is_empty()
                        || id.to_lowercase().contains(&q)
                        || disp.to_lowercase().contains(&q)
                        || entry.email.to_lowercase().contains(&q)
                        || entry.username.to_lowercase().contains(&q)
                        || entry.section.to_lowercase().contains(&q)
                        || entry
                            .icon
                            .as_deref()
                            .map(|ic| ic.to_lowercase().contains(&q))
                            .unwrap_or(false);
                    let matches_sec =
                        sec_filter.is_empty() || entry.section.to_lowercase() == sec_filter;
                    matches_q && matches_sec
                })
                .collect();

            matched.sort_by(|a, b| {
                a.1.section
                    .cmp(&b.1.section)
                    .then_with(|| b.1.starred.cmp(&a.1.starred))
                    .then_with(|| vault::compare_login_entries(a.0, a.1, b.0, b.1))
            });

            if matched.is_empty() {
                println!("{}", "No accounts matched your query.".yellow());
                return;
            }

            println!(
                "\n{} (Found {} accounts in {})\n",
                "VAULT ACCOUNTS".bold().underline(),
                matched.len().to_string().cyan(),
                vault_path.display()
            );

            let mut current_section = String::new();
            for (id, entry) in matched {
                let disp = entry.display_name(id);
                let sec = if entry.section.is_empty() {
                    "Uncategorized".to_string()
                } else {
                    entry.section.clone()
                };

                if sec != current_section {
                    current_section = sec;
                    println!("\n📁 {}", current_section.bold().magenta());
                }

                let star = if entry.starred { "⭐ " } else { "   " };
                let email_str = if !entry.email.is_empty() {
                    entry.email.as_str().normal()
                } else if !entry.username.is_empty() {
                    entry.username.as_str().normal()
                } else {
                    "-".dimmed()
                };
                let id_hint = if id.as_str() != disp {
                    format!(" {}", format!("{{{id}}}").dimmed())
                } else {
                    String::new()
                };

                println!(
                    "  {}[{}] {}  ({}){}",
                    star,
                    disp.bold().cyan(),
                    email_str,
                    if entry.password.is_empty() {
                        "no password".dimmed()
                    } else {
                        "••••••••".dimmed()
                    },
                    id_hint
                );
            }
            println!();

            if !payload.backups.is_empty() {
                let total_backup_codes: usize = payload.backups.values().map(|c| c.len()).sum();
                println!(
                    "🛡️  {} ({} services, {} recovery codes stored) -> Run {} to view or copy\n",
                    "2FA BACKUP CODES".bold().underline().cyan(),
                    payload.backups.len().to_string().green().bold(),
                    total_backup_codes.to_string().yellow().bold(),
                    "np codes".green().bold()
                );
            }
        }

        Commands::Sections => {
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let payload = loaded.payload;

            let mut sec_counts: HashMap<String, usize> = HashMap::new();
            for cat in payload.all_categories() {
                sec_counts.entry(cat).or_insert(0);
            }
            for entry in payload.vault.values() {
                let s = if entry.section.trim().is_empty() {
                    "Uncategorized".to_string()
                } else {
                    entry.section.trim().to_string()
                };
                *sec_counts.entry(s).or_default() += 1;
            }

            let mut sorted: Vec<(String, usize)> = sec_counts.into_iter().collect();
            sorted.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

            println!(
                "\n{} ({} total categories)\n",
                "VAULT CATEGORIES".bold().underline(),
                sorted.len().to_string().cyan()
            );

            for (sec, count) in &sorted {
                println!(
                    "  📁 {:<20} {}",
                    sec.bold().magenta(),
                    format!("({} accounts)", count).cyan()
                );
            }
            println!();
        }

        Commands::Get { service, show, email, totp, codes } => {
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let payload = loaded.payload;

            let service_str = service.join(" ");
            let (id, entry) = match find_vault_account(&payload.vault, &service_str) {
                Some(pair) => pair,
                None => {
                    eprintln!("{}: Account '{}' not found.", "Error".red().bold(), service_str);
                    std::process::exit(1);
                }
            };
            let display_name = entry.display_name(id);

            println!("\n{}", format!("=== {} ===", display_name).bold().cyan());
            if id.as_str() != display_name {
                println!("{}: {}", "ID".dimmed(), id.dimmed());
            }
            if !entry.section.is_empty() {
                println!("{}: {}", "Section".dimmed(), entry.section);
            }
            if !entry.email.is_empty() {
                println!("{}: {}", "Email".bold(), entry.email.green());
            }
            if !entry.username.is_empty() {
                println!("{}: {}", "Username".bold(), entry.username.green());
            }

            let live_totp = if !entry.totp_secret.is_empty() {
                generate_totp_code(&entry.totp_secret)
            } else {
                None
            };

            if let Some((ref code, ttl)) = live_totp {
                println!("{}: {} (valid for {}s)", "🔑 Live 2FA Code".bold().green(), code.bold(), ttl);
                if show {
                    println!("{}: {}", "🔑 2FA / TOTP Secret".bold().yellow(), entry.totp_secret);
                }
            } else if !entry.totp_secret.is_empty() {
                if show {
                    println!("{}: {}", "🔑 2FA / TOTP Secret".bold().yellow(), entry.totp_secret);
                } else {
                    println!(
                        "{}: {}",
                        "🔑 2FA / TOTP Secret".bold().yellow(),
                        "•••••••• (invalid secret; use --show)".dimmed()
                    );
                }
            }

            let entry_backup_codes = payload.get_backup_codes_for(id);
            if !entry_backup_codes.is_empty() {
                if codes || show {
                    println!(
                        "{}: {}",
                        "🛡️ 2FA Backup Codes".bold().magenta(),
                        entry_backup_codes.join(", ")
                    );
                } else {
                    println!(
                        "{}: {} stored {}",
                        "🛡️ 2FA Backup Codes".bold().magenta(),
                        entry_backup_codes.len(),
                        "(use --codes to view/copy)".dimmed()
                    );
                }
            }
            if !entry.phone.is_empty() {
                println!("{}: {}", "Phone".dimmed(), entry.phone);
            }
            if !entry.notes.is_empty() {
                println!("{}: {}", "Notes".dimmed(), entry.notes);
            }
            for cf in &entry.custom_fields {
                println!("{}: {}", cf.key.dimmed(), cf.value);
            }
            if !entry.last_modified.is_empty() {
                println!("{}: {}", "Last Modified".dimmed(), entry.last_modified);
            }

            if show {
                println!("{}: {}", "Password".bold().yellow(), entry.password.bold());
            } else if email {
                let target = if !entry.email.is_empty() {
                    entry.email.as_str()
                } else {
                    entry.username.as_str()
                };
                copy_to_clipboard_with_timeout(target, &format!("{} (email)", display_name), 20);
            } else if totp {
                if let Some((ref code, _)) = live_totp {
                    copy_to_clipboard_with_timeout(code, &format!("{} (2FA code)", display_name), 20);
                } else {
                    eprintln!("{}", "No valid 2FA secret configured for this account.".red());
                    std::process::exit(1);
                }
            } else if codes {
                if let Some(first_code) = entry_backup_codes.first() {
                    copy_to_clipboard_with_timeout(
                        first_code,
                        &format!("{} (Backup Code #1)", display_name),
                        20,
                    );
                } else {
                    eprintln!("{}", "No 2FA backup codes found for this account.".red());
                    std::process::exit(1);
                }
            } else {
                copy_to_clipboard_with_timeout(&entry.password, display_name, 20);
            }
            println!();
        }

        Commands::Totp { service } => {
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let payload = loaded.payload;

            let service_str = service.join(" ");
            let (id, entry) = match find_vault_account(&payload.vault, &service_str) {
                Some(pair) => pair,
                None => {
                    eprintln!("{}: Account '{}' not found.", "Error".red().bold(), service_str);
                    std::process::exit(1);
                }
            };
            let display_name = entry.display_name(id);

            if entry.totp_secret.is_empty() {
                eprintln!("{}: No 2FA secret configured for '{}'.", "Error".red().bold(), display_name);
                std::process::exit(1);
            }

            if let Some((code, ttl)) = generate_totp_code(&entry.totp_secret) {
                println!("\n🔑 Live 2FA for {}: {} (valid for {}s)", display_name.bold().cyan(), code.bold().green(), ttl);
                copy_to_clipboard_with_timeout(&code, &format!("{} (2FA)", display_name), 20);
            } else {
                eprintln!("{}: Failed to generate 2FA code from secret.", "Error".red().bold());
                std::process::exit(1);
            }
            println!();
        }

        Commands::Codes { service, copy, add, rm } => {
            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let service_input = if service.is_empty() { None } else { Some(service.join(" ")) };

            if add {
                let svc = match service_input {
                    Some(s) => s,
                    None => prompt_line("Service name for backup codes: "),
                };
                if svc.trim().is_empty() {
                    eprintln!("{}: Service name cannot be empty.", "Error".red().bold());
                    std::process::exit(1);
                }
                println!("{}", "Enter backup codes (comma-separated, space-separated, or file path):".cyan());
                let input = prompt_line("Codes: ");
                let raw_str = if let Ok(content) = std::fs::read_to_string(Path::new(input.trim())) {
                    println!("{} Loaded backup codes from '{}'", "✔".green().bold(), input.trim().cyan());
                    content
                } else {
                    input
                };

                let tokens: Vec<String> = raw_str
                    .split([',', '\n', '\r', '\t', ' '])
                    .map(|s| s.trim_matches(|ch: char| !ch.is_alphanumeric() && ch != '-').to_string())
                    .filter(|s| !s.is_empty())
                    .collect();

                let mut new_codes: Vec<String> = Vec::new();
                let mut i = 0;
                while i < tokens.len() {
                    let tok = &tokens[i];
                    if tok.chars().all(|c| c.is_ascii_digit()) && tok.len() <= 2 {
                        i += 1;
                        continue;
                    }
                    if tok.len() == 4 && tok.chars().all(|c| c.is_ascii_digit()) && i + 1 < tokens.len() && tokens[i+1].len() == 4 && tokens[i+1].chars().all(|c| c.is_ascii_digit()) {
                        let combined = format!("{}{}", tok, tokens[i+1]);
                        if !new_codes.contains(&combined) {
                            new_codes.push(combined);
                        }
                        i += 2;
                        continue;
                    }
                    if tok.is_ascii()
                        && tok.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                        && tok.chars().any(|c| c.is_ascii_digit())
                        && tok.len() >= 6
                        && tok.len() <= 24
                        && !tok.contains('@')
                        && !tok.contains("http")
                        && !tok.contains("g.co")
                    {
                        let is_date = tok.len() == 8 && (tok.ends_with("2026") || tok.starts_with("2026"));
                        if !is_date && !new_codes.contains(tok) {
                            new_codes.push(tok.clone());
                        }
                    }
                    i += 1;
                }

                if new_codes.is_empty() {
                    eprintln!("{}: No valid codes found.", "Error".red().bold());
                    std::process::exit(1);
                }
                let count = new_codes.len();
                loaded.payload.backups.insert(svc.clone(), new_codes);
                if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                    eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                    std::process::exit(1);
                }
                println!("{} Saved {} backup codes for '{}'!", "✔".green().bold(), count.to_string().cyan(), svc.bold());
                return;
            }

            if rm {
                let svc = match service_input {
                    Some(s) => s,
                    None => prompt_line("Service name to remove backup codes from: "),
                };
                if loaded.payload.backups.remove(&svc).is_some() {
                    if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                        eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                        std::process::exit(1);
                    }
                    println!("{} Removed backup codes for '{}'.", "✔".green().bold(), svc.bold());
                } else {
                    eprintln!("{}: No backup codes found for '{}'.", "Error".red().bold(), svc);
                    std::process::exit(1);
                }
                return;
            }

            let payload = &loaded.payload;
            let all_groups = payload.all_backup_code_groups();

            if let Some(svc) = service_input {
                let norm = normalize_service_name(&svc);
                let exact = all_groups.iter().find(|(k, _, matched)| {
                    k.eq_ignore_ascii_case(&svc)
                        || normalize_service_name(k) == norm
                        || matched
                            .as_deref()
                            .map(|m| m.eq_ignore_ascii_case(&svc) || normalize_service_name(m) == norm)
                            .unwrap_or(false)
                });
                let (name, codes) = match exact {
                    Some((k, c, _)) => (k, c),
                    None => {
                        let matches: Vec<(&String, &Vec<String>)> = all_groups
                            .iter()
                            .filter(|(k, _, _)| {
                                let k_norm = normalize_service_name(k);
                                k.to_lowercase().contains(&svc.to_lowercase()) || k_norm.contains(&norm)
                            })
                            .map(|(k, c, _)| (k, c))
                            .collect();

                        if matches.is_empty() {
                            eprintln!("{}: No backup codes found for '{}'.", "Error".red().bold(), svc);
                            std::process::exit(1);
                        } else if matches.len() == 1 {
                            matches[0]
                        } else {
                            println!("\n{}", format!("Multiple backup code sets found for '{}':", svc).yellow().bold());
                            for (i, (m_name, m_codes)) in matches.iter().enumerate() {
                                println!("  [{}] {} ({} codes)", i + 1, m_name.cyan().bold(), m_codes.len());
                            }
                            let choice = prompt_line(&format!("\nSelect set [1-{}] (default: 1): ", matches.len()));
                            let sel_idx = choice.parse::<usize>().unwrap_or(1);
                            let sel_idx = if sel_idx > 0 && sel_idx <= matches.len() { sel_idx - 1 } else { 0 };
                            matches[sel_idx]
                        }
                    }
                };

                println!("\n{} ({} recovery codes stored)", format!("🛡️  2FA BACKUP CODES FOR '{}'", name).bold().underline().cyan(), codes.len());
                for (i, code) in codes.iter().enumerate() {
                    println!("  {:2}. {}", (i + 1).to_string().dimmed(), code.bold());
                }
                println!();

                if copy {
                    if let Some(first_code) = codes.first() {
                        copy_to_clipboard_with_timeout(first_code, &format!("{} (Backup Code #1)", name), 20);
                    }
                }
                return;
            }

            if all_groups.is_empty() {
                println!("{}", "No backup codes currently stored in the vault.".yellow());
                println!("Run {} to add backup codes.", "np codes <service> --add".cyan());
                return;
            }

            let total_codes: usize = all_groups.iter().map(|(_, c, _)| c.len()).sum();

            println!(
                "\n{} (Found {} services with {} total codes in {})\n",
                "🛡️  2FA BACKUP RECOVERY CODES".bold().underline(),
                all_groups.len().to_string().cyan(),
                total_codes.to_string().green().bold(),
                vault_path.display()
            );

            for (name, codes, matched) in &all_groups {
                let acc_key = matched.as_deref().unwrap_or(name.as_str());
                let display_label = matched
                    .as_deref()
                    .map(|id| payload.login_display_name(id))
                    .unwrap_or(name.as_str());
                let linked_account = if let Some(acc) = payload.vault.get(acc_key) {
                    if !acc.email.is_empty() {
                        format!(" [{}]", acc.email.dimmed())
                    } else {
                        "".to_string()
                    }
                } else {
                    "".to_string()
                };

                println!(
                    "  🔑 {:<30} {}{}",
                    display_label.bold().cyan(),
                    format!("({} codes)", codes.len()).yellow(),
                    linked_account
                );
            }

            println!("\n💡 Tip: Run {} to view codes or {} to copy #1.", "np codes <service>".green(), "np codes <service> --copy".green());
            println!("💡 Tip: Run {} to add new emergency codes.\n", "np codes <service> --add".green());
        }

        Commands::Add { service } => {
            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let payload = &mut loaded.payload;

            let service_input = if service.is_empty() { None } else { Some(service.join(" ")) };
            let name = match service_input {
                Some(s) if !s.is_empty() => s,
                _ => {
                    let n = prompt_line("Service Name: ");
                    if n.is_empty() {
                        eprintln!("{}", "Service name cannot be empty.".red());
                        std::process::exit(1);
                    }
                    n
                }
            };

            let email = prompt_line("Email [optional]: ");
            let username = prompt_line("Username [optional]: ");
            let pass_input = prompt_password("Password (press [Enter] to auto-generate): ");
            let password = if pass_input.is_empty() {
                let generated = generate_random_password(20);
                println!("Auto-generated password: {}", generated.bold().green());
                generated
            } else {
                pass_input
            };

            let mut sec_counts: HashMap<String, usize> = HashMap::new();
            for cat in payload.all_categories() {
                sec_counts.entry(cat).or_insert(0);
            }
            for entry in payload.vault.values() {
                let s = if entry.section.trim().is_empty() {
                    "Uncategorized".to_string()
                } else {
                    entry.section.trim().to_string()
                };
                *sec_counts.entry(s).or_default() += 1;
            }
            let mut sorted_secs: Vec<(String, usize)> = sec_counts.into_iter().collect();
            sorted_secs.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));

            println!("\n{}", "Available Sections:".bold().magenta());
            for (i, (s_name, count)) in sorted_secs.iter().enumerate() {
                print!("  [{}] {} ({})", i + 1, s_name.cyan(), count);
                if (i + 1) % 3 == 0 || i + 1 == sorted_secs.len() {
                    println!();
                } else {
                    print!("   ");
                }
            }
            let sec_choice = prompt_line(&format!(
                "Select section [1-{}] or type new name (Enter = Uncategorized): ",
                sorted_secs.len()
            ));
            let section = if sec_choice.is_empty() || sec_choice.eq_ignore_ascii_case("uncategorized") {
                String::new()
            } else if let Ok(num) = sec_choice.parse::<usize>() {
                if num > 0 && num <= sorted_secs.len() {
                    let chosen = sorted_secs[num - 1].0.clone();
                    if chosen.eq_ignore_ascii_case("uncategorized") {
                        String::new()
                    } else {
                        chosen
                    }
                } else {
                    sec_choice
                }
            } else {
                sec_choice
            };
            if !section.is_empty() {
                payload.add_category(&section);
            }
            let totp_secret = prompt_password("2FA / TOTP Secret [optional]: ");
            let phone = prompt_line("Phone [optional]: ");
            let notes = prompt_line("Notes [optional]: ");
            let star_ans = prompt_line("Star / Favorite? (y/N): ");
            let starred = star_ans.eq_ignore_ascii_case("y") || star_ans.eq_ignore_ascii_case("yes");

            let now = audit::Utc::now().to_rfc3339();

            let entry = VaultEntry {
                name: name.clone(),
                email,
                username,
                password,
                phone,
                notes,
                section,
                color: "".to_string(),
                custom_fields: Vec::new(),
                totp_secret,
                backup_codes: Vec::new(),
                starred,
                icon: None,
                last_modified: now,
            };

            let inserted_id = payload.insert_login(&name, entry);
            if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                std::process::exit(1);
            }

            if inserted_id != name {
                println!(
                    "{} Account '{}' added successfully! (ID: {})",
                    "✔".green().bold(),
                    name.cyan(),
                    inserted_id.dimmed()
                );
            } else {
                println!(
                    "{} Account '{}' added successfully!",
                    "✔".green().bold(),
                    name.cyan()
                );
            }
        }

        Commands::Edit { service } => {
            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let service_query = if service.is_empty() {
                prompt_line("Service name to edit: ")
            } else {
                service.join(" ")
            };

            let target_id = match find_vault_account(&loaded.payload.vault, &service_query) {
                Some((k, _)) => k.clone(),
                None => {
                    eprintln!("{}: Account '{}' not found.", "Error".red().bold(), service_query);
                    std::process::exit(1);
                }
            };

            let mut added_category = None;
            let final_display_name: String;
            {
                let entry = loaded.payload.vault.get_mut(&target_id).unwrap();
                let current_display = entry.display_name(&target_id).to_string();

                println!("Editing '{}' (press [Enter] to keep current value):", current_display.cyan().bold());
                let new_name = prompt_line(&format!("Name [{}]: ", current_display));
                if !new_name.is_empty() {
                    entry.name = new_name;
                }
                final_display_name = entry.display_name(&target_id).to_string();

                let new_email = prompt_line(&format!("Email [{}]: ", entry.email));
                if !new_email.is_empty() {
                    entry.email = new_email;
                }

                let new_username = prompt_line(&format!("Username [{}]: ", entry.username));
                if !new_username.is_empty() {
                    entry.username = new_username;
                }

                let new_pass = prompt_password("Password [leave blank to keep]: ");
                if !new_pass.is_empty() {
                    entry.password = new_pass;
                }

                let new_sec = prompt_line(&format!("Section [{}]: ", entry.section));
                if !new_sec.is_empty() {
                    entry.section = new_sec.clone();
                    added_category = Some(new_sec);
                }

                let new_totp = prompt_password("2FA / TOTP Secret [leave blank to keep]: ");
                if !new_totp.is_empty() {
                    entry.totp_secret = new_totp;
                }

                let new_notes = prompt_line(&format!("Notes [{}]: ", entry.notes));
                if !new_notes.is_empty() {
                    entry.notes = new_notes;
                }

                entry.last_modified = audit::Utc::now().to_rfc3339();
            }
            if let Some(cat) = added_category {
                loaded.payload.add_category(&cat);
            }

            if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                std::process::exit(1);
            }

            println!("{} Account '{}' updated!", "✔".green().bold(), final_display_name.cyan());
        }

        Commands::Rm { service, force } => {
            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let service_query = service.join(" ");
            let (target_id, display_label) = match find_vault_account(&loaded.payload.vault, &service_query) {
                Some((k, _)) => (k.clone(), format_cli_account_label(&loaded.payload, k)),
                None => {
                    eprintln!("{}: Account '{}' not found.", "Error".red().bold(), service_query);
                    std::process::exit(1);
                }
            };

            if !force {
                let confirm = prompt_line(&format!(
                    "Are you sure you want to delete '{}'? (y/N): ",
                    display_label.red().bold()
                ));
                if !confirm.eq_ignore_ascii_case("y") && !confirm.eq_ignore_ascii_case("yes") {
                    println!("Aborted.");
                    return;
                }
            }

            loaded.payload.vault.remove(&target_id);
            if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                std::process::exit(1);
            }

            println!("{} Account '{}' deleted.", "✔".green().bold(), display_label.cyan());
        }

        Commands::Backup { destination } => {
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let default_dir = vault_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.join("ENCRYPTED-BACKUPS"))
                .unwrap_or_else(|| PathBuf::from("ENCRYPTED-BACKUPS"));
            let target_dir = match destination {
                Some(p) => resolve_destination_path(&p),
                None => default_dir,
            };
            let _ = vault::ensure_private_dir_sync(&target_dir);

            let date_str = format_backup_timestamp(audit::Utc::now());

            let enc_name = format!("VaultBackup_ENC_{}.vault", date_str);
            let enc_file = target_dir.join(&enc_name);

            let raw_json_bytes = serde_json::to_vec(&loaded.payload).unwrap_or_default();
            let enc_bytes = match crypto::encrypt_vault_v3_with_key(
                &raw_json_bytes,
                loaded.key.as_ref(),
                loaded.salt,
                loaded.params,
            ) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("{}: Failed to encrypt vault: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let salt_hex = hex::encode(loaded.salt);
            if let Err(e) = create_vault_archive(&enc_file, &salt_hex, &enc_bytes) {
                eprintln!("{}: Failed to write encrypted backup: {}", "Error".red().bold(), e);
                std::process::exit(1);
            }

            println!("\n{} Encrypted backup created successfully!", "✔".green().bold());
            println!("📂 Folder: {}", target_dir.display().to_string().cyan().bold());
            println!("   🔒 Encrypted Vault : {}\n", enc_file.display().to_string().green());
        }

        Commands::Import { file } => {
            let abs_file = resolve_destination_path(&file);
            if !abs_file.exists() {
                eprintln!("{}: File '{}' not found.", "Error".red().bold(), abs_file.display());
                std::process::exit(1);
            }

            let file_bytes = match std::fs::read(&abs_file) {
                Ok(b) => b,
                Err(e) => {
                    eprintln!("{}: Failed to read file: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let mut imported_payload: Option<VaultPayload> = None;

            if file_bytes.len() >= 4 && &file_bytes[..4] == b"PK\x03\x04" {
                match read_vault_archive(&abs_file) {
                    Ok((salt_hex, enc_bytes)) => {
                        println!("Detected encrypted .vault archive: {}", abs_file.file_name().unwrap_or_default().to_string_lossy().cyan());
                        let mut pass = prompt_password("Enter Master Password for this backup: ");
                        let dec_res = if crypto::is_v3_vault(&enc_bytes) {
                            crypto::decrypt_vault_v3(&enc_bytes, pass.as_bytes()).map(|(p, _, _, _)| p)
                        } else if let Ok(salt_bytes) = hex::decode(&salt_hex) {
                            crypto::decrypt_vault_dual_kdf(pass.as_bytes(), &salt_bytes, &enc_bytes)
                                .map(|(p, _, _)| p)
                        } else {
                            pass.zeroize();
                            eprintln!("{}: Invalid salt in backup archive.", "Error".red().bold());
                            std::process::exit(1);
                        };
                        match dec_res {
                            Ok(plain) => {
                                pass.zeroize();
                                if let Ok(p) = serde_json::from_slice::<VaultPayload>(&plain) {
                                    imported_payload = Some(p);
                                } else {
                                    eprintln!("{}: Failed to parse decrypted payload as JSON.", "Error".red().bold());
                                    std::process::exit(1);
                                }
                            }
                            Err(_) => {
                                pass.zeroize();
                                eprintln!("{}: Incorrect master password for backup file.", "Error".red().bold());
                                std::process::exit(1);
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("{}: Failed to read zip archive: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                }
            } else if crypto::is_v3_vault(&file_bytes) {
                println!("Detected V3 self-contained vault: {}", abs_file.file_name().unwrap_or_default().to_string_lossy().cyan());
                let mut pass = prompt_password("Enter Master Password for this backup: ");
                match crypto::decrypt_vault_v3(&file_bytes, pass.as_bytes()) {
                    Ok((plain, _, _, _)) => {
                        pass.zeroize();
                        if let Ok(p) = serde_json::from_slice::<VaultPayload>(&plain) {
                            imported_payload = Some(p);
                        } else {
                            eprintln!("{}: Failed to parse decrypted payload as JSON.", "Error".red().bold());
                            std::process::exit(1);
                        }
                    }
                    Err(_) => {
                        pass.zeroize();
                        eprintln!("{}: Incorrect master password for backup file.", "Error".red().bold());
                        std::process::exit(1);
                    }
                }
            } else if file_bytes.len() >= 20 && &file_bytes[..4] == b"MVE1" {
                let salt = &file_bytes[4..20];
                let enc_bytes = &file_bytes[20..];
                println!("Detected encrypted standalone backup: {}", abs_file.file_name().unwrap_or_default().to_string_lossy().cyan());
                let mut pass = prompt_password("Enter Master Password for this backup: ");
                match crypto::decrypt_vault_dual_kdf(pass.as_bytes(), salt, enc_bytes) {
                    Ok((plain, _, _)) => {
                        pass.zeroize();
                        if let Ok(p) = serde_json::from_slice::<VaultPayload>(&plain) {
                            imported_payload = Some(p);
                        } else {
                            eprintln!("{}: Failed to parse decrypted payload as JSON.", "Error".red().bold());
                            std::process::exit(1);
                        }
                    }
                    Err(_) => {
                        pass.zeroize();
                        eprintln!("{}: Incorrect master password for backup file.", "Error".red().bold());
                        std::process::exit(1);
                    }
                }
            } else if abs_file.extension().and_then(|x| x.to_str()) == Some("enc") && abs_file.with_extension("salt").exists() {
                println!("Detected raw .enc with companion .salt: {}", abs_file.file_name().unwrap_or_default().to_string_lossy().cyan());
                let salt_hex = std::fs::read_to_string(abs_file.with_extension("salt")).unwrap_or_default();
                if let Ok(salt_bytes) = hex::decode(salt_hex.trim()) {
                    let mut pass = prompt_password("Enter Master Password for this backup: ");
                    match crypto::decrypt_vault_dual_kdf(pass.as_bytes(), &salt_bytes, &file_bytes) {
                        Ok((plain, _, _)) => {
                            pass.zeroize();
                            if let Ok(p) = serde_json::from_slice::<VaultPayload>(&plain) {
                                imported_payload = Some(p);
                            }
                        }
                        Err(_) => {
                            pass.zeroize();
                            eprintln!("{}: Incorrect master password for backup file.", "Error".red().bold());
                            std::process::exit(1);
                        }
                    }
                }
            } else if let Ok(content) = std::str::from_utf8(&file_bytes) {
                if content.trim_start().starts_with('{') {
                    if let Ok(raw_json) = serde_json::from_str::<serde_json::Value>(content) {
                        let mut p = VaultPayload::default();
                        if let Some(vault_obj) = raw_json.get("vault").and_then(|v| v.as_object()) {
                            for (k, v) in vault_obj {
                                if let Ok(entry) = serde_json::from_value::<VaultEntry>(v.clone()) {
                                    p.vault.insert(k.clone(), entry);
                                }
                            }
                        } else if let Some(vault_obj) = raw_json.as_object() {
                            for (k, v) in vault_obj {
                                if let Ok(entry) = serde_json::from_value::<VaultEntry>(v.clone()) {
                                    p.vault.insert(k.clone(), entry);
                                }
                            }
                        }
                        if let Some(backups_obj) = raw_json.get("backups").and_then(|b| b.as_object()) {
                            for (k, v) in backups_obj {
                                if let Ok(codes) = serde_json::from_value::<Vec<String>>(v.clone()) {
                                    p.backups.insert(k.clone(), codes);
                                }
                            }
                        }
                        imported_payload = Some(p);
                    }
                } else if let Ok(entries) = csv_import::parse_logins_csv(content) {
                    let mut p = VaultPayload::default();
                    csv_import::merge_csv_logins(&mut p, entries, true);
                    imported_payload = Some(p);
                }
            }

            let Some(mut new_data) = imported_payload else {
                eprintln!("{}: Unsupported or unrecognizable file format for '{}'.", "Error".red().bold(), abs_file.display());
                std::process::exit(1);
            };

            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let mut count = 0;
            for (k, v) in new_data.vault.drain() {
                if !v.section.trim().is_empty() {
                    loaded.payload.add_category(&v.section);
                }
                loaded.payload.vault.insert(k, v);
                count += 1;
            }
            for (k, v) in new_data.backups.drain() {
                loaded.payload.backups.insert(k, v);
            }

            if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                eprintln!("{}: {}", "Failed to save imported vault".red().bold(), e);
                std::process::exit(1);
            }

            println!(
                "{} Successfully imported and merged {} accounts into your vault!",
                "✔".green().bold(),
                count.to_string().cyan()
            );
        }

        Commands::Export { md, txt, csv, json, vault } => {
            if md.is_none() && txt.is_none() && csv.is_none() && json.is_none() && vault.is_none() {
                eprintln!(
                    "{}",
                    "Please specify at least one export format: --vault, --json, --txt, --csv, or --md".yellow()
                );
                std::process::exit(1);
            }

            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };
            let payload = &loaded.payload;

            if let Some(p) = vault {
                let abs = resolve_destination_path(&p);
                if let Some(parent) = abs.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                let raw_json_bytes = serde_json::to_vec(payload).unwrap_or_default();
                let enc_bytes = match crypto::encrypt_vault_v3_with_key(
                    &raw_json_bytes,
                    loaded.key.as_ref(),
                    loaded.salt,
                    loaded.params,
                ) {
                    Ok(b) => b,
                    Err(e) => {
                        eprintln!("{}: Failed to encrypt vault: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                };
                let salt_hex = hex::encode(loaded.salt);

                if abs.extension().and_then(|x| x.to_str()) == Some("enc") {
                    if let Err(e) = vault::write_file_atomic_private_sync(&abs, &enc_bytes) {
                        eprintln!("{}: Failed to write {}: {}", "Error".red().bold(), abs.display(), e);
                        std::process::exit(1);
                    }
                } else if let Err(e) = create_vault_archive(&abs, &salt_hex, &enc_bytes) {
                    eprintln!("{}: Failed to write {}: {}", "Error".red().bold(), abs.display(), e);
                    std::process::exit(1);
                }
                println!("{} Exported Encrypted Vault to {}", "✔".green().bold(), abs.display().to_string().cyan());
            }

            if let Some(p) = json {
                let abs = resolve_destination_path(&p);
                let out = Zeroizing::new(serde_json::to_string_pretty(payload).unwrap_or_default());
                if let Err(e) = vault::write_file_atomic_private_sync(&abs, out.as_bytes()) {
                    eprintln!("{}: Failed to write {}: {}", "Error".red().bold(), abs.display(), e);
                    std::process::exit(1);
                }
                println!("{} Exported JSON to {}", "✔".green().bold(), abs.display().to_string().cyan());
            }

            if let Some(p) = txt {
                let abs = resolve_destination_path(&p);
                let out = Zeroizing::new(format_txt_vault(payload));
                if let Err(e) = vault::write_file_atomic_private_sync(&abs, out.as_bytes()) {
                    eprintln!("{}: Failed to write {}: {}", "Error".red().bold(), abs.display(), e);
                    std::process::exit(1);
                }
                println!("{} Exported TXT to {}", "✔".green().bold(), abs.display().to_string().cyan());
            }

            if let Some(p) = md {
                let abs = resolve_destination_path(&p);
                let out = Zeroizing::new(format_md_vault(payload));
                if let Err(e) = vault::write_file_atomic_private_sync(&abs, out.as_bytes()) {
                    eprintln!("{}: Failed to write {}: {}", "Error".red().bold(), abs.display(), e);
                    std::process::exit(1);
                }
                println!("{} Exported Markdown to {}", "✔".green().bold(), abs.display().to_string().cyan());
            }

            if let Some(p) = csv {
                let abs = resolve_destination_path(&p);
                let out = Zeroizing::new(format_csv_vault(payload));
                if let Err(e) = vault::write_file_atomic_private_sync(&abs, out.as_bytes()) {
                    eprintln!("{}: Failed to write {}: {}", "Error".red().bold(), abs.display(), e);
                    std::process::exit(1);
                }
                println!("{} Exported CSV to {}", "✔".green().bold(), abs.display().to_string().cyan());
            }
        }

        Commands::Audit { hibp } => {
            if hibp {
                require_pro_feature(ProFeature::HibpScanner, "HIBP breach scanning");
            }
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let report = audit::audit_vault(&loaded.payload, audit::Utc::now());
            let score_str = format!("{}/100", report.score);
            let colored_score = if report.score >= 80 {
                score_str.green().bold()
            } else if report.score >= 50 {
                score_str.yellow().bold()
            } else {
                score_str.red().bold()
            };

            println!("\n{}", "=== VAULT SECURITY AUDIT ===".bold().cyan());
            println!("Total Entries : {}", report.total_entries.to_string().bold());
            println!("Security Score: {colored_score}");

            println!(
                "\n{} ({})",
                "Weak Passwords".bold().yellow(),
                report.weak_entries.len()
            );
            if report.weak_entries.is_empty() {
                println!("  {} None", "✔".green());
            } else {
                for w in &report.weak_entries {
                    let label = format_cli_account_label(&loaded.payload, &w.platform);
                    println!(
                        "  - {} ({}, {:.1} bits)",
                        label.cyan(),
                        w.tier,
                        w.entropy_bits
                    );
                }
            }

            println!(
                "\n{} ({} groups)",
                "Reused Passwords".bold().yellow(),
                report.reused_groups.len()
            );
            if report.reused_groups.is_empty() {
                println!("  {} None", "✔".green());
            } else {
                for (idx, group) in report.reused_groups.iter().enumerate() {
                    let labels: Vec<String> = group
                        .platforms
                        .iter()
                        .map(|id| format_cli_account_label(&loaded.payload, id))
                        .collect();
                    println!("  [{}] {}", idx + 1, labels.join(", ").cyan());
                }
            }

            println!(
                "\n{} (> {} days) ({})",
                "Stale Passwords".bold().yellow(),
                audit::STALE_PASSWORD_DAYS,
                report.stale_entries.len()
            );
            if report.stale_entries.is_empty() {
                println!("  {} None", "✔".green());
            } else {
                for s in &report.stale_entries {
                    let label = format_cli_account_label(&loaded.payload, &s.platform);
                    println!("  - {} ({} days old)", label.cyan(), s.age_days);
                }
            }

            println!(
                "\n{} ({})",
                "Missing 2FA / TOTP".bold().yellow(),
                report.missing_totp.len()
            );
            if report.missing_totp.is_empty() {
                println!("  {} None", "✔".green());
            } else {
                for platform in &report.missing_totp {
                    let label = format_cli_account_label(&loaded.payload, platform);
                    println!("  - {}", label.cyan());
                }
            }

            if hibp {
                println!(
                    "\n{}",
                    "Running HIBP k-anonymity breach check...".cyan()
                );
                match audit::check_vault_hibp(&loaded.payload).await {
                    Ok(breached) => {
                        println!(
                            "{} ({})",
                            "Breached Passwords (HIBP)".bold().red(),
                            breached.len()
                        );
                        if breached.is_empty() {
                            println!("  {} No breached passwords found.", "✔".green());
                        } else {
                            for b in &breached {
                                let label = format_cli_account_label(&loaded.payload, &b.platform);
                                println!(
                                    "  - {} (seen {} times in breaches)",
                                    label.red().bold(),
                                    b.breach_count
                                );
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("{}: {}", "HIBP check failed".red().bold(), e);
                        std::process::exit(1);
                    }
                }
            }
            println!();
        }

        Commands::SyncBackup {
            dir,
            all,
            section,
            totp,
            codes,
        } => {
            require_pro_feature(ProFeature::GranularBackups, "Granular encrypted backups");
            let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let target_dir = resolve_destination_path(&dir);
            let mut written: Vec<PathBuf> = Vec::new();

            if all || (section.is_none() && !totp && !codes) {
                match backup::export_all_granular_backups(
                    &target_dir,
                    &loaded.payload,
                    &loaded.key,
                    loaded.salt,
                    loaded.params,
                )
                .await
                {
                    Ok(paths) => written.extend(paths),
                    Err(e) => {
                        eprintln!("{}: {}", "Backup export failed".red().bold(), e);
                        std::process::exit(1);
                    }
                }
            } else {
                let mut scopes = Vec::new();
                if let Some(sec) = section {
                    scopes.push(BackupScope::Section(sec));
                }
                if totp {
                    scopes.push(BackupScope::TotpSecrets);
                }
                if codes {
                    scopes.push(BackupScope::BackupCodes);
                }
                for scope in scopes {
                    match backup::export_encrypted_backup(
                        &target_dir,
                        &loaded.payload,
                        scope,
                        &loaded.key,
                        loaded.salt,
                        loaded.params,
                    )
                    .await
                    {
                        Ok(p) => written.push(p),
                        Err(e) => {
                            eprintln!("{}: {}", "Backup export failed".red().bold(), e);
                            std::process::exit(1);
                        }
                    }
                }
            }

            println!(
                "\n{} Exported {} encrypted backup file(s) to {}:",
                "✔".green().bold(),
                written.len().to_string().cyan(),
                target_dir.display().to_string().bold()
            );
            for p in written {
                println!("  🔒 {}", p.display().to_string().green());
            }
            println!();
        }

        Commands::RestoreBackup { file, overwrite } => {
            let abs_file = resolve_destination_path(&file);
            if !abs_file.exists() {
                eprintln!(
                    "{}: Backup file '{}' not found.",
                    "Error".red().bold(),
                    abs_file.display()
                );
                std::process::exit(1);
            }

            let mut backup_pass = prompt_password("Backup Master Password: ");
            let envelope = match backup::restore_encrypted_backup(&abs_file, &backup_pass).await {
                Ok(env) => {
                    backup_pass.zeroize();
                    env
                }
                Err(e) => {
                    backup_pass.zeroize();
                    eprintln!("{}: Failed to decrypt backup: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let scope_label = envelope.scope.to_string();
            let created_at = envelope.created_at.clone();

            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let stats = backup::merge_backup_into_vault(&mut loaded.payload, envelope, overwrite);
            if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                eprintln!("{}: {}", "Failed to save restored vault".red().bold(), e);
                std::process::exit(1);
            }

            println!(
                "\n{} Restored backup ({}, created {})",
                "✔".green().bold(),
                scope_label.cyan(),
                created_at.dimmed()
            );
            println!(
                "  Entries      : +{} added, ~{} updated, {} skipped",
                stats.entries_added, stats.entries_updated, stats.entries_skipped
            );
            println!(
                "  TOTP Secrets : ~{} updated, {} skipped",
                stats.totp_updated, stats.totp_skipped
            );
            println!(
                "  Backup Codes : +{} added, ~{} updated, {} skipped",
                stats.backup_codes_added, stats.backup_codes_updated, stats.backup_codes_skipped
            );
            if stats.wallets_added + stats.wallets_updated + stats.wallets_skipped > 0 {
                println!(
                    "  Wallets      : +{} added, ~{} updated, {} skipped",
                    stats.wallets_added, stats.wallets_updated, stats.wallets_skipped
                );
            }
            println!();
        }

        Commands::Wallet { action } => match action {
            WalletAction::List => {
                let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{}: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                };
                if loaded.payload.wallets.is_empty() {
                    println!("{}", "No wallets stored in the vault.".yellow());
                    return;
                }
                println!(
                    "\n{} ({} total)\n",
                    "ENCRYPTED WALLETS".bold().underline(),
                    loaded.payload.wallets.len().to_string().cyan()
                );
                for w in &loaded.payload.wallets {
                    let wtype = if w.wallet_type.is_empty() {
                        "GENERIC"
                    } else {
                        w.wallet_type.as_str()
                    };
                    println!(
                        "  [{}] {} ({}) - {} field(s)",
                        w.id.dimmed(),
                        w.name.bold().cyan(),
                        wtype.magenta(),
                        w.fields.len()
                    );
                }
                println!();
            }

            WalletAction::Add {
                name,
                wallet_type,
                color,
            } => {
                require_pro_feature(ProFeature::Wallets, "Encrypted Wallets");
                let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{}: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                };
                let w_name = match name {
                    Some(n) if !n.trim().is_empty() => n.trim().to_string(),
                    _ => {
                        let n = prompt_line("Wallet Name: ");
                        if n.is_empty() {
                            eprintln!("{}: Wallet name cannot be empty.", "Error".red().bold());
                            std::process::exit(1);
                        }
                        n
                    }
                };
                let w_type = match wallet_type {
                    Some(t) if !t.trim().is_empty() => t.trim().to_string(),
                    _ => {
                        let t = prompt_line("Wallet Type [CRYPTO]: ");
                        if t.is_empty() {
                            "CRYPTO".to_string()
                        } else {
                            t
                        }
                    }
                };
                let w_color = color.unwrap_or_default();

                let mut fields = Vec::new();
                println!(
                    "{}",
                    "Add wallet fields (leave field name empty when done):".cyan()
                );
                loop {
                    let f_name = prompt_line("Field Name: ");
                    if f_name.is_empty() {
                        break;
                    }
                    let sec_ans = prompt_line("Mark as secret? (y/N): ");
                    let is_secret =
                        sec_ans.eq_ignore_ascii_case("y") || sec_ans.eq_ignore_ascii_case("yes");
                    let f_val = if is_secret {
                        prompt_password("Field Value (hidden): ")
                    } else {
                        prompt_line("Field Value: ")
                    };
                    let mut wf = WalletField::default();
                    wf.name = f_name;
                    wf.value = f_val;
                    wf.is_secret = is_secret;
                    fields.push(wf);
                }

                let mut wallet = Wallet::default();
                wallet.name = w_name.clone();
                wallet.wallet_type = w_type;
                wallet.color = w_color;
                wallet.fields = fields;

                let assigned_id = loaded.payload.add_wallet(wallet);
                if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                    eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                    std::process::exit(1);
                }
                println!(
                    "{} Wallet '{}' added (ID: {}).",
                    "✔".green().bold(),
                    w_name.cyan(),
                    assigned_id.bold()
                );
            }

            WalletAction::Get { query, show } => {
                let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{}: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                };
                let q = query.join(" ");
                let Some(w) = loaded.payload.get_wallet(&q) else {
                    eprintln!("{}: Wallet '{}' not found.", "Error".red().bold(), q);
                    std::process::exit(1);
                };
                println!("\n{}", format!("=== {} ===", w.name).bold().cyan());
                println!("{}: {}", "ID".dimmed(), w.id);
                if !w.wallet_type.is_empty() {
                    println!("{}: {}", "Type".dimmed(), w.wallet_type.magenta());
                }
                if !w.color.is_empty() {
                    println!("{}: {}", "Color".dimmed(), w.color);
                }
                for f in &w.fields {
                    if f.is_secret && !show {
                        println!("{}: {}", f.name.bold(), "•••••••• (use --show)".dimmed());
                    } else {
                        println!("{}: {}", f.name.bold(), f.value);
                    }
                }
                println!();
            }

            WalletAction::Rm { query, force } => {
                let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                    Ok(v) => v,
                    Err(e) => {
                        eprintln!("{}: {}", "Error".red().bold(), e);
                        std::process::exit(1);
                    }
                };
                let q = query.join(" ");
                let Some(target) = loaded.payload.get_wallet(&q) else {
                    eprintln!("{}: Wallet '{}' not found.", "Error".red().bold(), q);
                    std::process::exit(1);
                };
                let target_id = target.id.clone();
                let target_name = target.name.clone();
                if !force {
                    let confirm = prompt_line(&format!(
                        "Are you sure you want to delete wallet '{}' ({})? (y/N): ",
                        target_name.red().bold(),
                        target_id
                    ));
                    if !confirm.eq_ignore_ascii_case("y") && !confirm.eq_ignore_ascii_case("yes") {
                        println!("Aborted.");
                        return;
                    }
                }
                loaded.payload.remove_wallet(&target_id);
                if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                    eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                    std::process::exit(1);
                }
                println!(
                    "{} Wallet '{}' deleted.",
                    "✔".green().bold(),
                    target_name.cyan()
                );
            }
        },

        Commands::Safe { action } => {
            let vault_dir = vault_path
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
                .map(|p| p.to_path_buf())
                .unwrap_or_else(|| PathBuf::from("."));

            match action {
                SafeAction::List => {
                    let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("{}: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    };
                    if loaded.payload.safe_files.is_empty() {
                        println!("{}", "No encrypted files stored in the Digital Safe.".yellow());
                        return;
                    }
                    println!(
                        "\n{} ({} total)\n",
                        "ENCRYPTED DIGITAL SAFE".bold().underline(),
                        loaded.payload.safe_files.len().to_string().cyan()
                    );
                    for sf in &loaded.payload.safe_files {
                        let short_id = &sf.id[..sf.id.len().min(12)];
                        println!(
                            "  [{}] {} ({} bytes, added {})",
                            short_id.dimmed(),
                            sf.original_name.bold().cyan(),
                            sf.size_bytes,
                            sf.added_at.dimmed()
                        );
                        if !sf.notes.is_empty() {
                            println!("      Notes: {}", sf.notes);
                        }
                    }
                    println!();
                }

                SafeAction::Add { file, notes } => {
                    require_pro_feature(ProFeature::DigitalSafe, "Encrypted Digital Safe");
                    let abs_src = resolve_destination_path(&file);
                    if !abs_src.exists() {
                        eprintln!(
                            "{}: Source file '{}' not found.",
                            "Error".red().bold(),
                            abs_src.display()
                        );
                        std::process::exit(1);
                    }
                    let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("{}: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    };
                    let meta = match safe::add_safe_file(
                        &vault_dir,
                        &abs_src,
                        notes.unwrap_or_default(),
                        &loaded.key,
                        loaded.salt,
                        loaded.params,
                    )
                    .await
                    {
                        Ok(m) => m,
                        Err(e) => {
                            eprintln!("{}: Failed to encrypt safe file: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    };
                    let id = meta.id.clone();
                    let name = meta.original_name.clone();
                    let size = meta.size_bytes;
                    loaded.payload.safe_files.push(meta);
                    if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                        eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                        std::process::exit(1);
                    }
                    println!(
                        "{} Encrypted '{}' ({} bytes) into Digital Safe (ID: {}).",
                        "✔".green().bold(),
                        name.cyan(),
                        size,
                        id.bold()
                    );
                }

                SafeAction::Export { id_or_name, dest } => {
                    let loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("{}: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    };
                    let q = id_or_name.trim();
                    let Some(meta) = loaded
                        .payload
                        .safe_files
                        .iter()
                        .find(|sf| sf.id == q)
                        .or_else(|| {
                            loaded.payload.safe_files.iter().find(|sf| {
                                sf.id.starts_with(q) || sf.original_name.eq_ignore_ascii_case(q)
                            })
                        })
                    else {
                        eprintln!("{}: Safe file '{}' not found.", "Error".red().bold(), q);
                        std::process::exit(1);
                    };
                    let abs_dest = resolve_destination_path(&dest);
                    match safe::export_safe_file(&vault_dir, meta, &abs_dest, &loaded.key).await {
                        Ok(out_path) => {
                            println!(
                                "{} Decrypted & verified '{}' -> {}",
                                "✔".green().bold(),
                                meta.original_name.cyan(),
                                out_path.display().to_string().green()
                            );
                        }
                        Err(e) => {
                            eprintln!("{}: Failed to export safe file: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    }
                }

                SafeAction::Rm { id_or_name, force } => {
                    let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                        Ok(v) => v,
                        Err(e) => {
                            eprintln!("{}: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    };
                    let q = id_or_name.trim();
                    let Some(idx) = loaded
                        .payload
                        .safe_files
                        .iter()
                        .position(|sf| sf.id == q)
                        .or_else(|| {
                            loaded.payload.safe_files.iter().position(|sf| {
                                sf.id.starts_with(q) || sf.original_name.eq_ignore_ascii_case(q)
                            })
                        })
                    else {
                        eprintln!("{}: Safe file '{}' not found.", "Error".red().bold(), q);
                        std::process::exit(1);
                    };

                    let target_id = loaded.payload.safe_files[idx].id.clone();
                    let target_name = loaded.payload.safe_files[idx].original_name.clone();
                    if !force {
                        let confirm = prompt_line(&format!(
                            "Are you sure you want to delete safe file '{}' ({})? (y/N): ",
                            target_name.red().bold(),
                            target_id
                        ));
                        if !confirm.eq_ignore_ascii_case("y") && !confirm.eq_ignore_ascii_case("yes")
                        {
                            println!("Aborted.");
                            return;
                        }
                    }

                    if let Err(e) = safe::delete_safe_file(&vault_dir, &target_id).await {
                        if !matches!(e, safe::SafeError::NotFound(_)) {
                            eprintln!(
                                "{}: Failed to delete safe file blob: {}",
                                "Error".red().bold(),
                                e
                            );
                            std::process::exit(1);
                        }
                    }
                    loaded.payload.safe_files.remove(idx);
                    if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                        eprintln!("{}: {}", "Failed to save vault".red().bold(), e);
                        std::process::exit(1);
                    }
                    println!(
                        "{} Safe file '{}' deleted.",
                        "✔".green().bold(),
                        target_name.cyan()
                    );
                }
            }
        }

        Commands::Passwd => {
            if !vault_path.exists() {
                eprintln!(
                    "{}: Vault file '{}' not found.",
                    "Error".red().bold(),
                    vault_path.display()
                );
                std::process::exit(1);
            }

            let legacy_salt = read_legacy_salt(&salt_path);
            let max_attempts: usize = if PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
                1
            } else {
                3
            };
            let mut cur_pass = String::new();
            for attempt in 1..=max_attempts {
                let mut candidate = prompt_password("Current Master Password: ");
                match masterpasswd_core::vault::load_vault_with_password(
                    &vault_path,
                    &candidate,
                    legacy_salt.as_deref(),
                )
                .await
                {
                    Ok(_) => {
                        cur_pass = candidate;
                        break;
                    }
                    Err(_) => {
                        candidate.zeroize();
                        let remaining = max_attempts - attempt;
                        if remaining > 0 {
                            eprintln!(
                                "{}: Incorrect password — {} {} left.",
                                "Error".red().bold(),
                                remaining,
                                if remaining == 1 { "attempt" } else { "attempts" }
                            );
                        } else {
                            eprintln!(
                                "{}: Incorrect password — 0 attempts left. Exiting.",
                                "Error".red().bold()
                            );
                            std::process::exit(1);
                        }
                    }
                }
            }
            let mut new_pass = prompt_password("New Master Password (min 8 chars): ");
            if new_pass.chars().count() < 8 {
                cur_pass.zeroize();
                new_pass.zeroize();
                eprintln!(
                    "{}: New master password must be at least 8 characters.",
                    "Error".red().bold()
                );
                std::process::exit(1);
            }

            if !PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
                let mut confirm = prompt_password("Confirm New Master Password: ");
                if new_pass != confirm {
                    cur_pass.zeroize();
                    new_pass.zeroize();
                    confirm.zeroize();
                    eprintln!("{}: New passwords do not match.", "Error".red().bold());
                    std::process::exit(1);
                }
                confirm.zeroize();
            }

            let res = masterpasswd_core::vault::change_master_password(
                &vault_path,
                &cur_pass,
                &new_pass,
                legacy_salt.as_deref(),
            )
            .await;
            cur_pass.zeroize();
            new_pass.zeroize();

            match res {
                Ok((payload, _key, _salt, _params)) => {
                    println!(
                        "{} Master password updated (NPV3, {} safe file(s) re-encrypted).",
                        "✔".green().bold(),
                        payload.safe_files.len()
                    );
                }
                Err(e) => {
                    eprintln!(
                        "{}: Failed to change master password: {}",
                        "Error".red().bold(),
                        e
                    );
                    std::process::exit(1);
                }
            }
        }

        Commands::EmailBackup { action } => {
            use masterpasswd_core::email_sync;
            use masterpasswd_core::vault::EmailSyncConfig;
            use zeroize::Zeroizing;

            let mut loaded = match get_unlocked_vault(&vault_path, &salt_path).await {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("{}: {}", "Error".red().bold(), e);
                    std::process::exit(1);
                }
            };

            let (cfg, app_pw, config_changed) = {
                let existing = loaded.payload.email_sync.clone();
                let mut cfg = existing.clone().unwrap_or_default();
                let mut prompted = false;

                if cfg.email.trim().is_empty() {
                    prompted = true;
                    let host_in = prompt_line(&format!("IMAP Host [{}]: ", cfg.host));
                    if !host_in.is_empty() {
                        cfg.host = host_in;
                    }
                    let port_in = prompt_line(&format!("IMAP Port [{}]: ", cfg.port));
                    if let Ok(p) = port_in.parse::<u16>() {
                        if p > 0 {
                            cfg.port = p;
                        }
                    }
                    let box_in = prompt_line(&format!("Mailbox [{}]: ", cfg.mailbox));
                    if !box_in.is_empty() {
                        cfg.mailbox = box_in;
                    }
                    let email_in = prompt_line("Email address: ");
                    if email_in.is_empty() {
                        eprintln!("{}: Email address is required.", "Error".red().bold());
                        std::process::exit(1);
                    }
                    cfg.email = email_in;
                }

                let app_pw = match cfg.app_password.as_deref().filter(|p| !p.trim().is_empty()) {
                    Some(saved) => Zeroizing::new(saved.to_string()),
                    None => {
                        prompted = true;
                        let pw = prompt_password("IMAP App Password: ");
                        if pw.trim().is_empty() {
                            eprintln!("{}: IMAP App Password is required.", "Error".red().bold());
                            std::process::exit(1);
                        }
                        Zeroizing::new(pw)
                    }
                };

                let mut changed = false;
                if prompted && !PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
                    let save_ans = prompt_line("Save IMAP config inside encrypted vault? (y/N): ");
                    if save_ans.eq_ignore_ascii_case("y") || save_ans.eq_ignore_ascii_case("yes") {
                        let mut to_save = cfg.clone();
                        to_save.app_password = Some(app_pw.to_string());
                        loaded.payload.email_sync = Some(to_save);
                        changed = true;
                    }
                }
                (cfg, app_pw, changed)
            };

            if config_changed {
                if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                    eprintln!(
                        "{}: Failed to save IMAP config to vault: {}",
                        "Error".red().bold(),
                        e
                    );
                    std::process::exit(1);
                }
            }

            match action {
                EmailBackupAction::Push { backup_password } => {
                    let npbak = if backup_password {
                        let mut bpw = prompt_password("Backup Password: ");
                        if bpw.is_empty() {
                            eprintln!("{}: Backup password cannot be empty.", "Error".red().bold());
                            std::process::exit(1);
                        }
                        if !PASSWORD_FROM_STDIN.load(Ordering::Relaxed) {
                            let mut confirm = prompt_password("Confirm Backup Password: ");
                            if bpw != confirm {
                                bpw.zeroize();
                                confirm.zeroize();
                                eprintln!("{}: Passwords do not match.", "Error".red().bold());
                                std::process::exit(1);
                            }
                            confirm.zeroize();
                        }
                        let encoded = backup::encode_encrypted_backup_with_password(
                            &loaded.payload,
                            BackupScope::FullVault,
                            &bpw,
                        );
                        bpw.zeroize();
                        encoded
                    } else {
                        backup::encode_encrypted_backup(
                            &loaded.payload,
                            BackupScope::FullVault,
                            &loaded.key,
                            loaded.salt,
                            loaded.params,
                        )
                    };

                    let npbak_bytes = match npbak {
                        Ok(b) => b,
                        Err(e) => {
                            eprintln!("{}: Failed to encrypt backup: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    };

                    let filename = format!("vault_{}.npbak", format_backup_timestamp(audit::Utc::now()));
                    let push_cfg: EmailSyncConfig = cfg;
                    match email_sync::push_backup_to_imap(
                        &push_cfg,
                        &app_pw,
                        &filename,
                        &npbak_bytes,
                    )
                    .await
                    {
                        Ok(info) => {
                            println!(
                                "\n{} Pushed encrypted backup '{}' ({} bytes, UID {}) to {}/{}.\n",
                                "✔".green().bold(),
                                info.filename.cyan(),
                                info.size_bytes,
                                info.uid,
                                push_cfg.email.bold(),
                                push_cfg.mailbox.bold(),
                            );
                        }
                        Err(e) => {
                            eprintln!("{}: Email push failed: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    }
                }

                EmailBackupAction::List => {
                    match email_sync::list_imap_backups(&cfg, &app_pw).await {
                        Ok(list) => {
                            if list.is_empty() {
                                println!(
                                    "{}",
                                    format!("No backups found in mailbox '{}'.", cfg.mailbox)
                                        .yellow()
                                );
                            } else {
                                println!(
                                    "\n{} Encrypted backups in {}/{} ({}):",
                                    "📧".bold(),
                                    cfg.email.bold(),
                                    cfg.mailbox.bold(),
                                    list.len()
                                );
                                for item in list {
                                    println!(
                                        "  UID {:<6}  {:<28}  {:>8} B  {}",
                                        item.uid.to_string().cyan(),
                                        item.filename.green(),
                                        item.size_bytes,
                                        item.date.dimmed()
                                    );
                                }
                                println!();
                            }
                        }
                        Err(e) => {
                            eprintln!("{}: Failed to list email backups: {}", "Error".red().bold(), e);
                            std::process::exit(1);
                        }
                    }
                }

                EmailBackupAction::Pull { uid, overwrite } => {
                    let (filename, npbak_bytes) =
                        match email_sync::pull_imap_backup(&cfg, &app_pw, uid).await {
                            Ok(v) => v,
                            Err(e) => {
                                eprintln!(
                                    "{}: Failed to pull backup UID {}: {}",
                                    "Error".red().bold(),
                                    uid,
                                    e
                                );
                                std::process::exit(1);
                            }
                        };

                    let mut backup_pass = prompt_password("Backup Master Password: ");
                    let envelope =
                        match backup::restore_encrypted_backup_bytes(&npbak_bytes, &backup_pass) {
                            Ok(env) => {
                                backup_pass.zeroize();
                                env
                            }
                            Err(e) => {
                                backup_pass.zeroize();
                                eprintln!(
                                    "{}: Failed to decrypt '{}': {}",
                                    "Error".red().bold(),
                                    filename,
                                    e
                                );
                                std::process::exit(1);
                            }
                        };

                    let scope_label = envelope.scope.to_string();
                    let created_at = envelope.created_at.clone();
                    let stats =
                        backup::merge_backup_into_vault(&mut loaded.payload, envelope, overwrite);
                    if let Err(e) = save_vault_and_sync(&vault_path, &salt_path, &loaded).await {
                        eprintln!(
                            "{}: Failed to save restored vault: {}",
                            "Error".red().bold(),
                            e
                        );
                        std::process::exit(1);
                    }

                    println!(
                        "\n{} Restored '{}' ({}, created {})",
                        "✔".green().bold(),
                        filename.cyan(),
                        scope_label.cyan(),
                        created_at.dimmed()
                    );
                    println!(
                        "  Entries      : +{} added, ~{} updated, {} skipped",
                        stats.entries_added, stats.entries_updated, stats.entries_skipped
                    );
                    println!(
                        "  TOTP Secrets : ~{} updated, {} skipped",
                        stats.totp_updated, stats.totp_skipped
                    );
                    println!(
                        "  Backup Codes : +{} added, ~{} updated, {} skipped\n",
                        stats.backup_codes_added,
                        stats.backup_codes_updated,
                        stats.backup_codes_skipped
                    );
                }
            }
        }
    }
}

fn format_backup_timestamp(dt: audit::DateTime<audit::Utc>) -> String {
    dt.format("%Y-%m-%d_%H%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use masterpasswd_core::audit::TimeZone;

    #[test]
    fn update_config_vault_path_preserves_gui_settings_on_set_and_reset() {
        let dir = std::env::temp_dir().join(format!("np-cli-cfg-merge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let cfg = dir.join("config.json");
        std::fs::write(
            &cfg,
            r#"{"lang":"ar","theme":"glassy","sidebar_width":200.0,"auto_check_updates":false}"#,
        )
        .unwrap();

        update_config_vault_path(&cfg, Some("/custom/vault.enc")).expect("set path");
        let after_set: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert_eq!(after_set["vault_path"], "/custom/vault.enc");
        assert_eq!(after_set["lang"], "ar");
        assert_eq!(after_set["theme"], "glassy");
        assert_eq!(after_set["auto_check_updates"], false);

        update_config_vault_path(&cfg, None).expect("reset path");
        let after_reset: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&cfg).unwrap()).unwrap();
        assert!(after_reset.get("vault_path").is_none());
        assert_eq!(after_reset["lang"], "ar");
        assert_eq!(after_reset["theme"], "glassy");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn backup_timestamp_handles_late_february_and_leap_day() {
        for (y, m, d, expected) in [
            (2026, 2, 26, "2026-02-26_1430"),
            (2026, 2, 27, "2026-02-27_1430"),
            (2026, 2, 28, "2026-02-28_1430"),
            (2024, 2, 29, "2024-02-29_1430"),
            (2026, 12, 31, "2026-12-31_1430"),
        ] {
            let dt = audit::Utc.with_ymd_and_hms(y, m, d, 14, 30, 0).unwrap();
            assert_eq!(format_backup_timestamp(dt), expected);
        }
    }

    #[tokio::test]
    async fn save_vault_and_sync_does_not_git_commit_or_touch_sibling_files() {
        let dir = std::env::temp_dir().join(format!(
            "np-cli-no-auto-git-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join(".git")).expect("fake .git dir");

        let vault_path = dir.join("custom.enc");
        let salt_path = dir.join("custom.salt");
        let loaded = vault::create_new_vault(&vault_path, "test-cli-pass-123")
            .await
            .expect("create vault");

        save_vault_and_sync(&vault_path, &salt_path, &loaded)
            .await
            .expect("save_vault_and_sync");

        assert!(vault_path.exists());
        assert!(dir.join("ENCRYPTED-BACKUPS").join("1_VAULT_ALL_IN_ONE.vault").exists());
        // Must not have created any git objects inside the fake .git dir
        assert_eq!(std::fs::read_dir(dir.join(".git")).unwrap().count(), 0);

        let _ = std::fs::remove_dir_all(&dir);
    }
}

