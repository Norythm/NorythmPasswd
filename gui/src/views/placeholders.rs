use iced::widget::{column, container, horizontal_rule, text};
use iced::{Element, Length};

use crate::views::{card_style, ACCENT_CYAN, TEXT_MUTED};
use crate::Message;

pub fn wallets_placeholder<'a>(wallet_count: usize) -> Element<'a, Message> {
    placeholder_card(
        "Encrypted Wallets",
        &format!("{wallet_count} wallet(s) stored in active vault."),
        "Full GUI management for crypto wallets, bank cards, and identity documents will be wired in Phase 5B (core helpers & CLI `np wallet` are already live).",
    )
}

pub fn safe_placeholder<'a>(safe_count: usize) -> Element<'a, Message> {
    placeholder_card(
        "Encrypted Digital Safe",
        &format!("{safe_count} encrypted .npsafe file(s) indexed in active vault."),
        "Drag-and-drop file encryption, SHA-256 verified export, and safe deletion UI will be wired in Phase 5B (core `safe.rs` & CLI `np safe` are already live).",
    )
}

pub fn settings_placeholder<'a>(vault_path: &str, auto_lock_mins: u64) -> Element<'a, Message> {
    placeholder_card(
        "Settings & Pro License",
        &format!("Active vault: {vault_path}  |  Idle auto-lock: {auto_lock_mins} min"),
        "Offline Ed25519 Pro license activation, custom themes, and auto-lock timeout controls will be wired in Phase 5B (core `license.rs` is already live).",
    )
}

fn placeholder_card<'a>(title: &str, subtitle: &str, body: &str) -> Element<'a, Message> {
    column![
        text(title.to_string()).size(22),
        horizontal_rule(1),
        container(
            column![
                text(subtitle.to_string()).size(15).color(ACCENT_CYAN),
                text(body.to_string()).size(13).color(TEXT_MUTED),
            ]
            .spacing(10),
        )
        .padding(20)
        .width(Length::Fill)
        .style(card_style),
    ]
    .spacing(12)
    .into()
}
