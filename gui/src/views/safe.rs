use iced::widget::{button, column, container, row, scrollable, space};
use iced::{Alignment, Element, Font, Length, Padding};
use masterpasswd_core::vault::VaultPayload;

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    ghost_btn, ghost_danger_btn, input_style, primary_btn, secondary_btn, ThemeTokens,
};
use crate::views::{badge, centered_sheet, hairline, pro_badge_btn};
use crate::{Message, NavTab};

#[allow(clippy::too_many_arguments)]
pub fn safe_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    safe_notes_input: &'a str,
    pending_delete_id: Option<&'a str>,
    safe_pro_enabled: bool,
    safe_busy: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let add_btn: Element<'a, Message> = if !safe_pro_enabled {
        row![
            pro_badge_btn(lang, tokens),
            button(t(lang, Key::AddFile).size(12))
                .on_press(Message::SelectTab(NavTab::Settings))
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
                icon(Icon::Plus, 13.0, tokens.accent_text),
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

    let toolbar = row![
        input(tr(lang, Key::FileNotesPlaceholder), safe_notes_input, lang)
            .on_input(Message::SafeNotesChanged)
            .padding(8)
            .style(input_style(tokens))
            .width(Length::Fill),
        add_btn,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut search_row = row![
        icon(Icon::Search, 13.0, tokens.text_muted),
        input(tr(lang, Key::SearchPlaceholder), search_query, lang)
            .on_input(Message::SafeSearchChanged)
            .padding(Padding::from([7, 10]))
            .style(input_style(tokens))
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if !search_query.is_empty() {
        search_row = search_row.push(
            button(t(lang, Key::Clear).size(11))
                .on_press(Message::SafeSearchChanged(String::new()))
                .padding(Padding::from([6, 9]))
                .style(ghost_btn(tokens)),
        );
    }

    let mut content = column![
        row![
            icon(Icon::File, 18.0, tokens.accent),
            t(lang, Key::TabSafe).size(20),
            space::horizontal(),
            badge(payload.safe_files.len().to_string(), tokens.accent),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        hairline(tokens),
        toolbar,
        search_row,
    ]
    .spacing(12);

    let q = search_query.trim().to_lowercase();
    let filtered_files: Vec<_> = payload
        .safe_files
        .iter()
        .filter(|sf| {
            q.is_empty()
                || sf.original_name.to_lowercase().contains(&q)
                || sf.notes.to_lowercase().contains(&q)
        })
        .collect();

    if payload.safe_files.is_empty() {
        content = content.push(
            container(t(lang, Key::NoSafeFiles).size(13).color(tokens.text_muted))
                .padding(Padding::from([16, 0])),
        );
    } else if filtered_files.is_empty() {
        content = content.push(
            container(t(lang, Key::NoMatches).size(13).color(tokens.text_muted))
                .padding(Padding::from([16, 0])),
        );
    } else {
        for sf in filtered_files {
            let short_sha = &sf.sha256[..sf.sha256.len().min(16)];
            let confirming = pending_delete_id == Some(sf.id.as_str());

            let delete_controls: Element<'a, Message> = if confirming {
                row![
                    button(t(lang, Key::ConfirmDelete).size(11))
                        .on_press(Message::ConfirmDeleteSafeFile(sf.id.clone()))
                        .padding(Padding::from([5, 9]))
                        .style(ghost_danger_btn(tokens)),
                    button(t(lang, Key::Cancel).size(11))
                        .on_press(Message::CancelDeleteSafeFile)
                        .padding(Padding::from([5, 9]))
                        .style(ghost_btn(tokens)),
                ]
                .spacing(4)
                .into()
            } else {
                button(icon(Icon::Trash, 14.0, tokens.danger))
                    .on_press(Message::RequestDeleteSafeFile(sf.id.clone()))
                    .padding(Padding::from([6, 8]))
                    .style(ghost_danger_btn(tokens))
                    .into()
            };

            let mut meta_col = column![
                txt_lang(&sf.original_name, lang).size(14),
                row![
                    txt(format_size(sf.size_bytes))
                        .size(11)
                        .color(tokens.accent),
                    txt(format!("{}: {short_sha}…", tr(lang, Key::Sha256Label)))
                        .size(11)
                        .font(Font::MONOSPACE)
                        .color(tokens.text_muted),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            ]
            .spacing(3)
            .width(Length::Fill);

            if !sf.notes.is_empty() {
                meta_col = meta_col.push(
                    txt_lang(&sf.notes, lang)
                        .size(12)
                        .color(tokens.text_muted),
                );
            }

            content = content.push(hairline(tokens)).push(
                container(
                    row![
                        meta_col,
                        button(
                            row![
                                icon(Icon::Backup, 13.0, tokens.text_muted),
                                t(lang, Key::ExportFile).size(12),
                            ]
                            .spacing(5)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::PickSafeExportDest(sf.id.clone()))
                        .padding(Padding::from([6, 10]))
                        .style(ghost_btn(tokens)),
                        delete_controls,
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([10, 0]))
                .width(Length::Fill),
            );
        }
    }

    scrollable(centered_sheet(content, 760.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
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
