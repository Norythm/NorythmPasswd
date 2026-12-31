use iced::widget::{button, column, container, row, scrollable, space, Space};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::vault::VaultPayload;

use crate::i18n::{input, t, tr, txt, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    active_mono_font, active_ui_font_semibold, ghost_btn, ghost_danger_btn, glass_card_style,
    input_style, primary_btn, secondary_btn, sz, ThemeTokens,
};
use crate::views::{
    badge, count_label, empty_state_card, format_bytes, full_width_sheet, pro_badge_btn,
};
use crate::widgets::ellipsis_text;
use crate::Message;

#[allow(clippy::too_many_arguments)]
pub fn safe_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    safe_notes_input: &'a str,
    pending_delete_id: Option<&'a str>,
    safe_pro_enabled: bool,
    safe_busy: bool,
    slide_offset: f32,
    workspace_width: f32,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();

    // Compact notes pre-fill strip (Search & Primary "+ Encrypt File" live in Unified Top Command Bar)
    let notes_strip = container(
        row![
            icon(Icon::SafeVault, 16.0, tokens.accent),
            t(lang, Key::TabSafe).size(sz(15.0)).font(bold),
            count_label(payload.safe_files.len().to_string(), tokens),
            Space::new().width(8),
            input(tr(lang, Key::FileNotesPlaceholder), safe_notes_input, lang)
                .on_input(Message::SafeNotesChanged)
                .padding(Padding::from([10, 12]))
                .style(input_style(tokens))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([12, 16]))
    .width(Length::Fill)
    .style(glass_card_style(tokens));

    let mut content = column![notes_strip].spacing(14).width(Length::Fill);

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
                        icon(Icon::Plus, 13.5, tokens.accent_text),
                        t(lang, Key::AddFile).size(12.5).font(bold),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::PickSafeFileToAdd)
                .padding(Padding::from([10, 18]))
                .style(primary_btn(tokens))
                .into(),
            )
        } else if !safe_pro_enabled {
            Some(pro_badge_btn(lang, tokens))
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
        let cols = if workspace_width >= 880.0 { 2 } else { 1 };
        let mut grid = column![].spacing(12).width(Length::Fill);

        for chunk in filtered_files.chunks(cols) {
            let mut grid_row = row![].spacing(12).width(Length::Fill);
            for sf in chunk {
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
                    ellipsis_text(&sf.original_name).size(sz(14.0)).font(bold),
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
                .spacing(5)
                .width(Length::Fill);

                if !sf.notes.is_empty() {
                    meta_col = meta_col.push(
                        ellipsis_text(&sf.notes)
                            .size(12.0)
                            .color(tokens.text_muted),
                    );
                }

                let file_card = container(
                    column![
                        row![icon(Icon::File, 18.0, tokens.accent), meta_col]
                            .spacing(10)
                            .align_y(Alignment::Center),
                        row![
                            space::horizontal(),
                            button(
                                row![
                                    icon(Icon::Backup, 13.0, tokens.text_muted),
                                    t(lang, Key::ExportFile).size(12),
                                ]
                                .spacing(6)
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::PickSafeExportDest(sf.id.clone()))
                            .padding(Padding::from([8, 13]))
                            .style(secondary_btn(tokens)),
                            delete_controls,
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(10),
                )
                .padding(Padding::from([14, 16]))
                .width(Length::Fill)
                .style(glass_card_style(tokens));

                grid_row = grid_row.push(file_card);
            }
            for _ in chunk.len()..cols {
                grid_row = grid_row.push(Space::new().width(Length::Fill));
            }
            grid = grid.push(grid_row);
        }
        content = content.push(grid);
    }

    scrollable(full_width_sheet(content, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
