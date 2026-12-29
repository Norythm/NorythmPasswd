use std::fmt;
use std::path::{Path, PathBuf};

use chrono::Utc;
use rand::{rngs::OsRng, RngCore};
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

use crate::crypto::{self, Argon2Params, CryptoError, KEY_LEN, SALT_LEN};
use crate::vault::SafeFileMeta;

pub const SAFE_FILES_DIR: &str = "safe_files";

#[derive(Debug)]
pub enum SafeError {
    Io(std::io::Error),
    Crypto(CryptoError),
    InvalidId(String),
    NotFound(String),
    ChecksumMismatch { expected: String, actual: String },
}

impl fmt::Display for SafeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "safe file I/O error: {e}"),
            Self::Crypto(e) => write!(f, "safe file crypto error: {e}"),
            Self::InvalidId(id) => write!(f, "invalid safe file id: {id}"),
            Self::NotFound(id) => write!(f, "safe file not found: {id}"),
            Self::ChecksumMismatch { expected, actual } => {
                write!(
                    f,
                    "safe file SHA-256 mismatch (expected {expected}, got {actual})"
                )
            }
        }
    }
}

impl std::error::Error for SafeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            Self::Crypto(e) => Some(e),
            _ => None,
        }
    }
}

impl From<std::io::Error> for SafeError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

impl From<CryptoError> for SafeError {
    fn from(e: CryptoError) -> Self {
        Self::Crypto(e)
    }
}

fn validate_safe_id(id: &str) -> Result<(), SafeError> {
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(SafeError::InvalidId(id.to_string()));
    }
    Ok(())
}

pub fn safe_file_path(vault_dir: &Path, id: &str) -> Result<PathBuf, SafeError> {
    validate_safe_id(id)?;
    Ok(vault_dir.join(SAFE_FILES_DIR).join(format!("{id}.npsafe")))
}

async fn atomic_write(dest_path: &Path, bytes: &[u8]) -> Result<(), SafeError> {
    use tokio::io::AsyncWriteExt;

    if let Some(parent) = dest_path.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }

    let tmp_path = match dest_path.file_name() {
        Some(name) => {
            let mut tmp_name = name.to_os_string();
            tmp_name.push(".tmp");
            dest_path.with_file_name(tmp_name)
        }
        None => dest_path.with_extension("tmp"),
    };

    let mut file = tokio::fs::File::create(&tmp_path).await?;
    file.write_all(bytes).await?;
    file.sync_all().await?;
    drop(file);

    tokio::fs::rename(&tmp_path, dest_path).await?;
    Ok(())
}

pub async fn add_safe_file(
    vault_dir: &Path,
    source_path: &Path,
    notes: String,
    key: &[u8; KEY_LEN],
    salt: [u8; SALT_LEN],
    params: Argon2Params,
) -> Result<SafeFileMeta, SafeError> {
    let plaintext = Zeroizing::new(tokio::fs::read(source_path).await?);
    let size_bytes = plaintext.len() as u64;
    let sha256 = hex::encode(Sha256::digest(plaintext.as_slice()));

    let original_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("unnamed.bin")
        .to_string();

    let mut id_bytes = [0u8; 16];
    OsRng.fill_bytes(&mut id_bytes);
    let id = hex::encode(id_bytes);

    let dest_path = safe_file_path(vault_dir, &id)?;
    let encrypted = crypto::encrypt_vault_v3_with_key(plaintext.as_slice(), key, salt, params)?;
    atomic_write(&dest_path, &encrypted).await?;

    let mut meta = SafeFileMeta::default();
    meta.id = id;
    meta.original_name = original_name;
    meta.size_bytes = size_bytes;
    meta.sha256 = sha256;
    meta.added_at = Utc::now().to_rfc3339();
    meta.notes = notes;
    Ok(meta)
}

pub async fn read_safe_file(
    vault_dir: &Path,
    meta: &SafeFileMeta,
    key: &[u8; KEY_LEN],
) -> Result<Zeroizing<Vec<u8>>, SafeError> {
    let path = safe_file_path(vault_dir, &meta.id)?;
    let raw = match tokio::fs::read(&path).await {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(SafeError::NotFound(meta.id.clone()));
        }
        Err(e) => return Err(SafeError::Io(e)),
    };

    let (plain, _salt, _params) = crypto::decrypt_vault_v3_with_key(&raw, key)?;
    let plain = Zeroizing::new(plain);

    let actual = hex::encode(Sha256::digest(plain.as_slice()));
    if !actual.eq_ignore_ascii_case(&meta.sha256) {
        return Err(SafeError::ChecksumMismatch {
            expected: meta.sha256.clone(),
            actual,
        });
    }

    Ok(plain)
}

