use std::path::PathBuf;

use iced::widget::{button, checkbox, column, container, row, scrollable, text, Space};
use iced::{Alignment, Element, Length, Padding};

use crate::i18n::{input, t, tr, txt, txt_block, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{input_style, primary_btn, secondary_btn, ThemeTokens};
use crate::views::{badge, centered_sheet, hairline};
use crate::Message;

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
                .padding(Padding::from([8, 14]))
                .style(secondary_btn(tokens)),
            badge(tr(lang, Key::ProRequired), tokens.warning),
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
        input(tr(lang, Key::ExportBackupPassword), export_password, lang)
            .on_input(Message::ExportBackupPasswordChanged)
            .secure(true)
            .padding(8)
            .style(input_style(tokens)),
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
        t(lang, Key::RestoreBackup).size(15),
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
        input(tr(lang, Key::BackupPassword), restore_password, lang)
            .on_input(Message::RestorePasswordChanged)
            .secure(true)
            .padding(8)
            .style(input_style(tokens)),
        checkbox(restore_overwrite)
            .label(tr(lang, Key::OverwriteConflicts))
            .text_shaping(text::Shaping::Advanced)
            .on_toggle(Message::RestoreOverwriteToggled),
        restore_btn,
    ]
    .spacing(9);

    if let Some(summary) = restore_summary {
        restore_section = restore_section.push(txt_block(summary, lang).size(12).color(tokens.accent));
    }

    column![
        export_section,
        Space::new().height(8),
        hairline(tokens),
        restore_section,
    ]
    .spacing(12)
    .into()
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
        lang,
        tokens,
    );

    scrollable(centered_sheet(body, 720.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
