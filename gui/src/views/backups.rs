use std::path::PathBuf;

use iced::widget::{button, checkbox, column, container, row, rule, scrollable, text};
use iced::{Alignment, Element, Length, Padding};

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{card_style, input_style, primary_btn, secondary_btn, surface_style, ThemeTokens};
use crate::views::badge;
use crate::Message;

#[allow(clippy::too_many_arguments)]
pub fn backups_view<'a>(
    backup_dir: &'a str,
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
        button(t(lang, Key::Exporting).size(13))
            .padding(Padding::from([9, 14]))
            .style(secondary_btn(tokens))
    } else {
        button(
            row![
                icon(Icon::Backup, 14.0, tokens.text),
                t(lang, Key::FullBackup).size(13),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::RunFullBackup)
        .padding(Padding::from([9, 14]))
        .style(secondary_btn(tokens))
    };

    let granular_btn: Element<'a, Message> = if !granular_enabled {
        row![
            button(t(lang, Key::GranularSync).size(13))
                .padding(Padding::from([9, 14]))
                .style(secondary_btn(tokens)),
            badge(tr(lang, Key::ProRequired), tokens.warning),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else if backup_busy {
        button(t(lang, Key::Exporting).size(13))
            .padding(Padding::from([9, 14]))
            .style(primary_btn(tokens))
            .into()
    } else {
        button(
            row![
                icon(Icon::Backup, 14.0, tokens.accent_text),
                t(lang, Key::GranularSync).size(13),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::RunGranularBackup)
        .padding(Padding::from([9, 14]))
        .style(primary_btn(tokens))
        .into()
    };

    let mut export_card = column![
        t(lang, Key::TargetFolder).size(12).color(tokens.text_muted),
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
        row![full_btn, granular_btn]
            .spacing(10)
            .align_y(Alignment::Center),
    ]
    .spacing(10);

    if !last_exported.is_empty() {
        let mut files_col = column![badge(
            format!("{} {}", tr(lang, Key::ExportedFiles), last_exported.len()),
            tokens.success
        )]
        .spacing(4);
        for p in last_exported {
            files_col = files_col.push(
                txt(p.display().to_string())
                    .size(11)
                    .color(tokens.text_muted),
            );
        }
        export_card = export_card.push(
            container(files_col)
                .padding(10)
                .width(Length::Fill)
                .style(surface_style(tokens)),
        );
    }

    let restore_btn = if restore_busy {
        button(t(lang, Key::Restoring).size(13))
            .padding(Padding::from([9, 14]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::RestoreBackup).size(13))
            .on_press(Message::RunRestoreBackup)
            .padding(Padding::from([9, 14]))
            .style(primary_btn(tokens))
    };

    let mut restore_card = column![
        t(lang, Key::BackupFile).size(12).color(tokens.text_muted),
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
    .spacing(10);

    if let Some(summary) = restore_summary {
        restore_card = restore_card.push(
            container(txt_lang(summary, lang).size(12).color(tokens.accent))
                .padding(10)
                .width(Length::Fill)
                .style(surface_style(tokens)),
        );
    }

    let content = column![
        row![
            icon(Icon::Backup, 18.0, tokens.accent),
            t(lang, Key::TabBackups).size(20),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        rule::horizontal(1),
        container(export_card)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(tokens)),
        container(restore_card)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(tokens)),
    ]
    .spacing(12);

    scrollable(content).height(Length::Fill).into()
}
