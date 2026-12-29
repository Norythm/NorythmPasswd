use std::path::PathBuf;

use iced::widget::{
    button, checkbox, column, container, horizontal_rule, row, scrollable, text, text_input,
};
use iced::{Alignment, Element, Length, Padding};

use crate::views::{card_style, surface_style, ACCENT_CYAN, ACCENT_GREEN, TEXT_MUTED};
use crate::Message;

#[allow(clippy::too_many_arguments)]
pub fn backups_view<'a>(
    backup_dir: &'a str,
    last_exported: &'a [PathBuf],
    backup_busy: bool,
    restore_file: &'a str,
    restore_password: &'a str,
    restore_overwrite: bool,
    restore_busy: bool,
    restore_summary: Option<&'a str>,
) -> Element<'a, Message> {
    let sync_btn = if backup_busy {
        button(text("Exporting Encrypted Backups...").size(14))
            .padding(Padding::from([10, 18]))
            .style(button::primary)
    } else {
        button(text("Sync Granular Encrypted Backups").size(14))
            .on_press(Message::RunGranularBackup)
            .padding(Padding::from([10, 18]))
            .style(button::primary)
    };

    let mut export_card_col = column![
        text("Granular NPV3 Encrypted Backups").size(18),
        text("Writes full/vault_latest.npbak, per-section snapshots, 2fa/totp_secrets.npbak, and 2fa/backup_codes.npbak using authenticated NPV3 encryption.")
            .size(12)
            .color(TEXT_MUTED),
        row![
            text_input("Select backup target folder...", backup_dir)
                .on_input(Message::BackupDirChanged)
                .padding(9)
                .width(Length::Fill),
            button(text("Browse Folder").size(13))
                .on_press(Message::PickBackupDir)
                .padding(Padding::from([9, 14]))
                .style(button::secondary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        sync_btn,
    ]
    .spacing(10);

    if !last_exported.is_empty() {
        let mut exported_list = column![text(format!(
            "Exported {} encrypted snapshot(s):",
            last_exported.len()
        ))
        .size(13)
        .color(ACCENT_GREEN)]
        .spacing(4);
        for path in last_exported {
            exported_list = exported_list.push(
                text(format!("  - {}", path.display()))
                    .size(12)
                    .color(TEXT_MUTED),
            );
        }
        export_card_col = export_card_col.push(
            container(exported_list)
                .padding(10)
                .width(Length::Fill)
                .style(surface_style),
        );
    }

    let restore_btn = if restore_busy {
        button(text("Decrypting & Merging...").size(14))
            .padding(Padding::from([10, 18]))
            .style(button::primary)
    } else {
        button(text("Restore .npbak into Active Vault").size(14))
            .on_press(Message::RunRestoreBackup)
            .padding(Padding::from([10, 18]))
            .style(button::primary)
    };

    let mut restore_card_col = column![
        text("Restore Encrypted Backup (.npbak)").size(18),
        text("Decrypt any NPV3 .npbak file (full, section, TOTP, or backup codes) and merge into the active vault.")
            .size(12)
            .color(TEXT_MUTED),
        row![
            text_input("Path to .npbak file...", restore_file)
                .on_input(Message::RestoreFileChanged)
                .padding(9)
                .width(Length::Fill),
            button(text("Browse .npbak").size(13))
                .on_press(Message::PickRestoreFile)
                .padding(Padding::from([9, 14]))
                .style(button::secondary),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        text_input("Backup master password...", restore_password)
            .on_input(Message::RestorePasswordChanged)
            .secure(true)
            .padding(9),
        checkbox(
            "Overwrite existing entries / secrets on conflict",
            restore_overwrite
        )
        .on_toggle(Message::RestoreOverwriteToggled),
        restore_btn,
    ]
    .spacing(10);

    if let Some(summary) = restore_summary {
        restore_card_col = restore_card_col.push(
            container(text(summary).size(13).color(ACCENT_CYAN))
                .padding(10)
                .width(Length::Fill)
                .style(surface_style),
        );
    }

    let content = column![
        text("Encrypted Backups & Restore").size(22),
        horizontal_rule(1),
        container(export_card_col)
            .padding(16)
            .width(Length::Fill)
            .style(card_style),
        container(restore_card_col)
            .padding(16)
            .width(Length::Fill)
            .style(card_style),
    ]
    .spacing(14);

    scrollable(content).height(Length::Fill).into()
}
