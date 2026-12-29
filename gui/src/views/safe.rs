use iced::widget::{button, column, container, row, rule, scrollable, space};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::vault::VaultPayload;

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{card_style, danger_btn, input_style, primary_btn, secondary_btn, ThemeTokens};
use crate::views::badge;
use crate::Message;

#[allow(clippy::too_many_arguments)]
pub fn safe_view<'a>(
    payload: &'a VaultPayload,
    safe_notes_input: &'a str,
    pending_delete_id: Option<&'a str>,
    safe_pro_enabled: bool,
    safe_busy: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let add_btn: Element<'a, Message> = if !safe_pro_enabled {
        row![
            badge(tr(lang, Key::ProRequired), tokens.warning),
            button(t(lang, Key::AddFile).size(12))
                .padding(Padding::from([8, 12]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else if safe_busy {
        button(t(lang, Key::Saving).size(12))
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
            .into()
    } else {
        button(
            row![
                icon(Icon::Plus, 14.0, tokens.accent_text),
                t(lang, Key::AddFile).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickSafeFileToAdd)
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
        .into()
    };

    let toolbar = container(
        row![
            input(tr(lang, Key::FileNotesPlaceholder), safe_notes_input, lang)
                .on_input(Message::SafeNotesChanged)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            add_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .style(card_style(tokens));

    let mut list = column![
        row![
            icon(Icon::File, 18.0, tokens.accent),
            t(lang, Key::TabSafe).size(20),
            space::horizontal(),
            badge(payload.safe_files.len().to_string(), tokens.accent),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        rule::horizontal(1),
        toolbar,
    ]
    .spacing(10);

    if payload.safe_files.is_empty() {
        list = list.push(
            container(t(lang, Key::NoSafeFiles).size(13).color(tokens.text_muted))
                .padding(16)
                .width(Length::Fill)
                .style(card_style(tokens)),
        );
    } else {
        for sf in &payload.safe_files {
            let short_sha = &sf.sha256[..sf.sha256.len().min(16)];
            let confirming = pending_delete_id == Some(sf.id.as_str());

            let delete_controls: Element<'a, Message> = if confirming {
                row![
                    button(t(lang, Key::ConfirmDelete).size(11))
                        .on_press(Message::ConfirmDeleteSafeFile(sf.id.clone()))
                        .padding(Padding::from([6, 10]))
                        .style(danger_btn(tokens)),
                    button(t(lang, Key::Cancel).size(11))
                        .on_press(Message::CancelDeleteSafeFile)
                        .padding(Padding::from([6, 10]))
                        .style(secondary_btn(tokens)),
                ]
                .spacing(6)
                .into()
            } else {
                button(icon(Icon::Trash, 14.0, tokens.danger))
                    .on_press(Message::RequestDeleteSafeFile(sf.id.clone()))
                    .padding(Padding::from([7, 10]))
                    .style(danger_btn(tokens))
                    .into()
            };

            let mut meta_col = column![
                txt_lang(&sf.original_name, lang).size(15),
                row![
                    badge(format_size(sf.size_bytes), tokens.accent),
                    txt(format!("{}: {short_sha}…", tr(lang, Key::Sha256Label)))
                        .size(11)
                        .color(tokens.text_muted),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(4)
            .width(Length::Fill);

            if !sf.notes.is_empty() {
                meta_col = meta_col.push(
                    txt_lang(&sf.notes, lang)
                        .size(12)
                        .color(tokens.text_muted),
                );
            }

            list = list.push(
                container(
                    row![
                        meta_col,
                        button(
                            row![
                                icon(Icon::Backup, 13.0, tokens.text),
                                t(lang, Key::ExportFile).size(12),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::PickSafeExportDest(sf.id.clone()))
                        .padding(Padding::from([7, 12]))
                        .style(secondary_btn(tokens)),
                        delete_controls,
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(12)
                .width(Length::Fill)
                .style(card_style(tokens)),
            );
        }
    }

    scrollable(list).height(Length::Fill).into()
}

fn format_size(bytes: u64) -> String {
    if bytes >= 1_048_576 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else if bytes >= 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{bytes} B")
    }
}
