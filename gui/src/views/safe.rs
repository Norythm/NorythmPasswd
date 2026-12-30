use iced::widget::{button, column, container, row, scrollable, space};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::vault::VaultPayload;

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    active_mono_font, detail_row_style, ghost_btn, ghost_danger_btn, glass_card_style, input_style,
    primary_btn, secondary_btn, ThemeTokens,
};
use crate::views::{
    animated_detail_sheet, badge, empty_state_card, format_bytes, hairline, kbd_hint, pro_badge_btn,
};
use crate::{Message, NavTab};

#[allow(clippy::too_many_arguments)]
pub fn safe_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    safe_notes_input: &'a str,
    pending_delete_id: Option<&'a str>,
    safe_pro_enabled: bool,
    safe_busy: bool,
    slide_offset: f32,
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
            .id(iced::widget::Id::new(crate::SAFE_SEARCH_ID))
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
    } else {
        search_row = search_row.push(kbd_hint("Ctrl+K", tokens));
    }

    let header_card = container(
        column![
            row![
                icon(Icon::SafeVault, 18.0, tokens.accent),
                t(lang, Key::TabSafe).size(18),
                space::horizontal(),
                badge(payload.safe_files.len().to_string(), tokens.accent),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            hairline(tokens),
            toolbar,
            search_row,
        ]
        .spacing(10),
    )
    .padding(Padding::from([16, 18]))
    .width(Length::Fill)
    .style(glass_card_style(tokens));

    let mut content = column![header_card].spacing(14);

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
        let cta: Option<Element<'a, Message>> = if safe_pro_enabled && !safe_busy {
            Some(
                button(
                    row![
                        icon(Icon::Plus, 13.0, tokens.accent_text),
                        t(lang, Key::AddFile).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::PickSafeFileToAdd)
                .padding(Padding::from([8, 16]))
                .style(primary_btn(tokens))
                .into(),
            )
        } else {
            None
        };
        content = content.push(empty_state_card(
            Icon::SafeVault,
            tr(lang, Key::NoSafeFiles),
            tr(lang, Key::EmptySafeHint),
            cta,
            tokens,
        ));
    } else if filtered_files.is_empty() {
        content = content.push(empty_state_card(
            Icon::Search,
            tr(lang, Key::NoMatches),
            tr(lang, Key::EmptySafeHint),
            None,
            tokens,
        ));
    } else {
        let mono = active_mono_font();
        let mut files_col = column![].spacing(8);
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
                    badge(format_bytes(sf.size_bytes), tokens.accent),
                    txt(format!("{}: {short_sha}…", tr(lang, Key::Sha256Label)))
                        .size(11)
                        .font(mono)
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

            files_col = files_col.push(
                container(
                    row![
                        icon(Icon::File, 16.0, tokens.accent),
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
                        .style(secondary_btn(tokens)),
                        delete_controls,
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([10, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
        }
        content = content.push(
            container(files_col)
                .padding(Padding::from([14, 16]))
                .width(Length::Fill)
                .style(glass_card_style(tokens)),
        );
    }

    scrollable(animated_detail_sheet(content, 1120.0, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