pub async fn export_safe_file(
    vault_dir: &Path,
    meta: &SafeFileMeta,
    dest_path: &Path,
    key: &[u8; KEY_LEN],
) -> Result<PathBuf, SafeError> {
    let plain = read_safe_file(vault_dir, meta, key).await?;

    let final_path = if dest_path.is_dir() {
        let safe_name = Path::new(&meta.original_name)
            .file_name()
            .and_then(|n| n.to_str())
            .filter(|n| !n.is_empty())
            .unwrap_or(&meta.id);
        dest_path.join(safe_name)
    } else {
        dest_path.to_path_buf()
    };

    atomic_write(&final_path, plain.as_slice()).await?;
    Ok(final_path)
}

pub async fn delete_safe_file(vault_dir: &Path, id: &str) -> Result<(), SafeError> {
    let path = safe_file_path(vault_dir, id)?;
    match tokio::fs::remove_file(&path).await {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            Err(SafeError::NotFound(id.to_string()))
        }
        Err(e) => Err(SafeError::Io(e)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn safe_file_encrypt_read_export_tamper_delete_roundtrip() {
        let dir = std::env::temp_dir().join(format!("mp-safe-test-{}", std::process::id()));
        let _ = tokio::fs::remove_dir_all(&dir).await;
        tokio::fs::create_dir_all(&dir).await.expect("mkdir");

        let src_path = dir.join("recovery-key.txt");
        let secret_content = b"TOP-SECRET-RECOVERY-SEED-PHRASE-99887766";
        tokio::fs::write(&src_path, secret_content)
            .await
            .expect("write src");

        let salt = crypto::generate_salt();
        let params = Argon2Params {
            m_cost: 8192,
            t_cost: 1,
            p_cost: 1,
        };
        let key = crypto::derive_key_argon2id_with_params(b"safe-master-pw", &salt, params)
            .expect("derive");

        let meta = add_safe_file(
            &dir,
            &src_path,
            "Cold storage recovery".to_string(),
            &key,
            salt,
            params,
        )
        .await
        .expect("add safe file");

        assert_eq!(meta.original_name, "recovery-key.txt");
        assert_eq!(meta.size_bytes, secret_content.len() as u64);
        assert_eq!(meta.notes, "Cold storage recovery");
        assert_eq!(meta.sha256.len(), 64);

        let stored_path = safe_file_path(&dir, &meta.id).expect("path");
        assert!(stored_path.exists());
        let raw_on_disk = tokio::fs::read(&stored_path).await.expect("read disk");
        assert!(crypto::is_v3_vault(&raw_on_disk));
        assert!(
            !raw_on_disk
                .windows(secret_content.len())
                .any(|w| w == secret_content),
            "plaintext leaked to .npsafe file"
        );

        // Read & verify SHA-256
        let read_back = read_safe_file(&dir, &meta, &key).await.expect("read back");
        assert_eq!(read_back.as_slice(), secret_content);

        // Export to file
        let exported_path = dir.join("exported.txt");
        let out = export_safe_file(&dir, &meta, &exported_path, &key)
            .await
            .expect("export");
        assert_eq!(out, exported_path);
        assert_eq!(
            tokio::fs::read(&exported_path).await.expect("read export"),
            secret_content
        );

        // SHA-256 mismatch detection
        let mut bad_meta = meta.clone();
        bad_meta.sha256 = "0".repeat(64);
        assert!(matches!(
            read_safe_file(&dir, &bad_meta, &key).await,
            Err(SafeError::ChecksumMismatch { .. })
        ));

        // Tampered ciphertext rejected by AEAD
        let mut tampered = raw_on_disk.clone();
        let last = tampered.len() - 1;
        tampered[last] ^= 0x01;
        tokio::fs::write(&stored_path, &tampered)
            .await
            .expect("write tampered");
        assert!(matches!(
            read_safe_file(&dir, &meta, &key).await,
            Err(SafeError::Crypto(CryptoError::DecryptionFailed))
        ));

        // Delete removes file; second delete reports NotFound
        delete_safe_file(&dir, &meta.id).await.expect("delete");
        assert!(!stored_path.exists());
        assert!(matches!(
            delete_safe_file(&dir, &meta.id).await,
            Err(SafeError::NotFound(_))
        ));

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[test]
    fn rejects_invalid_safe_file_ids() {
        let dir = Path::new("/tmp/vault");
        assert!(matches!(
            safe_file_path(dir, ""),
            Err(SafeError::InvalidId(_))
        ));
        assert!(matches!(
            safe_file_path(dir, "../escape"),
            Err(SafeError::InvalidId(_))
        ));
        assert!(matches!(
            safe_file_path(dir, "sub/file"),
            Err(SafeError::InvalidId(_))
        ));
    }
}
