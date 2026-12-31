use std::path::PathBuf;

use iced::widget::{button, column, container, row, scrollable, space};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::email_sync::EmailBackupInfo;

use crate::i18n::{input, t, tr, txt, txt_block, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    banner_style, detail_row_style, ghost_btn, glass_card_style, input_style, primary_btn,
    secondary_btn, ThemeTokens,
};
use crate::views::{badge, format_bytes, full_width_sheet, hairline, pro_badge_btn};
use crate::widgets::animated_toggle;
use crate::{Message, PasswordField, PasswordVisibility};

pub struct BackupsSwitchProgress {
    pub restore_overwrite: f32,
    pub email_save_in_vault: f32,
    pub email_restore_overwrite: f32,
}

pub struct EmailSyncViewData<'a> {
    pub host: &'a str,
    pub port: &'a str,
    pub email: &'a str,
    pub mailbox: &'a str,
    pub app_password: &'a str,
    pub save_in_vault: bool,
    pub backup_password: &'a str,
    pub restore_overwrite: bool,
    pub busy: bool,
    pub list: &'a [EmailBackupInfo],
    pub error: Option<&'a str>,
}

#[allow(clippy::too_many_arguments)]
pub fn backups_sections<'a>(
    backup_dir: &'a str,
    export_password: &'a str,
    last_exported: &'a [PathBuf],
    backup_busy: bool,
    granular_enabled: bool,
    restore_file: &'a str,
    restore_password: &'a str,
    restore_overwrite: bool,
    restore_busy: bool,
    restore_summary: Option<&'a str>,
    email_sync: EmailSyncViewData<'a>,
    switches: &BackupsSwitchProgress,
    pw_vis: &'a PasswordVisibility,
    wide: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let full_btn = if backup_busy {
        button(t(lang, Key::Exporting).size(12))
            .padding(Padding::from([8, 14]))
            .style(secondary_btn(tokens))
    } else {
        button(
            row![
                icon(Icon::Backup, 13.0, tokens.text),
                t(lang, Key::FullBackup).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::RunFullBackup)
        .padding(Padding::from([8, 14]))
        .style(secondary_btn(tokens))
    };

    let granular_btn: Element<'a, Message> = if !granular_enabled {
        row![
            button(t(lang, Key::GranularSync).size(12))
                .on_press(Message::OpenLicenseTab)
                .padding(Padding::from([8, 14]))
                .style(secondary_btn(tokens)),
            pro_badge_btn(lang, tokens),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else if backup_busy {
        button(t(lang, Key::Exporting).size(12))
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
            .into()
    } else {
        button(
            row![
                icon(Icon::Backup, 13.0, tokens.accent_text),
                t(lang, Key::GranularSync).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::RunGranularBackup)
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
        .into()
    };

    let mut export_section = column![
        row![
            icon(Icon::Backup, 15.0, tokens.accent),
            t(lang, Key::LocalBackupTitle).size(15),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        hairline(tokens),
        t(lang, Key::TargetFolder).size(11).color(tokens.text_muted),
        row![
            input(tr(lang, Key::TargetFolder), backup_dir, lang)
                .on_input(Message::BackupDirChanged)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(t(lang, Key::Browse).size(12))
                .on_press(Message::PickBackupDir)
                .padding(Padding::from([8, 12]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        t(lang, Key::ExportBackupPassword)
            .size(11)
            .color(tokens.text_muted),
        row![
            input(tr(lang, Key::ExportBackupPassword), export_password, lang)
                .on_input(Message::ExportBackupPasswordChanged)
                .secure(!pw_vis.backup_export)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(icon(
                if pw_vis.backup_export { Icon::EyeOff } else { Icon::Eye },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(PasswordField::BackupExport))
            .padding(Padding::from([8, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![full_btn, granular_btn]
            .spacing(8)
            .align_y(Alignment::Center),
    ]
    .spacing(9);

    if !last_exported.is_empty() {
        let mut files_col = column![badge(
            format!("{} {}", tr(lang, Key::ExportedFiles), last_exported.len()),
            tokens.success
        )]
        .spacing(3);
        for p in last_exported {
            files_col = files_col.push(
                txt(p.display().to_string())
                    .size(11)
                    .color(tokens.text_muted),
            );
        }
        export_section = export_section.push(
            container(files_col)
                .padding(Padding::from([6, 0]))
                .width(Length::Fill),
        );
    }

    let restore_btn = if restore_busy {
        button(t(lang, Key::Restoring).size(12))
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::RestoreBackup).size(12))
            .on_press(Message::RunRestoreBackup)
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
    };

    let mut restore_section = column![
        row![
            icon(Icon::Upload, 15.0, tokens.accent),
            t(lang, Key::RestoreBackup).size(15),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        hairline(tokens),
        t(lang, Key::BackupFile).size(11).color(tokens.text_muted),
        row![
            input(tr(lang, Key::BackupFile), restore_file, lang)
                .on_input(Message::RestoreFileChanged)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(t(lang, Key::Browse).size(12))
                .on_press(Message::PickRestoreFile)
                .padding(Padding::from([8, 12]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        t(lang, Key::BackupPassword)
            .size(11)
            .color(tokens.text_muted),
        row![
            input(tr(lang, Key::BackupPassword), restore_password, lang)
                .on_input(Message::RestorePasswordChanged)
                .secure(!pw_vis.backup_restore)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(icon(
                if pw_vis.backup_restore { Icon::EyeOff } else { Icon::Eye },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(PasswordField::BackupRestore))
            .padding(Padding::from([8, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        animated_toggle(
            tr(lang, Key::OverwriteConflicts),
            restore_overwrite,
            switches.restore_overwrite,
            Message::RestoreOverwriteToggled(!restore_overwrite),
            lang,
            tokens,
        ),
        restore_btn,
    ]
    .spacing(9);

    if let Some(summary) = restore_summary {
        restore_section = restore_section.push(
            container(txt_block(summary, lang).size(12).color(tokens.accent))
                .padding(Padding::from([9, 12]))
                .width(Length::Fill)
                .style(banner_style(tokens, tokens.accent)),
        );
    }

    let email_section = email_sync_section(email_sync, switches, pw_vis, lang, tokens);

    let export_card = container(export_section)
        .padding(Padding::from([16, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));
    let restore_card = container(restore_section)
        .padding(Padding::from([16, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));
    let email_card = container(email_section)
        .padding(Padding::from([16, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    let local_pair: Element<'a, Message> = if wide {
        row![export_card, restore_card]
            .spacing(16)
            .width(Length::Fill)
            .into()
    } else {
        column![export_card, restore_card]
            .spacing(16)
            .width(Length::Fill)
            .into()
    };

    column![local_pair, email_card]
        .spacing(16)
        .width(Length::Fill)
        .into()
}

fn email_sync_section<'a>(
    es: EmailSyncViewData<'a>,
    switches: &BackupsSwitchProgress,
    pw_vis: &'a PasswordVisibility,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let push_btn = if es.busy {
        button(t(lang, Key::Pushing).size(12))
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
    } else {
        button(
            row![
                icon(Icon::Upload, 13.0, tokens.accent_text),
                t(lang, Key::PushEmailBackup).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::EmailPushBackup)
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
    };

    let refresh_btn = if es.busy {
        button(t(lang, Key::RefreshEmailBackups).size(12))
            .padding(Padding::from([8, 12]))
            .style(secondary_btn(tokens))
    } else {
        button(t(lang, Key::RefreshEmailBackups).size(12))
            .on_press(Message::EmailRefreshList)
            .padding(Padding::from([8, 12]))
            .style(secondary_btn(tokens))
    };

    let mut sec = column![
        row![
            icon(Icon::Mail, 15.0, tokens.accent),
            t(lang, Key::EmailSyncTitle).size(15),
            space::horizontal(),
            button(t(lang, Key::GmailPreset).size(11))
                .on_press(Message::EmailApplyGmailPreset)
                .padding(Padding::from([5, 10]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        hairline(tokens),
        row![
            column![
                t(lang, Key::ImapHost).size(11).color(tokens.text_muted),
                input("imap.gmail.com", es.host, lang)
                    .on_input(Message::EmailHostChanged)
                    .padding(8)
                    .style(input_style(tokens)),
            ]
            .spacing(4)
            .width(Length::Fill),
            column![
                t(lang, Key::ImapPort).size(11).color(tokens.text_muted),
                input("993", es.port, lang)
                    .on_input(Message::EmailPortChanged)
                    .padding(8)
                    .style(input_style(tokens)),
            ]
            .spacing(4)
            .width(Length::Fixed(78.0)),
            column![
                t(lang, Key::ImapMailbox).size(11).color(tokens.text_muted),
                input("NorythmPasswd", es.mailbox, lang)
                    .on_input(Message::EmailMailboxChanged)
                    .padding(8)
                    .style(input_style(tokens)),
            ]
            .spacing(4)
            .width(Length::Fixed(160.0)),
        ]
        .spacing(8),
        row![
            column![
                t(lang, Key::ImapEmail).size(11).color(tokens.text_muted),
                input("you@gmail.com", es.email, lang)
                    .on_input(Message::EmailAddressChanged)
                    .padding(8)
                    .style(input_style(tokens)),
            ]
            .spacing(4)
            .width(Length::Fill),
            column![
                t(lang, Key::ImapAppPassword)
                    .size(11)
                    .color(tokens.text_muted),
                row![
                    input("xxxx xxxx xxxx xxxx", es.app_password, lang)
                        .on_input(Message::EmailAppPasswordChanged)
                        .secure(!pw_vis.email_app)
                        .padding(8)
                        .style(input_style(tokens))
                        .width(Length::Fill),
                    button(icon(
                        if pw_vis.email_app { Icon::EyeOff } else { Icon::Eye },
                        14.0,
                        tokens.text_muted,
                    ))
                    .on_press(Message::TogglePasswordVisibility(PasswordField::EmailApp))
                    .padding(Padding::from([8, 10]))
                    .style(secondary_btn(tokens)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(8),
        animated_toggle(
            tr(lang, Key::SaveInVault),
            es.save_in_vault,
            switches.email_save_in_vault,
            Message::EmailSaveInVaultToggled(!es.save_in_vault),
            lang,
            tokens,
        ),
        t(lang, Key::ExportBackupPassword)
            .size(11)
            .color(tokens.text_muted),
        row![
            input(
                tr(lang, Key::ExportBackupPassword),
                es.backup_password,
                lang
            )
            .on_input(Message::EmailBackupPasswordChanged)
            .secure(!pw_vis.email_backup)
            .padding(8)
            .style(input_style(tokens))
            .width(Length::Fill),
            button(icon(
                if pw_vis.email_backup { Icon::EyeOff } else { Icon::Eye },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(PasswordField::EmailBackup))
            .padding(Padding::from([8, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![push_btn, refresh_btn]
            .spacing(8)
            .align_y(Alignment::Center),
        animated_toggle(
            tr(lang, Key::OverwriteConflicts),
            es.restore_overwrite,
            switches.email_restore_overwrite,
            Message::EmailRestoreOverwriteToggled(!es.restore_overwrite),
            lang,
            tokens,
        ),
    ]
    .spacing(9);

    if let Some(err) = es.error {
        sec = sec.push(
            container(
                row![
                    icon(Icon::AlertCircle, 14.0, tokens.danger),
                    txt_block(err, lang).size(12).color(tokens.danger),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([9, 12]))
            .width(Length::Fill)
            .style(banner_style(tokens, tokens.danger)),
        );
    }

    if es.list.is_empty() {
        sec = sec.push(
            t(lang, Key::NoEmailBackups)
                .size(12)
                .color(tokens.text_muted),
        );
    } else {
        let mut list_col = column![].spacing(6);
        for item in es.list {
            let restore_item_btn = if es.busy {
                button(t(lang, Key::Restoring).size(11))
                    .padding(Padding::from([5, 10]))
                    .style(secondary_btn(tokens))
            } else {
                button(t(lang, Key::RestoreAndMerge).size(11))
                    .on_press(Message::EmailPullAndRestore {
                        uid: item.uid,
                        overwrite: es.restore_overwrite,
                    })
                    .padding(Padding::from([5, 10]))
                    .style(secondary_btn(tokens))
            };
            list_col = list_col.push(
                container(
                    row![
                        column![
                            txt(&item.filename).size(13),
                            txt(format!(
                                "UID {} · {} · {}",
                                item.uid,
                                format_bytes(item.size_bytes as u64),
                                item.date
                            ))
                            .size(11)
                            .color(tokens.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        restore_item_btn,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([9, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
        }
        sec = sec.push(list_col);
    }

    sec.into()
}

#[allow(clippy::too_many_arguments)]
pub fn backups_view<'a>(
    backup_dir: &'a str,
    export_password: &'a str,
    last_exported: &'a [PathBuf],
    backup_busy: bool,
    granular_enabled: bool,
    restore_file: &'a str,
    restore_password: &'a str,
    restore_overwrite: bool,
    restore_busy: bool,
    restore_summary: Option<&'a str>,
    email_sync: EmailSyncViewData<'a>,
    switches: BackupsSwitchProgress,
    slide_offset: f32,
    workspace_width: f32,
    pw_vis: &'a PasswordVisibility,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let body = backups_sections(
        backup_dir,
        export_password,
        last_exported,
        backup_busy,
        granular_enabled,
        restore_file,
        restore_password,
        restore_overwrite,
        restore_busy,
        restore_summary,
        email_sync,
        &switches,
        pw_vis,
        workspace_width >= 880.0,
        lang,
        tokens,
    );

    scrollable(full_width_sheet(body, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
