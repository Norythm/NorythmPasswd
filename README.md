# NorythmPasswd

A local-first desktop password manager, 2FA authenticator, encrypted file safe, and CLI (`np`) written in Rust.

NorythmPasswd gives you full ownership over your credentials. There are no proprietary cloud servers, mandatory accounts, or telemetry trackers. All vault data stays encrypted locally using modern authenticated cryptography (NPV3).

---

## Core Capabilities

- **Desktop GUI & Fast CLI (`np`)**: Native Rust desktop app (Linux & Windows) with Dark, Light, Monochrome, and Frosted Glass themes, English + Arabic RTL UI, plus a full-featured `np` terminal CLI.
- **Authenticated Local Encryption (NPV3)**: AES-256-GCM with AAD-authenticated binary header and memory-hard Argon2id KDF (64 MiB, 3 iterations, 4 lanes), with automatic migration from legacy V1/V2 vaults.
- **Built-in TOTP Authenticator & Recovery Codes**: Live RFC 6238 2FA codes with countdown indicators, backup code management, `.txt` drag-and-drop recovery code import, and copy-and-mark-used with undo.
- **Security Audit & Breach Scanner**: Offline password strength, reuse, staleness, and missing-2FA health score, plus optional Pro k-anonymity Have I Been Pwned (HIBP) breach checks.
- **Encrypted Wallets & Digital Safe (Pro)**: Store encrypted crypto/bank/card fields and encrypt arbitrary files (`.npsafe`) with SHA-256 verification.
- **Encrypted Backups & Optional Gmail / IMAP Sync**: Export/restore standalone `.npbak` backups (full or granular per-section/2FA/codes) locally or over pure-Rust TLS to your own IMAP mailbox.
- **In-Memory Zeroization & Secure Clipboard**: Master keys, passwords, and drafts are wiped on lock/drop via `zeroize`; sensitive clipboard entries auto-clear after 20s only if unchanged (SHA-256 verified).
- **Data Portability**: Import/export browser (Chrome, Edge, Brave, Firefox) and Bitwarden CSV, JSON, Markdown, TXT, and encrypted vaults.
- **Offline Ed25519 Pro Licensing**: One-time device-bound Pro activation verified 100% offline with Ed25519 signatures.

---

## Build from Source

### Prerequisites

Install Rust and Cargo via `rustup`:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

### Build Desktop GUI & CLI

```bash
git clone https://github.com/Norythm/NorythmPasswd.git
cd NorythmPasswd/02-APP-CODE
cargo build --release -p norythmpasswd-gui -p np
```

Binaries are output to `target/release/norythmpasswd-gui` and `target/release/np`.

---

## CLI Command Reference (`np`)

| Command | Description |
| :--- | :--- |
| `np list [query]` | Search and display accounts grouped by section |
| `np sections` | List vault categories with account counts |
| `np get <service>` | Copy password to clipboard (clears in 20s); flags: `--show`, `--email`, `--totp`, `--codes` |
| `np totp <service>` | Generate and copy live 2FA TOTP code |
| `np codes [service]` | List or view 2FA backup codes (`--copy`, `--add`, `--rm`) |
| `np add [service]` / `np edit <service>` / `np rm <service>` | Create, edit, or delete accounts |
| `np passgen [-l 20]` | Generate random passwords (`--no-upper`, `--no-digits`, `--no-symbols`, `--exclude-ambiguous`) |
| `np clear` | Immediately clear the system clipboard |
| `np audit [--hibp]` | Offline security audit + optional Pro HIBP breach scan |
| `np sync-backup <dir>` / `np restore-backup <file>` | Export or merge encrypted `.npbak` backups |
| `np email-backup <push\|list\|pull>` | Push, list, or pull encrypted `.npbak` snapshots via IMAP |
| `np wallet <list\|add\|get\|rm>` | Manage encrypted wallets |
| `np safe <list\|add\|export\|rm>` | Manage Encrypted Digital Safe files (`.npsafe`) |
| `np passwd` | Rotate vault master password (re-encrypts vault + safe files atomically) |
| `np license <status\|activate\|deactivate>` | Manage device-bound Pro license |
| `np path [new_path]` | Inspect or relocate active `vault.enc` path (preserves GUI config) |
| `np import <file>` / `np export` | Import/export CSV (Chrome/Firefox/Bitwarden), JSON, TXT, Markdown, or `.vault` |

---

## Security Specifications

| Layer | Implementation | Details |
| :--- | :--- | :--- |
| Key Derivation | Argon2id | 64 MiB RAM cost, 3 iterations, 4 parallel lanes, 16-byte random salt |
| Symmetric Encryption | AES-256-GCM (NPV3) | 12-byte random nonce, 16-byte auth tag, AAD-bound binary header |
| Legacy Compatibility | PBKDF2-HMAC-SHA256 | Dual-KDF decryption with automatic atomic upgrade to NPV3 |
| RAM Protection | `zeroize` | Explicit wipe on vault lock, editor close, and process exit |
| Clipboard Security | Stdin piping + SHA-256 guard | `wl-copy` / `xclip` / `xsel` / Win32; auto-clears after 20s only if unchanged |
| License Verification | Ed25519 | Offline asymmetric signature verification bound to local device hash |

---

## License

Copyright (c) 2026 Norythm. All Rights Reserved.

This software is proprietary and source-available for personal use and security verification only. Commercial use, reproduction, redistribution, and sublicensing are strictly prohibited without prior written permission. See [LICENSE](LICENSE) for details.
