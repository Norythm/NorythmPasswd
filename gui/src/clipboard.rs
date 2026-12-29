use std::time::Duration;

use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

pub const CLIPBOARD_CLEAR_SECS: u64 = 20;

fn sha256_bytes(input: &str) -> [u8; 32] {
    Sha256::digest(input.as_bytes()).into()
}

pub fn should_clear_clipboard(expected_hash: &[u8; 32], current_clipboard: &str) -> bool {
    sha256_bytes(current_clipboard) == *expected_hash
}

/// Copy `secret` to the system clipboard and schedule a SHA-256-verified clear after `timeout_secs`.
pub fn copy_secret_with_autoclear(mut secret: String, timeout_secs: u64) -> Result<(), String> {
    let expected_hash = sha256_bytes(&secret);

    let mut cb = arboard::Clipboard::new().map_err(|e| format!("Clipboard unavailable: {e}"))?;
    let set_res = cb.set_text(secret.as_str());
    secret.zeroize();
    set_res.map_err(|e| format!("Failed to copy to clipboard: {e}"))?;

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(timeout_secs)).await;
        if let Ok(mut cb) = arboard::Clipboard::new() {
            if let Ok(current) = cb.get_text() {
                let current = Zeroizing::new(current);
                if should_clear_clipboard(&expected_hash, current.as_str()) {
                    let _ = cb.clear();
                    let _ = cb.set_text("");
                }
            }
        }
    });

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autoclear_hash_matches_only_exact_secret() {
        let hash = sha256_bytes("MySuperSecret!2026");
        assert!(should_clear_clipboard(&hash, "MySuperSecret!2026"));
        assert!(!should_clear_clipboard(&hash, "UserCopiedSomethingElse"));
        assert!(!should_clear_clipboard(&hash, ""));
    }
}
