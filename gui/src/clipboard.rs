#[cfg(target_os = "linux")]
use std::io::Write;
#[cfg(target_os = "linux")]
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

pub const CLIPBOARD_CLEAR_SECS: u64 = 20;

type ActiveClipboardSecret = (ClipboardBackend, [u8; 32]);

static LONG_LIVED_CLIPBOARD: OnceLock<Mutex<Option<arboard::Clipboard>>> = OnceLock::new();
static ACTIVE_CLIPBOARD_SECRET: OnceLock<Mutex<Option<ActiveClipboardSecret>>> = OnceLock::new();

fn active_secret_slot() -> &'static Mutex<Option<ActiveClipboardSecret>> {
    ACTIVE_CLIPBOARD_SECRET.get_or_init(|| Mutex::new(None))
}

fn sha256_bytes(input: &str) -> [u8; 32] {
    Sha256::digest(input.as_bytes()).into()
}

pub fn should_clear_clipboard(expected_hash: &[u8; 32], current_clipboard: &str) -> bool {
    sha256_bytes(current_clipboard) == *expected_hash
}

#[derive(Debug, Clone, Copy)]
enum ClipboardBackend {
    #[cfg(target_os = "linux")]
    WlCopy,
    #[cfg(target_os = "linux")]
    Xclip,
    #[cfg(target_os = "linux")]
    Xsel,
    Arboard,
}

#[cfg(target_os = "linux")]
fn pipe_to_command(cmd: &str, args: &[&str], payload: &[u8]) -> Result<(), String> {
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("{cmd} unavailable: {e}"))?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(payload)
            .map_err(|e| format!("{cmd} write failed: {e}"))?;
    }

    let status = child
        .wait()
        .map_err(|e| format!("{cmd} wait failed: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("{cmd} exited with status {status}"))
    }
}

#[cfg(target_os = "linux")]
fn read_from_command(cmd: &str, args: &[&str]) -> Option<Zeroizing<String>> {
    let out = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok().map(Zeroizing::new)
}

fn set_via_arboard(secret: &str) -> Result<(), String> {
    let cell = LONG_LIVED_CLIPBOARD.get_or_init(|| Mutex::new(arboard::Clipboard::new().ok()));
    let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = arboard::Clipboard::new().ok();
    }
    let Some(cb) = guard.as_mut() else {
        return Err("Clipboard unavailable".to_string());
    };
    cb.set_text(secret)
        .map_err(|e| format!("Failed to copy to clipboard: {e}"))
}

fn clear_arboard_if_matching(expected_hash: &[u8; 32]) {
    if let Some(cell) = LONG_LIVED_CLIPBOARD.get() {
        let mut guard = cell.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cb) = guard.as_mut() {
            if let Ok(current) = cb.get_text() {
                let current = Zeroizing::new(current);
                if should_clear_clipboard(expected_hash, current.as_str())
                    && cb.clear().is_err()
                {
                    let _ = cb.set_text("");
                }
            }
        }
    }
}

fn clear_backend_if_matching(backend: ClipboardBackend, expected_hash: &[u8; 32]) {
    match backend {
        #[cfg(target_os = "linux")]
        ClipboardBackend::WlCopy => {
            if let Some(current) = read_from_command("wl-paste", &["-n"]) {
                if should_clear_clipboard(expected_hash, current.as_str()) {
                    let _ = Command::new("wl-copy")
                        .arg("-c")
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
        }
        #[cfg(target_os = "linux")]
        ClipboardBackend::Xclip => {
            if let Some(current) =
                read_from_command("xclip", &["-selection", "clipboard", "-o"])
            {
                if should_clear_clipboard(expected_hash, current.as_str()) {
                    let _ = pipe_to_command("xclip", &["-selection", "clipboard"], b"");
                }
            }
        }
        #[cfg(target_os = "linux")]
        ClipboardBackend::Xsel => {
            if let Some(current) = read_from_command("xsel", &["--clipboard", "--output"]) {
                if should_clear_clipboard(expected_hash, current.as_str()) {
                    let _ = Command::new("xsel")
                        .args(["--clipboard", "--clear"])
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .status();
                }
            }
        }
        ClipboardBackend::Arboard => {
            clear_arboard_if_matching(expected_hash);
        }
    }
}

/// Immediately clear the OS clipboard if it still contains the last secret copied by this app.
/// Safe to call synchronously on vault lock and application exit.
pub fn clear_if_matching_now() {
    let active = {
        let mut guard = active_secret_slot()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.take()
    };
    if let Some((backend, expected_hash)) = active {
        clear_backend_if_matching(backend, &expected_hash);
    }
}

/// Copy `secret` reliably on Wayland (`wl-copy`), X11 (`xclip`/`xsel`), or persistent `arboard`
/// (Windows/macOS/fallback), and schedule a SHA-256-verified clear after `CLIPBOARD_CLEAR_SECS` (20s).
pub fn copy_sensitive(mut secret: String) -> Result<(), String> {
    if secret.is_empty() {
        return Err("Nothing to copy".to_string());
    }

    let expected_hash = sha256_bytes(&secret);
    let backend = select_and_write(&secret);
    secret.zeroize();

    let backend = backend?;
    {
        let mut guard = active_secret_slot()
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = Some((backend, expected_hash));
    }

    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(CLIPBOARD_CLEAR_SECS)).await;
        let _ = tokio::task::spawn_blocking(move || {
            clear_backend_if_matching(backend, &expected_hash);
            let mut guard = active_secret_slot()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            if let Some((_, active_hash)) = *guard {
                if active_hash == expected_hash {
                    *guard = None;
                }
            }
        })
        .await;
    });

    Ok(())
}

fn select_and_write(secret: &str) -> Result<ClipboardBackend, String> {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some()
            && (pipe_to_command("wl-copy", &["-n", "--sensitive"], secret.as_bytes()).is_ok()
                || pipe_to_command("wl-copy", &["-n"], secret.as_bytes()).is_ok())
        {
            return Ok(ClipboardBackend::WlCopy);
        }

        if std::env::var_os("DISPLAY").is_some() {
            if pipe_to_command("xclip", &["-selection", "clipboard"], secret.as_bytes()).is_ok() {
                return Ok(ClipboardBackend::Xclip);
            }
            if pipe_to_command("xsel", &["--clipboard", "--input"], secret.as_bytes()).is_ok() {
                return Ok(ClipboardBackend::Xsel);
            }
        }
    }

    set_via_arboard(secret).map(|()| ClipboardBackend::Arboard)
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

    #[test]
    fn clear_if_matching_now_drains_tracked_secret_slot() {
        let hash = sha256_bytes("LockClearTest!2026");
        {
            let mut guard = active_secret_slot()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            *guard = Some((ClipboardBackend::Arboard, hash));
        }
        clear_if_matching_now();
        {
            let guard = active_secret_slot()
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            assert!(guard.is_none(), "active clipboard secret slot must be drained on lock/exit");
        }
        // Second call is an idempotent no-op
        clear_if_matching_now();
    }
}
