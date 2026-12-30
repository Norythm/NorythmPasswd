use std::collections::{HashMap, HashSet};

use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, progress_bar, row, scrollable,
    slider, space, text, text_editor, Space,
};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Padding};
use masterpasswd_core::passgen::{evaluate_strength, StrengthTier};
use masterpasswd_core::totp;
use masterpasswd_core::vault::{self, VaultEntry, VaultPayload};

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{
    country_by_code, filter_countries, flag_icon, icon, split_phone_dial_opt, Icon,
};
use crate::theme::{
    accent_bar_style, active_mono_font, active_ui_font_semibold, avatar_color_for_tokens,
    avatar_style, category_chip_btn, detail_row_style, flat_row_btn, ghost_btn, ghost_danger_btn,
    glass_card_style, hero_avatar_style, input_style, list_pane_style, menu_style, parse_hex_color,
    pick_list_style, primary_btn, progress_style, resize_handle_style, secondary_btn,
    subtle_tile_style, sz, text_editor_style, totp_countdown_color, ThemeTokens,
    CATEGORY_COLOR_SWATCHES,
};
use crate::views::{
    animated_detail_sheet, badge, centered_sheet, copy_btn_ghost, copy_btn_secondary,
    empty_state_card, format_timestamp_pretty, format_totp_code, hairline, kbd_hint,
    totp_subsec_remaining,
};
use crate::{
    EditorState, Message, PasswordField, PasswordGenConfig, PendingCodesImport, PendingConfirm,
    SectionFilter, TotpSubTab,
};

pub struct CategoryManagerView<'a> {
    pub open: bool,
    pub new_name: &'a str,
    pub rename_target: Option<&'a str>,
    pub rename_input: &'a str,
    pub color_picker_cat: Option<&'a str>,
}

pub struct ImportDrawerView<'a> {
    pub open: bool,
    pub bulk_add_open: bool,
    pub bulk_add_content: &'a text_editor::Content,
    pub popover_slide: f32,
}

pub struct BulkSelectView<'a> {
    pub active: bool,
    pub selected: &'a HashSet<String>,
}

#[allow(clippy::too_many_arguments)]
pub fn logins_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    selected_section: &'a SectionFilter,
    selected_service: Option<&'a str>,
    reveal_password: bool,
    reveal_editor_password: bool,
    editor: Option<&'a EditorState>,
    passgen: &'a PasswordGenConfig,
    cat_mgr: CategoryManagerView<'a>,
    import_drawer: ImportDrawerView<'a>,
    bulk: BulkSelectView<'a>,
    backup_codes_input: &'a str,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    now_unix: u64,
    now_subsec: f64,
    strength_fill: f32,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    list_pane_width: f32,
    resizing_list: bool,
    is_split_pane: bool,
    is_wide_detail: bool,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    // Narrow single-pane fallback: full-width Editor or Detail with Back button
    if !is_split_pane {
        if let Some(ed) = editor {
            return scrollable(animated_detail_sheet(
                editor_panel(
                    ed,
                    payload,
                    passgen,
                    reveal_editor_password,
                    now_unix,
                    strength_fill,
                    saving,
                    lang,
                    tokens,
                ),
                960.0,
                slide_offset,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }

        if let Some(svc) = selected_service {
            if let Some(entry) = payload.vault.get(svc) {
                let resolved_codes = payload.get_backup_codes_for(svc);
                let canonical_codes_key = payload.resolve_backup_codes_key(svc);
                return scrollable(animated_detail_sheet(
                    detail_panel(
                        svc,
                        entry,
                        canonical_codes_key,
                        resolved_codes,
                        backup_codes_input,
                        pending_import,
                        pending_confirm,
                        payload,
                        reveal_password,
                        now_unix,
                        now_subsec,
                        active_copied_id,
                        true,
                        false,
                        lang,
                        tokens,
                    ),
                    960.0,
                    slide_offset,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
            }
        }
    }

    let all_cats = payload.all_categories();
    let uncat_label = tr(lang, Key::Uncategorized).to_string();

    // 1. Clean Search + Primary `+` Row
    let mut search_bar_row = row![
        icon(Icon::Search, 14.0, tokens.text_muted),
        input(tr(lang, Key::SearchPlaceholder), search_query, lang)
            .id(iced::widget::Id::new(crate::LOGINS_SEARCH_ID))
            .on_input(Message::SearchChanged)
            .padding(Padding::from([7, 10]))
            .style(input_style(tokens))
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !search_query.is_empty() {
        search_bar_row = search_bar_row.push(
            button(t(lang, Key::Clear).size(11))
                .on_press(Message::SearchChanged(String::new()))
                .padding(Padding::from([6, 8]))
                .style(ghost_btn(tokens)),
        );
    } else {
        search_bar_row = search_bar_row.push(kbd_hint("Ctrl+K", tokens));
    }

    let add_login_btn: Element<'a, Message> = if is_split_pane {
        button(icon(Icon::Plus, 14.0, tokens.accent_text))
            .on_press(Message::StartAddEntry)
            .padding(Padding::from([8, 9]))
            .style(primary_btn(tokens))
            .into()
    } else {
        button(
            row![
                icon(Icon::Plus, 14.0, tokens.accent_text),
                t(lang, Key::AddLogin).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::StartAddEntry)
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
        .into()
    };

    search_bar_row = search_bar_row.push(add_login_btn);

    // 2. Clean Action Row: Categories | Import | Select (no cryptic CSV / .txt buttons!)
    let mut action_row = row![
        button(
            row![
                icon(
                    Icon::Folder,
                    13.0,
                    if cat_mgr.open {
                        tokens.accent_text
                    } else {
                        tokens.accent
                    },
                ),
                t(lang, Key::ManageCategories).size(sz(11.5)),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleCategoryManager)
        .padding(Padding::from([6, 10]))
        .style(if cat_mgr.open {
            primary_btn(tokens)
        } else {
            secondary_btn(tokens)
        }),
        button(
            row![
                icon(
                    Icon::Upload,
                    13.0,
                    if import_drawer.open {
                        tokens.accent_text
                    } else {
                        tokens.text_muted
                    },
                ),
                t(lang, Key::Import).size(sz(11.5)),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleImportDrawer)
        .padding(Padding::from([6, 10]))
        .style(if import_drawer.open {
            primary_btn(tokens)
        } else {
            secondary_btn(tokens)
        }),
        space::horizontal(),
        button(
            row![
                icon(
                    if bulk.active {
                        Icon::CheckSquare
                    } else {
                        Icon::Square
                    },
                    13.0,
                    if bulk.active {
                        tokens.accent_text
                    } else {
                        tokens.text_muted
                    },
                ),
                t(lang, Key::SelectMode).size(sz(11.5)),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleBulkSelectMode)
        .padding(Padding::from([6, 10]))
        .style(if bulk.active {
            primary_btn(tokens)
        } else {
            secondary_btn(tokens)
        }),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if bulk.active {
        action_row = action_row
            .push(
                button(t(lang, Key::SelectAll).size(sz(11.0)))
                    .on_press(Message::BulkSelectAll)
                    .padding(Padding::from([6, 8]))
                    .style(ghost_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Clear).size(sz(11.0)))
                    .on_press(Message::BulkClearSelection)
                    .padding(Padding::from([6, 8]))
                    .style(ghost_btn(tokens)),
            );
    }

    // 3. First-Class Quick-Filter Category Chip Bar (All | ★ Favorites | Pinned | Named | Uncat)
    let mut chips = row![
        button(t(lang, Key::AllSections).size(sz(11.0)))
            .on_press(Message::SelectSection(SectionFilter::All))
            .padding(Padding::from([4, 10]))
            .style(category_chip_btn(
                tokens,
                tokens.accent,
                *selected_section == SectionFilter::All,
            )),
        button(
            row![
                icon(Icon::StarFilled, 10.0, tokens.warning),
                t(lang, Key::FavoritesFilter).size(sz(11.0)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .on_press(Message::SelectSection(SectionFilter::Favorites))
        .padding(Padding::from([4, 10]))
        .style(category_chip_btn(
            tokens,
            tokens.warning,
            *selected_section == SectionFilter::Favorites,
        )),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    for cat in &all_cats {
        let pinned = payload.is_category_pinned(cat);
        let chip_c = payload
            .category_color(cat)
            .and_then(parse_hex_color)
            .unwrap_or(tokens.accent);
        let is_active = matches!(
            selected_section,
            SectionFilter::Named(n) if n.eq_ignore_ascii_case(cat)
        );
        let mut chip_inner = row![].spacing(4).align_y(Alignment::Center);
        if pinned {
            chip_inner = chip_inner.push(icon(Icon::StarFilled, 10.0, chip_c));
        } else {
            chip_inner = chip_inner.push(
                container(Space::new())
                    .width(Length::Fixed(6.0))
                    .height(Length::Fixed(6.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(chip_c)),
                        border: Border {
                            color: Color::TRANSPARENT,
                            width: 0.0,
                            radius: 999.0.into(),
                        },
                        ..Default::default()
                    }),
            );
        }
        chip_inner = chip_inner.push(txt_lang(cat.clone(), lang).size(sz(11.0)));

        chips = chips.push(
            button(chip_inner)
                .on_press(Message::SelectSection(SectionFilter::Named(cat.clone())))
                .padding(Padding::from([4, 10]))
                .style(category_chip_btn(tokens, chip_c, is_active)),
        );
    }

    chips = chips.push(
        button(t(lang, Key::Uncategorized).size(sz(11.0)))
            .on_press(Message::SelectSection(SectionFilter::Uncategorized))
            .padding(Padding::from([4, 10]))
            .style(category_chip_btn(
                tokens,
                tokens.text_muted,
                *selected_section == SectionFilter::Uncategorized,
            )),
    );

    let chips_scroller = scrollable(container(chips).padding(Padding::from([1, 0])))
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(3).scroller_width(3),
        ))
        .width(Length::Fill);

    let toolbar = column![search_bar_row, action_row, chips_scroller].spacing(8);

    let q = search_query.trim().to_lowercase();
    let mut entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(name, entry)| {
            let entry_sec = if entry.section.trim().is_empty() {
                uncat_label.as_str()
            } else {
                entry.section.trim()
            };
            let matches_sec = selected_section.matches_entry(entry);
            let matches_q = q.is_empty()
                || name.to_lowercase().contains(&q)
                || entry.email.to_lowercase().contains(&q)
                || entry.username.to_lowercase().contains(&q)
                || entry.phone.to_lowercase().contains(&q)
                || entry.notes.to_lowercase().contains(&q)
                || entry_sec.to_lowercase().contains(&q);
            matches_sec && matches_q
        })
        .collect();

    entries.sort_by(|a, b| {
        b.1.starred
            .cmp(&a.1.starred)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });

    let mut rows_col = column![].spacing(3);
    if entries.is_empty() {
        let cta: Option<Element<'a, Message>> = if payload.vault.is_empty() {
            Some(
                button(
                    row![
                        icon(Icon::Plus, 13.0, tokens.accent_text),
                        t(lang, Key::AddLogin).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::StartAddEntry)
                .padding(Padding::from([8, 16]))
                .style(primary_btn(tokens))
                .into(),
            )
        } else {
            None
        };
        let subtitle = if payload.vault.is_empty() {
            tr(lang, Key::EmptyLoginsHint)
        } else {
            tr(lang, Key::NoMatches)
        };
        rows_col = rows_col.push(empty_state_card(
            Icon::Key,
            tr(lang, Key::NoMatches),
            subtitle,
            cta,
            tokens,
        ));
    } else {
        for (name, entry) in entries {
            let is_checked = bulk.selected.contains(name.as_str());
            let is_selected = is_checked
                || (is_split_pane && editor.is_none() && selected_service == Some(name.as_str()));
            let av_color = avatar_color_for_tokens(name, tokens);
            let initial = name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "?".to_string());
            let avatar = container(txt(initial).size(14).color(av_color))
                .width(Length::Fixed(36.0))
                .height(Length::Fixed(36.0))
                .center_x(Length::Fixed(36.0))
                .center_y(Length::Fixed(36.0))
                .style(avatar_style(av_color));

            let subtitle = if !entry.email.is_empty() {
                entry.email.as_str()
            } else if !entry.username.is_empty() {
                entry.username.as_str()
            } else {
                "—"
            };
            let sec_tag = if entry.section.trim().is_empty() {
                tr(lang, Key::Uncategorized)
            } else {
                entry.section.trim()
            };
            let has_totp = !entry.totp_secret.trim().is_empty();

            let mut title_row = row![].spacing(5).align_y(Alignment::Center);
            if entry.starred {
                title_row = title_row.push(icon(Icon::StarFilled, 11.0, tokens.warning));
            }
            title_row = title_row.push(txt_lang(name.as_str(), lang).size(sz(13.0)));
            if has_totp {
                title_row = title_row.push(
                    container(Space::new())
                        .width(Length::Fixed(6.0))
                        .height(Length::Fixed(6.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(tokens.success)),
                            border: Border {
                                color: Color::TRANSPARENT,
                                width: 0.0,
                                radius: 999.0.into(),
                            },
                            ..Default::default()
                        }),
                );
            }

            let meta_line: Element<'a, Message> = if is_split_pane {
                row![
                    txt_lang(subtitle, lang)
                        .size(sz(11.0))
                        .color(tokens.text_muted)
                        .width(Length::Fill),
                ]
                .align_y(Alignment::Center)
                .into()
            } else {
                let mut m = row![txt_lang(sec_tag, lang)
                    .size(sz(11.0))
                    .color(tokens.text_muted)]
                .spacing(8)
                .align_y(Alignment::Center);
                if has_totp {
                    m = m.push(badge("2FA", tokens.success));
                }
                m.into()
            };

            let sel_bar = container(Space::new())
                .width(Length::Fixed(2.5))
                .height(Length::Fixed(24.0))
                .style(accent_bar_style(if is_selected {
                    tokens.accent
                } else {
                    Color::TRANSPARENT
                }));

            let mut row_inner = row![].spacing(9).align_y(Alignment::Center);
            if bulk.active {
                row_inner = row_inner.push(icon(
                    if is_checked {
                        Icon::CheckSquare
                    } else {
                        Icon::Square
                    },
                    15.0,
                    if is_checked {
                        tokens.accent
                    } else {
                        tokens.text_muted
                    },
                ));
            } else if is_split_pane {
                row_inner = row_inner.push(sel_bar);
            }

            row_inner = row_inner.push(avatar);
            if is_split_pane {
                row_inner = row_inner.push(
                    column![title_row, meta_line]
                        .spacing(2)
                        .width(Length::Fill),
                );
            } else {
                row_inner = row_inner
                    .push(
                        column![
                            title_row,
                            txt_lang(subtitle, lang)
                                .size(sz(12.0))
                                .color(tokens.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                    )
                    .push(meta_line);
            }

            let row_press = if bulk.active {
                Message::BulkToggleSelect(name.clone())
            } else {
                Message::ClickLoginRow(name.clone())
            };

            let row_main = button(row_inner)
                .on_press(row_press)
                .width(Length::Fill)
                .padding(if is_split_pane {
                    Padding::from([8, 8])
                } else {
                    Padding::from([10, 10])
                })
                .style(flat_row_btn(tokens, is_selected));

            let copy_key = format!("row:{name}");
            let quick_copy = copy_btn_ghost(
                &copy_key,
                active_copied_id,
                false,
                Message::CopySecret {
                    label: name.clone(),
                    value: entry.password.clone(),
                    copy_id: Some(copy_key.clone()),
                },
                lang,
                tokens,
            );

            rows_col = rows_col.push(
                row![row_main, quick_copy]
                    .spacing(3)
                    .align_y(Alignment::Center),
            );
        }
    }

    if is_split_pane {
        let mut left_top = column![toolbar].spacing(8);
        if import_drawer.open {
            left_top = left_top.push(import_drawer_card(import_drawer, saving, lang, tokens));
        }
        if cat_mgr.open {
            left_top = left_top.push(category_manager_card(
                payload,
                all_cats,
                cat_mgr,
                pending_confirm,
                lang,
                tokens,
            ));
        }
        if let Some(imp) = pending_import {
            left_top = left_top.push(import_preview_bar(imp, payload, lang, tokens));
        }

        let left_pane = container(
            column![
                container(left_top).padding(Padding::from([12, 12])),
                hairline(tokens),
                scrollable(container(rows_col).padding(Padding::from([8, 8]))).height(Length::Fill),
            ]
            .height(Length::Fill),
        )
        .width(Length::Fixed(list_pane_width))
        .height(Length::Fill)
        .style(list_pane_style(tokens));

        let list_splitter = mouse_area(
            container(
                container(Space::new())
                    .width(Length::Fixed(if resizing_list { 2.5 } else { 1.0 }))
                    .height(Length::Fill)
                    .style(resize_handle_style(tokens, resizing_list)),
            )
            .width(Length::Fixed(6.0))
            .height(Length::Fill)
            .center_x(Length::Fixed(6.0)),
        )
        .on_press(Message::StartListResize)
        .interaction(mouse::Interaction::ResizingHorizontally);

        let right_content: Element<'a, Message> = if let Some(ed) = editor {
            animated_detail_sheet(
                editor_panel(
                    ed,
                    payload,
                    passgen,
                    reveal_editor_password,
                    now_unix,
                    strength_fill,
                    saving,
                    lang,
                    tokens,
                ),
                1120.0,
                slide_offset,
            )
        } else if let Some(svc) = selected_service {
            if let Some(entry) = payload.vault.get(svc) {
                let resolved_codes = payload.get_backup_codes_for(svc);
                let canonical_codes_key = payload.resolve_backup_codes_key(svc);
                animated_detail_sheet(
                    detail_panel(
                        svc,
                        entry,
                        canonical_codes_key,
                        resolved_codes,
                        backup_codes_input,
                        None,
                        pending_confirm,
                        payload,
                        reveal_password,
                        now_unix,
                        now_subsec,
                        active_copied_id,
                        false,
                        is_wide_detail,
                        lang,
                        tokens,
                    ),
                    1120.0,
                    slide_offset,
                )
            } else {
                empty_state_card(
                    Icon::Key,
                    tr(lang, Key::TabLogins),
                    tr(lang, Key::SelectLoginHint),
                    Some(
                        button(
                            row![
                                icon(Icon::Plus, 13.0, tokens.accent_text),
                                t(lang, Key::AddLogin).size(12),
                            ]
                            .spacing(6)
                            .align_y(Alignment::Center),
                        )
                        .on_press(Message::StartAddEntry)
                        .padding(Padding::from([8, 16]))
                        .style(primary_btn(tokens))
                        .into(),
                    ),
                    tokens,
                )
            }
        } else {
            empty_state_card(
                Icon::Key,
                tr(lang, Key::TabLogins),
                tr(lang, Key::SelectLoginHint),
                Some(
                    button(
                        row![
                            icon(Icon::Plus, 13.0, tokens.accent_text),
                            t(lang, Key::AddLogin).size(12),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::StartAddEntry)
                    .padding(Padding::from([8, 16]))
                    .style(primary_btn(tokens))
                    .into(),
                ),
                tokens,
            )
        };

        let right_pane = scrollable(right_content)
            .width(Length::Fill)
            .height(Length::Fill);

        // True mirrored Arabic RTL: Detail (Left) | Splitter | List (Center) | Sidebar (Right)
        return if lang.is_rtl() {
            row![right_pane, list_splitter, left_pane]
                .height(Length::Fill)
                .into()
        } else {
            row![left_pane, list_splitter, right_pane]
                .height(Length::Fill)
                .into()
        };
    }

    // Narrow single-pane list view
    let mut sheet = column![toolbar].spacing(12);
    if import_drawer.open {
        sheet = sheet.push(import_drawer_card(import_drawer, saving, lang, tokens));
    }
    if cat_mgr.open {
        sheet = sheet.push(category_manager_card(
            payload,
            all_cats,
            cat_mgr,
            pending_confirm,
            lang,
            tokens,
        ));
    }
    if let Some(imp) = pending_import {
        sheet = sheet.push(import_preview_bar(imp, payload, lang, tokens));
    }
    sheet = sheet.push(hairline(tokens)).push(rows_col);

    scrollable(centered_sheet(sheet, 960.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

/// Sleek unified Import Popover/Drawer replacing cryptic raw `CSV` / `.txt` buttons.
fn import_drawer_card<'a>(
    drawer: ImportDrawerView<'a>,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let mut col = column![
        row![
            icon(Icon::Upload, 14.0, tokens.accent),
            t(lang, Key::Import).size(sz(13.0)).font(bold),
            space::horizontal(),
            button(icon(Icon::Close, 13.0, tokens.text_muted))
                .on_press(Message::ToggleImportDrawer)
                .padding(Padding::from([4, 6]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        button(
            row![
                icon(Icon::File, 15.0, tokens.accent),
                column![
                    t(lang, Key::ImportCsvTitle).size(sz(12.5)).font(bold),
                    t(lang, Key::ImportCsvDesc)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                icon(Icon::ChevronRight, 13.0, tokens.text_muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickCsvImport)
        .width(Length::Fill)
        .padding(Padding::from([9, 11]))
        .style(secondary_btn(tokens)),
        button(
            row![
                icon(Icon::ClockOtp, 15.0, tokens.success),
                column![
                    t(lang, Key::ImportTxtTitle).size(sz(12.5)).font(bold),
                    t(lang, Key::ImportTxtDesc)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                icon(Icon::ChevronRight, 13.0, tokens.text_muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickBackupCodesTxt)
        .width(Length::Fill)
        .padding(Padding::from([9, 11]))
        .style(secondary_btn(tokens)),
        button(
            row![
                icon(Icon::Sparkles, 15.0, tokens.pro_accent),
                column![
                    t(lang, Key::BulkQuickAddTitle).size(sz(12.5)).font(bold),
                    t(lang, Key::BulkQuickAddDesc)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                icon(
                    if drawer.bulk_add_open {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    13.0,
                    tokens.text_muted,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleBulkQuickAdd)
        .width(Length::Fill)
        .padding(Padding::from([9, 11]))
        .style(secondary_btn(tokens)),
    ]
    .spacing(7);

    if drawer.bulk_add_open {
        let parsed_count = vault::parse_bulk_quick_add(&drawer.bulk_add_content.text()).len();
        let submit_btn = if saving || parsed_count == 0 {
            button(
                txt(format!(
                    "{} ({parsed_count})",
                    tr(lang, Key::AddAccountsBtn)
                ))
                .size(sz(11.5)),
            )
            .padding(Padding::from([7, 13]))
            .style(primary_btn(tokens))
        } else {
            button(
                txt(format!(
                    "{} ({parsed_count})",
                    tr(lang, Key::AddAccountsBtn)
                ))
                .size(sz(11.5)),
            )
            .on_press(Message::SubmitBulkQuickAdd)
            .padding(Padding::from([7, 13]))
            .style(primary_btn(tokens))
        };

        col = col.push(
            container(
                column![
                    text_editor(drawer.bulk_add_content)
                        .placeholder(tr(lang, Key::BulkQuickAddPlaceholder))
                        .on_action(Message::BulkQuickAddAction)
                        .font(active_mono_font())
                        .height(Length::Fixed(104.0))
                        .padding(8)
                        .style(text_editor_style(tokens)),
                    row![space::horizontal(), submit_btn].align_y(Alignment::Center),
                ]
                .spacing(8),
            )
            .padding(Padding::from([8, 10]))
            .width(Length::Fill)
            .style(detail_row_style(tokens)),
        );
    }

    container(col)
        .padding(Padding {
            top: 12.0 + drawer.popover_slide,
            right: 14.0,
            bottom: 12.0,
            left: 14.0,
        })
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into()
}

fn category_manager_card<'a>(
    payload: &'a VaultPayload,
    categories: Vec<String>,
    cat_mgr: CategoryManagerView<'a>,
    pending_confirm: Option<&'a PendingConfirm>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let mut col = column![
        row![
            icon(Icon::Folder, 14.0, tokens.accent),
            t(lang, Key::ManageCategories).size(sz(13.0)).font(bold),
            space::horizontal(),
            button(icon(Icon::Close, 13.0, tokens.text_muted))
                .on_press(Message::ToggleCategoryManager)
                .padding(Padding::from([4, 6]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            input(tr(lang, Key::NewCategoryPlaceholder), cat_mgr.new_name, lang)
                .on_input(Message::NewCategoryInputChanged)
                .on_submit(Message::CreateCategoryFromManager)
                .padding(Padding::from([7, 10]))
                .style(input_style(tokens))
                .width(Length::Fill),
            button(
                row![
                    icon(Icon::Plus, 12.0, tokens.accent_text),
                    t(lang, Key::AddCategory).size(11),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .on_press(Message::CreateCategoryFromManager)
            .padding(Padding::from([7, 12]))
            .style(primary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    for cat in categories {
        let is_renaming = cat_mgr
            .rename_target
            .map(|t| t == cat.as_str())
            .unwrap_or(false);
        let pinned = payload.is_category_pinned(&cat);
        let cat_color = payload
            .category_color(&cat)
            .and_then(parse_hex_color)
            .unwrap_or(tokens.accent);
        let color_open = cat_mgr
            .color_picker_cat
            .map(|c| c.eq_ignore_ascii_case(&cat))
            .unwrap_or(false);

        if is_renaming {
            col = col.push(
                row![
                    input(tr(lang, Key::CategoryLabel), cat_mgr.rename_input, lang)
                        .on_input(Message::CategoryRenameInputChanged)
                        .on_submit(Message::CommitRenameCategory)
                        .padding(Padding::from([5, 8]))
                        .style(input_style(tokens))
                        .width(Length::Fill),
                    button(t(lang, Key::Save).size(11))
                        .on_press(Message::CommitRenameCategory)
                        .padding(Padding::from([5, 10]))
                        .style(primary_btn(tokens)),
                    button(t(lang, Key::Cancel).size(11))
                        .on_press(Message::CancelRenameCategory)
                        .padding(Padding::from([5, 8]))
                        .style(ghost_btn(tokens)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        } else {
            let is_confirming = matches!(
                pending_confirm,
                Some(PendingConfirm::DeleteCategory(c)) if c == &cat
            );
            let color_dot_btn = button(
                container(Space::new())
                    .width(Length::Fixed(12.0))
                    .height(Length::Fixed(12.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(cat_color)),
                        border: Border {
                            color: tokens.border,
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        ..Default::default()
                    }),
            )
            .on_press(Message::ToggleCategoryColorPicker(cat.clone()))
            .padding(Padding::from([4, 4]))
            .style(ghost_btn(tokens));

            let pin_btn = button(icon(
                if pinned { Icon::StarFilled } else { Icon::Pin },
                12.0,
                if pinned {
                    tokens.warning
                } else {
                    tokens.text_muted
                },
            ))
            .on_press(Message::ToggleCategoryPinned(cat.clone()))
            .padding(Padding::from([4, 6]))
            .style(ghost_btn(tokens));

            let mut cat_row = row![
                color_dot_btn,
                pin_btn,
                txt_lang(cat.clone(), lang).size(sz(12.5)).width(Length::Fill),
                button(icon(Icon::Edit, 12.0, tokens.text_muted))
                    .on_press(Message::StartRenameCategory(cat.clone()))
                    .padding(Padding::from([4, 6]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(4)
            .align_y(Alignment::Center);

            if is_confirming {
                cat_row = cat_row
                    .push(
                        button(t(lang, Key::ConfirmDelete).size(11))
                            .on_press(Message::DeleteCategory(cat.clone()))
                            .padding(Padding::from([4, 8]))
                            .style(ghost_danger_btn(tokens)),
                    )
                    .push(
                        button(t(lang, Key::Cancel).size(11))
                            .on_press(Message::CancelConfirm)
                            .padding(Padding::from([4, 8]))
                            .style(ghost_btn(tokens)),
                    );
            } else {
                cat_row = cat_row.push(
                    button(icon(Icon::Trash, 12.0, tokens.danger))
                        .on_press(Message::RequestConfirm(PendingConfirm::DeleteCategory(
                            cat.clone(),
                        )))
                        .padding(Padding::from([4, 6]))
                        .style(ghost_danger_btn(tokens)),
                );
            }
            col = col.push(cat_row);

            if color_open {
                let mut swatches = row![].spacing(6).align_y(Alignment::Center);
                for hex_str in CATEGORY_COLOR_SWATCHES {
                    let sw_c = parse_hex_color(hex_str).unwrap_or(tokens.accent);
                    swatches = swatches.push(
                        button(
                            container(Space::new())
                                .width(Length::Fixed(16.0))
                                .height(Length::Fixed(16.0))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(sw_c)),
                                    border: Border {
                                        color: Color::WHITE,
                                        width: 1.0,
                                        radius: 999.0.into(),
                                    },
                                    ..Default::default()
                                }),
                        )
                        .on_press(Message::SetCategoryColor(cat.clone(), hex_str.to_string()))
                        .padding(Padding::from([2, 2]))
                        .style(ghost_btn(tokens)),
                    );
                }
                col = col.push(
                    container(swatches)
                        .padding(Padding::from([5, 8]))
                        .width(Length::Fill)
                        .style(detail_row_style(tokens)),
                );
            }
        }
    }

    container(col)
        .padding(Padding::from([12, 14]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into()
}

/// Reusable expandable Password Generator panel for both Login Editor and Change Master Password.
pub fn password_generator_panel<'a>(
    cfg: &'a PasswordGenConfig,
    for_master: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    container(
        column![
            row![
                icon(Icon::Key, 13.0, tokens.accent),
                t(lang, Key::PasswordGenerator).size(12),
                space::horizontal(),
                txt(format!("{}: {}", tr(lang, Key::LengthLabel), cfg.length))
                    .size(11)
                    .color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            slider(12..=64, cfg.length, Message::PassgenLengthChanged),
            row![
                checkbox(cfg.uppercase)
                    .label(tr(lang, Key::UppercaseLabel))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(Message::PassgenUppercaseToggled),
                checkbox(cfg.numbers)
                    .label(tr(lang, Key::NumbersLabel))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(Message::PassgenNumbersToggled),
                checkbox(cfg.symbols)
                    .label(tr(lang, Key::SymbolsLabel))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(Message::PassgenSymbolsToggled),
                space::horizontal(),
                button(
                    row![
                        icon(Icon::Refresh, 12.0, tokens.accent_text),
                        t(lang, Key::Regenerate).size(11),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::PassgenApply { for_master })
                .padding(Padding::from([6, 12]))
                .style(primary_btn(tokens)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding(Padding::from([10, 12]))
    .width(Length::Fill)
    .style(glass_card_style(tokens))
    .into()
}

pub fn import_preview_bar<'a>(
    imp: &'a PendingCodesImport,
    payload: &'a VaultPayload,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut account_options: Vec<String> = payload.vault.keys().cloned().collect();
    account_options.sort_by_key(|k| k.to_lowercase());
    if !imp.target_account.trim().is_empty()
        && !account_options.iter().any(|a| a == &imp.target_account)
    {
        account_options.insert(0, imp.target_account.clone());
    }

    let target_picker = pick_list(
        account_options,
        if imp.target_account.is_empty() {
            None
        } else {
            Some(imp.target_account.clone())
        },
        Message::PendingImportTargetChanged,
    )
    .placeholder(tr(lang, Key::TargetAccount))
    .text_size(12)
    .text_shaping(text::Shaping::Advanced)
    .padding(Padding::from([6, 10]))
    .width(Length::Fixed(180.0))
    .style(pick_list_style(tokens))
    .menu_style(menu_style(tokens));

    let mut chips = row![].spacing(6);
    for code in imp.extracted.codes.iter().take(5) {
        chips = chips.push(badge(code.clone(), tokens.accent));
    }
    if imp.extracted.codes.len() > 5 {
        chips = chips.push(
            txt(format!("+{}", imp.extracted.codes.len() - 5))
                .size(11)
                .color(tokens.text_muted),
        );
    }

    let detected = imp
        .extracted
        .detected_service
        .as_deref()
        .unwrap_or("—");

    container(
        column![
            row![
                icon(Icon::Upload, 14.0, tokens.accent),
                txt(&imp.filename).size(13),
                badge(
                    format!("{}: {detected}", tr(lang, Key::DetectedApp)),
                    tokens.accent
                ),
                badge(
                    format!(
                        "{} {}",
                        imp.extracted.codes.len(),
                        tr(lang, Key::CodesFound)
                    ),
                    tokens.success
                ),
                space::horizontal(),
                target_picker,
                button(t(lang, Key::Import).size(12))
                    .on_press(Message::ConfirmImportBackupCodes)
                    .padding(Padding::from([6, 12]))
                    .style(primary_btn(tokens)),
                button(t(lang, Key::Cancel).size(12))
                    .on_press(Message::CancelImportBackupCodes)
                    .padding(Padding::from([6, 10]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            chips,
        ]
        .spacing(8),
    )
    .padding(Padding::from([10, 12]))
    .width(Length::Fill)
    .style(subtle_tile_style(tokens))
    .into()
}

#[allow(clippy::too_many_arguments)]
fn detail_panel<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    backup_codes_key: String,
    backup_codes: Vec<String>,
    backup_codes_input: &'a str,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    payload: &'a VaultPayload,
    reveal_password: bool,
    now_unix: u64,
    now_subsec: f64,
    active_copied_id: Option<&'a str>,
    show_back_btn: bool,
    is_wide_detail: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let bold = active_ui_font_semibold();
    let section = if entry.section.trim().is_empty() {
        tr(lang, Key::Uncategorized)
    } else {
        entry.section.trim()
    };

    let av_color = avatar_color_for_tokens(service, tokens);
    let initial = service
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let avatar = container(txt(initial).size(sz(24.0)).font(bold).color(av_color))
        .width(Length::Fixed(56.0))
        .height(Length::Fixed(56.0))
        .center_x(Length::Fixed(56.0))
        .center_y(Length::Fixed(56.0))
        .style(hero_avatar_style(av_color));

    let is_confirming_login_delete = matches!(
        pending_confirm,
        Some(PendingConfirm::DeleteLogin(s)) if s == service
    );

    let mut actions = row![
        button(
            row![
                icon(Icon::Edit, 13.0, tokens.text_muted),
                t(lang, Key::Edit).size(sz(12.0)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::StartEditEntry(service.to_string()))
        .padding(Padding::from([7, 13]))
        .style(secondary_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if is_confirming_login_delete {
        actions = actions
            .push(
                button(t(lang, Key::ConfirmDelete).size(sz(12.0)))
                    .on_press(Message::DeleteEntry(service.to_string()))
                    .padding(Padding::from([7, 11]))
                    .style(ghost_danger_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Cancel).size(sz(12.0)))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([7, 11]))
                    .style(ghost_btn(tokens)),
            );
    } else {
        actions = actions.push(
            button(icon(Icon::Trash, 14.0, tokens.danger))
                .on_press(Message::RequestConfirm(PendingConfirm::DeleteLogin(
                    service.to_string(),
                )))
                .padding(Padding::from([7, 9]))
                .style(ghost_danger_btn(tokens)),
        );
    }

    // 1. Bold Hero Header Card with glow avatar + interactive Star toggle
    let hero_title_row = row![
        txt_lang(service, lang).size(sz(24.0)).font(bold),
        button(icon(
            if entry.starred {
                Icon::StarFilled
            } else {
                Icon::Star
            },
            16.0,
            if entry.starred {
                tokens.warning
            } else {
                tokens.text_muted
            },
        ))
        .on_press(Message::ToggleEntryStarred(service.to_string()))
        .padding(Padding::from([4, 6]))
        .style(ghost_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let mut hero_meta = row![
        container(
            row![
                icon(Icon::Tag, 11.0, tokens.accent),
                txt_lang(section, lang).size(sz(11.0)).color(tokens.accent),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([3, 9]))
        .style(crate::theme::pill_style(tokens.accent)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let pretty_updated = format_timestamp_pretty(&entry.last_modified);
    if !pretty_updated.is_empty() {
        hero_meta = hero_meta.push(
            txt(format!("{}: {pretty_updated}", tr(lang, Key::LastModified)))
                .size(sz(11.0))
                .color(tokens.text_muted),
        );
    }

    let hero_card = container(
        row![
            avatar,
            column![hero_title_row, hero_meta]
                .spacing(6)
                .width(Length::Fill),
            actions,
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([18, 22]))
    .width(Length::Fill)
    .style(glass_card_style(tokens));

    // 2. Credentials Card
    let pw_strength = evaluate_strength(&entry.password);
    let (strength_color, strength_ratio) = strength_visual(pw_strength.tier, tokens);
    let displayed_pw: String = if reveal_password {
        entry.password.clone()
    } else if entry.password.is_empty() {
        "—".to_string()
    } else {
        "•".repeat(entry.password.chars().count().clamp(8, 22))
    };

    let pw_text = if reveal_password && entry.password.is_ascii() {
        txt(displayed_pw).size(14).font(mono)
    } else {
        txt(displayed_pw).size(14)
    };

    let mut creds_col = column![
        row![
            icon(Icon::Key, 13.0, tokens.accent),
            t(lang, Key::CredentialsSection)
                .size(12)
                .color(tokens.text_muted),
            space::horizontal(),
            kbd_hint("Ctrl+C", tokens),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if !entry.email.is_empty() {
        let copy_id = format!("detail:email:{service}");
        creds_col = creds_col.push(
            container(
                row![
                    icon(Icon::Mail, 14.0, tokens.text_muted),
                    column![
                        t(lang, Key::EmailLabel).size(11).color(tokens.text_muted),
                        txt_lang(&entry.email, lang).size(14),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    copy_btn_ghost(
                        &copy_id,
                        active_copied_id,
                        true,
                        Message::CopySecret {
                            label: format!("{service} email"),
                            value: entry.email.clone(),
                            copy_id: Some(copy_id.clone()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([10, 12]))
            .width(Length::Fill)
            .style(detail_row_style(tokens)),
        );
    }

    if !entry.username.is_empty() {
        let copy_id = format!("detail:user:{service}");
        creds_col = creds_col.push(
            container(
                row![
                    icon(Icon::User, 14.0, tokens.text_muted),
                    column![
                        t(lang, Key::UsernameLabel)
                            .size(11)
                            .color(tokens.text_muted),
                        txt_lang(&entry.username, lang).size(14),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    copy_btn_ghost(
                        &copy_id,
                        active_copied_id,
                        true,
                        Message::CopySecret {
                            label: format!("{service} username"),
                            value: entry.username.clone(),
                            copy_id: Some(copy_id.clone()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([10, 12]))
            .width(Length::Fill)
            .style(detail_row_style(tokens)),
        );
    }

    let pw_copy_id = format!("detail:pw:{service}");
    let pw_copied = active_copied_id == Some(pw_copy_id.as_str());
    creds_col = creds_col.push(
        container(
            column![
                row![
                    icon(Icon::Lock, 14.0, tokens.text_muted),
                    column![
                        t(lang, Key::Password).size(11).color(tokens.text_muted),
                        pw_text,
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(
                        row![
                            icon(
                                if reveal_password {
                                    Icon::EyeOff
                                } else {
                                    Icon::Eye
                                },
                                13.0,
                                tokens.text_muted,
                            ),
                            t(
                                lang,
                                if reveal_password {
                                    Key::Hide
                                } else {
                                    Key::Reveal
                                },
                            )
                            .size(11),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::ToggleRevealPassword)
                    .padding(Padding::from([6, 9]))
                    .style(ghost_btn(tokens)),
                    button(
                        row![
                            icon(
                                if pw_copied { Icon::Check } else { Icon::Copy },
                                13.0,
                                if pw_copied {
                                    tokens.success
                                } else {
                                    tokens.accent_text
                                },
                            ),
                            t(
                                lang,
                                if pw_copied {
                                    Key::CopiedShort
                                } else {
                                    Key::Copy
                                },
                            )
                            .size(11)
                            .color(if pw_copied {
                                tokens.success
                            } else {
                                tokens.accent_text
                            }),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::CopySecret {
                        label: format!("{service} password"),
                        value: entry.password.clone(),
                        copy_id: Some(pw_copy_id),
                    })
                    .padding(Padding::from([6, 12]))
                    .style(if pw_copied {
                        crate::theme::copied_btn(tokens)
                    } else {
                        primary_btn(tokens)
                    }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    progress_bar(0.0..=1.0, strength_ratio)
                        .girth(3.0)
                        .style(progress_style(tokens, strength_color)),
                    txt(format!(
                        "{} · {:.0}b",
                        strength_tier_label(pw_strength.tier, lang),
                        pw_strength.entropy_bits
                    ))
                    .size(11)
                    .color(strength_color),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(Padding::from([10, 12]))
        .width(Length::Fill)
        .style(detail_row_style(tokens)),
    );

    let creds_card = container(creds_col)
        .padding(Padding::from([14, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    // 3. 2FA & Recovery Card
    let mut sec_col = column![
        row![
            icon(Icon::ClockOtp, 13.0, tokens.accent),
            t(lang, Key::Security2faSection)
                .size(12)
                .color(tokens.text_muted),
            space::horizontal(),
            kbd_hint("Ctrl+T", tokens),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if !entry.totp_secret.trim().is_empty() {
        let totp_block: Element<'a, Message> =
            match totp::generate_totp_at(&entry.totp_secret, now_unix) {
                Ok(code) => {
                    let rem_f32 = totp_subsec_remaining(code.period, now_subsec);
                    let ratio = (rem_f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
                    let bar_color = totp_countdown_color(rem_f32, tokens);
                    let formatted = format_totp_code(&code.code);
                    let copy_id = format!("detail:totp:{service}");
                    container(
                        column![
                            row![
                                txt(formatted).size(26).font(mono).color(tokens.text),
                                badge(
                                    format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                                    bar_color,
                                ),
                                space::horizontal(),
                                copy_btn_secondary(
                                    &copy_id,
                                    active_copied_id,
                                    true,
                                    Message::CopySecret {
                                        label: format!("{service} 2FA"),
                                        value: code.code,
                                        copy_id: Some(copy_id.clone()),
                                    },
                                    lang,
                                    tokens,
                                ),
                            ]
                            .spacing(10)
                            .align_y(Alignment::Center),
                            progress_bar(0.0..=1.0, ratio)
                                .girth(3.5)
                                .style(progress_style(tokens, bar_color)),
                        ]
                        .spacing(8),
                    )
                    .padding(Padding::from([12, 14]))
                    .width(Length::Fill)
                    .style(detail_row_style(tokens))
                    .into()
                }
                Err(_) => t(lang, Key::InvalidSecret)
                    .size(12)
                    .color(tokens.danger)
                    .into(),
            };
        sec_col = sec_col.push(totp_block);
    }

    sec_col = sec_col.push(hairline(tokens)).push(backup_codes_panel(
        &backup_codes_key,
        backup_codes,
        backup_codes_input,
        pending_confirm,
        active_copied_id,
        lang,
        tokens,
    ));

    let sec_card = container(sec_col)
        .padding(Padding::from([14, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    let mut body = column![].spacing(12);
    if show_back_btn {
        body = body.push(
            row![
                button(
                    row![
                        icon(Icon::ArrowLeft, 14.0, tokens.text_muted),
                        t(lang, Key::Back).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::BackToLoginsList)
                .padding(Padding::from([6, 10]))
                .style(ghost_btn(tokens)),
                space::horizontal(),
            ]
            .align_y(Alignment::Center),
        );
    }
    if let Some(imp) = pending_import {
        body = body.push(import_preview_bar(imp, payload, lang, tokens));
    }
    body = body.push(hero_card).push(creds_card);

    // 4. Contact & Notes Card (shown if phone or notes present); laid out beside 2FA on wide screens
    if !entry.phone.is_empty() || !entry.notes.is_empty() {
        let mut contact_col = column![
            row![
                icon(Icon::Notes, 13.0, tokens.accent),
                t(lang, Key::ContactNotesSection)
                    .size(sz(12.0))
                    .color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if !entry.phone.is_empty() {
            let (country_opt, digits) = split_phone_dial_opt(&entry.phone);
            let (leading_icon, display_phone): (Element<'a, Message>, String) =
                match country_opt {
                    Some(country) if !digits.is_empty() => (
                        flag_icon(country.code, 22.0),
                        format!("{} {digits}", country.dial),
                    ),
                    _ => (
                        icon(Icon::Phone, 16.0, tokens.text_muted),
                        entry.phone.clone(),
                    ),
                };
            let copy_id = format!("detail:phone:{service}");
            contact_col = contact_col.push(
                container(
                    row![
                        leading_icon,
                        column![
                            t(lang, Key::Phone).size(sz(11.0)).color(tokens.text_muted),
                            txt(display_phone).size(sz(14.0)).font(mono),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        copy_btn_ghost(
                            &copy_id,
                            active_copied_id,
                            true,
                            Message::CopySecret {
                                label: format!("{service} phone"),
                                value: entry.phone.clone(),
                                copy_id: Some(copy_id.clone()),
                            },
                            lang,
                            tokens,
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([10, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
        }

        if !entry.notes.is_empty() {
            contact_col = contact_col.push(
                container(
                    column![
                        t(lang, Key::Notes).size(sz(11.0)).color(tokens.text_muted),
                        txt_lang(entry.notes.as_str(), lang).size(sz(13.0)),
                    ]
                    .spacing(4),
                )
                .padding(Padding::from([10, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
        }

        let contact_card = container(contact_col)
            .padding(Padding::from([16, 18]))
            .width(Length::Fill)
            .style(glass_card_style(tokens));

        if is_wide_detail {
            body = body.push(row![sec_card, contact_card].spacing(14).width(Length::Fill));
        } else {
            body = body.push(sec_card).push(contact_card);
        }
    } else {
        body = body.push(sec_card);
    }

    body.into()
}

fn backup_code_row<'a>(
    service: &str,
    idx: usize,
    code: String,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let code_txt = if code.is_ascii() {
        txt(code.clone())
            .size(13)
            .font(active_mono_font())
            .width(Length::Fill)
    } else {
        txt(code.clone()).size(13).width(Length::Fill)
    };
    let is_confirming = matches!(
        pending_confirm,
        Some(PendingConfirm::DeleteBackupCode(s, i)) if s == service && *i == idx
    );
    let copy_id = format!("bcode:{service}:{idx}");
    let mut r = row![
        code_txt,
        copy_btn_ghost(
            &copy_id,
            active_copied_id,
            true,
            Message::CopySecret {
                label: format!("{service} code"),
                value: code,
                copy_id: Some(copy_id.clone()),
            },
            lang,
            tokens,
        ),
        button(t(lang, Key::MarkUsed).size(11))
            .on_press(Message::UseBackupCode {
                service: service.to_string(),
                index: idx,
            })
            .padding(Padding::from([5, 9]))
            .style(secondary_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if is_confirming {
        r = r
            .push(
                button(t(lang, Key::ConfirmDelete).size(11))
                    .on_press(Message::RemoveBackupCode {
                        service: service.to_string(),
                        index: idx,
                    })
                    .padding(Padding::from([4, 8]))
                    .style(ghost_danger_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Cancel).size(11))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([4, 8]))
                    .style(ghost_btn(tokens)),
            );
    } else {
        r = r.push(
            button(icon(Icon::Trash, 12.0, tokens.danger))
                .on_press(Message::RequestConfirm(PendingConfirm::DeleteBackupCode(
                    service.to_string(),
                    idx,
                )))
                .padding(Padding::from([4, 6]))
                .style(ghost_danger_btn(tokens)),
        );
    }

    r.into()
}

fn backup_codes_panel<'a>(
    service: &str,
    codes: Vec<String>,
    codes_input: &'a str,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let count = codes.len();
    let mut col = column![row![
        t(lang, Key::BackupCodes).size(12).color(tokens.text_muted),
        space::horizontal(),
        button(
            row![
                icon(Icon::Upload, 12.0, tokens.text_muted),
                t(lang, Key::ImportTxt).size(11),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickBackupCodesTxt)
        .padding(Padding::from([3, 8]))
        .style(ghost_btn(tokens)),
        txt(count.to_string()).size(11).color(tokens.text_muted),
    ]
    .spacing(8)
    .align_y(Alignment::Center)]
    .spacing(8);

    if codes.is_empty() {
        col = col.push(t(lang, Key::NoBackupCodes).size(12).color(tokens.text_muted));
    } else {
        for (idx, code) in codes.into_iter().enumerate() {
            col = col.push(backup_code_row(
                service,
                idx,
                code,
                pending_confirm,
                active_copied_id,
                lang,
                tokens,
            ));
        }
    }

    col = col.push(
        row![
            input(tr(lang, Key::PasteCodesPlaceholder), codes_input, lang)
                .on_input(Message::BackupCodesInputChanged)
                .on_submit(Message::AddBackupCodes(service.to_string()))
                .padding(Padding::from([7, 10]))
                .style(input_style(tokens))
                .width(Length::Fill),
            button(t(lang, Key::AddCodes).size(11))
                .on_press(Message::AddBackupCodes(service.to_string()))
                .padding(Padding::from([7, 12]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );

    col.into()
}

#[allow(clippy::too_many_arguments)]
fn editor_panel<'a>(
    ed: &'a EditorState,
    payload: &'a VaultPayload,
    passgen: &'a PasswordGenConfig,
    reveal_editor_password: bool,
    now_unix: u64,
    strength_fill: f32,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let title_key = if ed.original_service.is_some() {
        Key::EditLogin
    } else {
        Key::AddLogin
    };

    let email_invalid = !ed.email.trim().is_empty() && !vault::is_valid_email(&ed.email);
    let totp_invalid = !ed.totp_secret.trim().is_empty()
        && totp::generate_totp_at(&ed.totp_secret, now_unix).is_err();
    let strength = evaluate_strength(&ed.password);
    let (strength_color, strength_ratio) = strength_visual(strength.tier, tokens);

    let save_btn = if saving || email_invalid || totp_invalid || ed.service.trim().is_empty() {
        button(t(lang, if saving { Key::Saving } else { Key::Save }).size(13))
            .padding(Padding::from([8, 18]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Save).size(13))
            .on_press(Message::SaveEntry)
            .padding(Padding::from([8, 18]))
            .style(primary_btn(tokens))
    };

    // Live colored avatar preview for Service header
    let preview_name = if ed.service.trim().is_empty() {
        "N"
    } else {
        ed.service.trim()
    };
    let av_color = avatar_color_for_tokens(preview_name, tokens);
    let initial = preview_name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let avatar = container(txt(initial).size(20).color(av_color))
        .width(Length::Fixed(46.0))
        .height(Length::Fixed(46.0))
        .center_x(Length::Fixed(46.0))
        .center_y(Length::Fixed(46.0))
        .style(avatar_style(av_color));

    // Categories dropdown (choices, NOT free-text) + inline "+ New"
    let uncat_label = tr(lang, Key::Uncategorized).to_string();
    let mut cat_options: Vec<String> = vec![uncat_label.clone()];
    for c in payload.all_categories() {
        if !cat_options.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
            cat_options.push(c);
        }
    }
    if !ed.section.trim().is_empty()
        && !cat_options
            .iter()
            .any(|x| x.eq_ignore_ascii_case(ed.section.trim()))
    {
        cat_options.push(ed.section.trim().to_string());
    }
    let selected_cat = if ed.section.trim().is_empty() {
        uncat_label.clone()
    } else {
        ed.section.trim().to_string()
    };
    let uncat_for_cb = uncat_label;
    let cat_picker = pick_list(cat_options, Some(selected_cat), move |picked| {
        if picked == uncat_for_cb {
            Message::EditorSectionChanged(String::new())
        } else {
            Message::EditorSectionChanged(picked)
        }
    })
    .text_size(12)
    .text_shaping(text::Shaping::Advanced)
    .padding(Padding::from([8, 10]))
    .width(Length::FillPortion(3))
    .style(pick_list_style(tokens))
    .menu_style(menu_style(tokens));

    let service_card = container(
        column![
            row![
                avatar,
                column![
                    t(lang, Key::ServiceName).size(11).color(tokens.text_muted),
                    input("GitHub", &ed.service, lang)
                        .on_input(Message::EditorServiceChanged)
                        .padding(Padding::from([9, 12]))
                        .size(15)
                        .style(input_style(tokens)),
                ]
                .spacing(4)
                .width(Length::Fill),
                button(icon(
                    if ed.starred {
                        Icon::StarFilled
                    } else {
                        Icon::Star
                    },
                    18.0,
                    if ed.starred {
                        tokens.warning
                    } else {
                        tokens.text_muted
                    },
                ))
                .on_press(Message::EditorStarredChanged(!ed.starred))
                .padding(Padding::from([10, 10]))
                .style(ghost_btn(tokens)),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            row![
                icon(Icon::Tag, 14.0, tokens.text_muted),
                cat_picker,
                input(
                    tr(lang, Key::NewCategoryPlaceholder),
                    &ed.new_category_input,
                    lang
                )
                .on_input(Message::EditorNewCategoryChanged)
                .on_submit(Message::EditorAddNewCategory)
                .padding(Padding::from([8, 10]))
                .style(input_style(tokens))
                .width(Length::FillPortion(2)),
                button(
                    row![
                        icon(Icon::Plus, 12.0, tokens.text),
                        t(lang, Key::AddCategory).size(11),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::EditorAddNewCategory)
                .padding(Padding::from([8, 10]))
                .style(secondary_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(Padding::from([14, 16]))
    .width(Length::Fill)
    .style(glass_card_style(tokens));

    // Credentials Card (validated Email + optional Username + Password + expandable Generator)
    let mut email_col = column![
        row![
            icon(Icon::Mail, 13.0, tokens.text_muted),
            t(lang, Key::EmailLabel).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        input("name@domain.tld", &ed.email, lang)
            .on_input(Message::EditorEmailChanged)
            .padding(8)
            .style(input_style(tokens)),
    ]
    .spacing(4)
    .align_x(lang.col_align());
    if email_invalid {
        email_col = email_col.push(t(lang, Key::ErrInvalidEmail).size(11).color(tokens.danger));
    }

    let username_col = column![
        row![
            icon(Icon::User, 13.0, tokens.text_muted),
            t(lang, Key::UsernameLabel)
                .size(11)
                .color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        input("@handle", &ed.username, lang)
            .on_input(Message::EditorUsernameChanged)
            .padding(8)
            .style(input_style(tokens)),
    ]
    .spacing(4)
    .align_x(lang.col_align());

    let mut creds_col = column![
        row![email_col.width(Length::Fill), username_col.width(Length::Fill)].spacing(10),
        row![
            icon(Icon::Lock, 13.0, tokens.text_muted),
            t(lang, Key::Password).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            input("••••••••", &ed.password, lang)
                .on_input(Message::EditorPasswordChanged)
                .secure(!reveal_editor_password)
                .font(mono)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(icon(
                if reveal_editor_password {
                    Icon::EyeOff
                } else {
                    Icon::Eye
                },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(
                PasswordField::LoginEditor
            ))
            .padding(Padding::from([8, 10]))
            .style(ghost_btn(tokens)),
            button(
                row![
                    icon(
                        Icon::Key,
                        13.0,
                        if passgen.expanded_login {
                            tokens.accent_text
                        } else {
                            tokens.text
                        },
                    ),
                    t(lang, Key::PasswordGenerator).size(11),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::TogglePassgenPanel { for_master: false })
            .padding(Padding::from([8, 12]))
            .style(if passgen.expanded_login {
                primary_btn(tokens)
            } else {
                secondary_btn(tokens)
            }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .align_x(lang.col_align());

    if !ed.password.is_empty() {
        let smooth_ratio = if strength_fill > 0.01 {
            strength_fill
        } else {
            strength_ratio
        };
        creds_col = creds_col.push(
            row![
                progress_bar(0.0..=1.0, smooth_ratio)
                    .girth(3.5)
                    .style(progress_style(tokens, strength_color)),
                txt(format!(
                    "{} · {:.0}b",
                    strength_tier_label(strength.tier, lang),
                    strength.entropy_bits
                ))
                .size(11)
                .color(strength_color),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    if passgen.expanded_login {
        creds_col = creds_col.push(password_generator_panel(passgen, false, lang, tokens));
    }

    let creds_card = container(creds_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    // 2FA / TOTP Card with live 6-digit preview when valid
    let mut totp_col = column![
        row![
            icon(Icon::ClockOtp, 13.0, tokens.text_muted),
            t(lang, Key::TotpSecret).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        input("JBSWY3DPEHPK3PXP", &ed.totp_secret, lang)
            .on_input(Message::EditorTotpChanged)
            .font(mono)
            .padding(8)
            .style(input_style(tokens)),
    ]
    .spacing(6)
    .align_x(lang.col_align());

    if !ed.totp_secret.trim().is_empty() {
        match totp::generate_totp_at(&ed.totp_secret, now_unix) {
            Ok(code) => {
                let bar_color = if code.remaining_secs <= 5 {
                    tokens.danger
                } else {
                    tokens.success
                };
                totp_col = totp_col.push(
                    row![
                        icon(Icon::Check, 13.0, tokens.success),
                        t(lang, Key::LivePreview).size(11).color(tokens.text_muted),
                        txt(format_totp_code(&code.code))
                            .size(16)
                            .font(mono)
                            .color(tokens.success),
                        badge(
                            format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                            bar_color
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
            Err(_) => {
                totp_col =
                    totp_col.push(t(lang, Key::InvalidSecret).size(11).color(tokens.danger));
            }
        }
    }

    let totp_card = container(totp_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    // Contact & Notes Card (Searchable World Country Picker + SVG Flags + digits-only Phone + text_editor)
    let trigger_content: Element<'a, Message> = if ed.phone_country.trim().is_empty() {
        row![
            icon(Icon::Globe, 15.0, tokens.text_muted),
            txt("—").size(12),
            icon(Icon::ChevronDown, 12.0, tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        let active_country = *country_by_code(&ed.phone_country);
        row![
            flag_icon(active_country.code, 22.0),
            txt(format!("{} {}", active_country.code, active_country.dial)).size(12),
            icon(Icon::ChevronDown, 12.0, tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    };
    let country_trigger = button(trigger_content)
        .on_press(Message::TogglePhoneCountryPicker)
        .padding(Padding::from([8, 10]))
        .style(secondary_btn(tokens));

    let notes_editor = text_editor(&ed.notes_content)
        .placeholder(tr(lang, Key::Notes))
        .on_action(Message::EditorNotesAction)
        .height(Length::Fixed(104.0))
        .padding(10)
        .style(text_editor_style(tokens));

    let mut contact_col = column![
        row![
            icon(Icon::Phone, 13.0, tokens.text_muted),
            t(lang, Key::Phone).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            country_trigger,
            input("123 456 7890", &ed.phone_digits, lang)
                .on_input(Message::EditorPhoneDigitsChanged)
                .font(mono)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .align_x(lang.col_align());

    if ed.phone_picker_open {
        let filtered = filter_countries(&ed.phone_country_query);
        let mut country_rows = column![].spacing(2);
        if ed.phone_country_query.trim().is_empty() {
            let no_cc_selected = ed.phone_country.trim().is_empty();
            let no_cc_label = match lang {
                Lang::En => "No country code",
                Lang::Ar => "بدون رمز دولة",
            };
            country_rows = country_rows.push(
                button(
                    row![
                        icon(Icon::Globe, 15.0, tokens.text_muted),
                        txt_lang(no_cc_label, lang).size(12).width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::EditorPhoneCountryChanged(String::new()))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(flat_row_btn(tokens, no_cc_selected)),
            );
        }
        for c in filtered {
            let selected = c.code.eq_ignore_ascii_case(&ed.phone_country);
            country_rows = country_rows.push(
                button(
                    row![
                        flag_icon(c.code, 20.0),
                        txt(c.to_string()).size(12).width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::EditorPhoneCountryChanged(c.code.to_string()))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(flat_row_btn(tokens, selected)),
            );
        }

        let picker_popup = container(
            column![
                row![
                    icon(Icon::Search, 13.0, tokens.text_muted),
                    input(
                        tr(lang, Key::SearchCountryPlaceholder),
                        &ed.phone_country_query,
                        lang
                    )
                    .on_input(Message::EditorPhoneCountryQueryChanged)
                    .padding(Padding::from([6, 8]))
                    .style(input_style(tokens))
                    .width(Length::Fill),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scrollable(country_rows)
                    .width(Length::Fill)
                    .height(Length::Fixed(185.0)),
            ]
            .spacing(6),
        )
        .padding(Padding::from([8, 10]))
        .width(Length::Fill)
        .style(subtle_tile_style(tokens));

        contact_col = contact_col.push(picker_popup);
    }

    contact_col = contact_col
        .push(
            row![
                icon(Icon::Notes, 13.0, tokens.text_muted),
                t(lang, Key::Notes).size(11).color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .push(notes_editor);

    let contact_card = container(contact_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    column![
        row![
            button(
                row![
                    icon(Icon::ArrowLeft, 14.0, tokens.text_muted),
                    t(lang, Key::Back).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::CancelEdit)
            .padding(Padding::from([6, 10]))
            .style(ghost_btn(tokens)),
            space::horizontal(),
            t(lang, title_key).size(18),
        ]
        .align_y(Alignment::Center),
        service_card,
        creds_card,
        totp_card,
        contact_card,
        row![space::horizontal(), save_btn],
    ]
    .spacing(12)
    .into()
}

#[allow(clippy::too_many_arguments)]
pub fn totp_view<'a>(
    payload: &'a VaultPayload,
    sub_tab: TotpSubTab,
    search_query: &'a str,
    now_unix: u64,
    now_subsec: f64,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    backup_codes_service: &'a str,
    backup_codes_input: &'a str,
    attach_targets: &'a HashMap<String, String>,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let q = search_query.trim().to_lowercase();
    let mut totp_entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(name, e)| {
            !e.totp_secret.trim().is_empty()
                && (q.is_empty()
                    || name.to_lowercase().contains(&q)
                    || e.email.to_lowercase().contains(&q)
                    || e.username.to_lowercase().contains(&q))
        })
        .collect();
    totp_entries.sort_by_key(|(k, _)| k.to_lowercase());

    let all_groups: Vec<(String, Vec<String>, Option<String>)> = payload
        .all_backup_code_groups()
        .into_iter()
        .filter(|(group_key, _, matched)| {
            q.is_empty()
                || group_key.to_lowercase().contains(&q)
                || matched
                    .as_deref()
                    .map(|m| m.to_lowercase().contains(&q))
                    .unwrap_or(false)
        })
        .collect();

    let live_btn = button(
        row![
            t(lang, Key::Live2fa).size(12),
            txt(format!("({})", totp_entries.len()))
                .size(11)
                .color(if sub_tab == TotpSubTab::Live2fa {
                    tokens.accent_text
                } else {
                    tokens.text_muted
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::SelectTotpSubTab(TotpSubTab::Live2fa))
    .padding(Padding::from([7, 12]))
    .style(if sub_tab == TotpSubTab::Live2fa {
        primary_btn(tokens)
    } else {
        ghost_btn(tokens)
    });

    let codes_btn = button(
        row![
            t(lang, Key::BackupCodes).size(12),
            txt(format!("({})", all_groups.len()))
                .size(11)
                .color(if sub_tab == TotpSubTab::BackupCodes {
                    tokens.accent_text
                } else {
                    tokens.text_muted
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::SelectTotpSubTab(TotpSubTab::BackupCodes))
    .padding(Padding::from([7, 12]))
    .style(if sub_tab == TotpSubTab::BackupCodes {
        primary_btn(tokens)
    } else {
        ghost_btn(tokens)
    });

    let mut totp_search_row = row![
        icon(Icon::Search, 13.0, tokens.text_muted),
        input(tr(lang, Key::SearchPlaceholder), search_query, lang)
            .id(iced::widget::Id::new(crate::TOTP_SEARCH_ID))
            .on_input(Message::TotpSearchChanged)
            .padding(Padding::from([7, 10]))
            .style(input_style(tokens))
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center);
    if !search_query.is_empty() {
        totp_search_row = totp_search_row.push(
            button(t(lang, Key::Clear).size(11))
                .on_press(Message::TotpSearchChanged(String::new()))
                .padding(Padding::from([6, 9]))
                .style(ghost_btn(tokens)),
        );
    } else {
        totp_search_row = totp_search_row.push(kbd_hint("Ctrl+K", tokens));
    }

    let mut content = column![
        row![
            live_btn,
            codes_btn,
            space::horizontal(),
            button(
                row![
                    icon(Icon::Upload, 13.0, tokens.text_muted),
                    t(lang, Key::ImportTxt).size(12),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::PickBackupCodesTxt)
            .padding(Padding::from([6, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        totp_search_row,
    ]
    .spacing(12);

    if let Some(imp) = pending_import {
        content = content.push(import_preview_bar(imp, payload, lang, tokens));
    }

    content = content.push(hairline(tokens));

    match sub_tab {
        TotpSubTab::Live2fa => {
            if totp_entries.is_empty() {
                content = content.push(empty_state_card(
                    Icon::ClockOtp,
                    tr(lang, Key::NoTotpEntries),
                    tr(lang, Key::EmptyTotpHint),
                    None,
                    tokens,
                ));
            } else {
                for pair in totp_entries.chunks(2) {
                    let left_cell = totp_tile(
                        pair[0].0,
                        pair[0].1,
                        now_unix,
                        now_subsec,
                        active_copied_id,
                        lang,
                        tokens,
                    );
                    let right_cell: Element<'a, Message> = if pair.len() == 2 {
                        totp_tile(
                            pair[1].0,
                            pair[1].1,
                            now_unix,
                            now_subsec,
                            active_copied_id,
                            lang,
                            tokens,
                        )
                    } else {
                        Space::new().width(Length::Fill).into()
                    };
                    content =
                        content.push(row![left_cell, right_cell].spacing(12).width(Length::Fill));
                }
            }
        }
        TotpSubTab::BackupCodes => {
            let mut codes_section = column![
                row![
                    input(tr(lang, Key::ServiceName), backup_codes_service, lang)
                        .on_input(Message::TotpCodesServiceChanged)
                        .on_submit(Message::AddBackupCodesFromTotpTab)
                        .padding(Padding::from([7, 10]))
                        .style(input_style(tokens))
                        .width(Length::Fixed(180.0)),
                    input(tr(lang, Key::PasteCodesPlaceholder), backup_codes_input, lang)
                        .on_input(Message::BackupCodesInputChanged)
                        .on_submit(Message::AddBackupCodesFromTotpTab)
                        .padding(Padding::from([7, 10]))
                        .style(input_style(tokens))
                        .width(Length::Fill),
                    button(t(lang, Key::AddCodes).size(12))
                        .on_press(Message::AddBackupCodesFromTotpTab)
                        .padding(Padding::from([7, 12]))
                        .style(secondary_btn(tokens)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(10);

            if all_groups.is_empty() {
                codes_section = codes_section.push(
                    container(t(lang, Key::NoBackupCodes).size(12).color(tokens.text_muted))
                        .padding(Padding::from([16, 0])),
                );
            } else {
                let mut all_logins: Vec<String> = payload.vault.keys().cloned().collect();
                all_logins.sort_by_key(|k| k.to_lowercase());

                for (group_key, codes, matched_login) in all_groups {
                    let count_str = codes.len().to_string();
                    let mut hdr = row![txt_lang(group_key.clone(), lang).size(14)]
                        .spacing(8)
                        .align_y(Alignment::Center);

                    match &matched_login {
                        Some(login) if login != &group_key => {
                            hdr = hdr.push(
                                container(
                                    row![
                                        icon(Icon::LinkArrow, 11.0, tokens.accent),
                                        txt(login.clone()).size(11).color(tokens.accent),
                                    ]
                                    .spacing(4)
                                    .align_y(Alignment::Center),
                                )
                                .padding(Padding::from([2, 8]))
                                .style(crate::theme::pill_style(tokens.accent)),
                            );
                        }
                        Some(_) => {}
                        None => {
                            hdr = hdr.push(badge(tr(lang, Key::Unmatched), tokens.warning));
                        }
                    }

                    hdr = hdr.push(space::horizontal());

                    if matched_login.is_none() && !all_logins.is_empty() {
                        let picked = attach_targets.get(&group_key).cloned();
                        let g_for_pick = group_key.clone();
                        let picker = pick_list(
                            all_logins.clone(),
                            picked.clone(),
                            move |target| Message::BackupGroupAttachTargetChanged {
                                group: g_for_pick.clone(),
                                target,
                            },
                        )
                        .placeholder(tr(lang, Key::AttachToLogin))
                        .text_size(11)
                        .text_shaping(text::Shaping::Advanced)
                        .padding(Padding::from([5, 8]))
                        .width(Length::Fixed(165.0))
                        .style(pick_list_style(tokens))
                        .menu_style(menu_style(tokens));

                        let mut attach_btn = button(t(lang, Key::Attach).size(11))
                            .padding(Padding::from([5, 10]))
                            .style(secondary_btn(tokens));
                        if let Some(target_login) = picked {
                            attach_btn = attach_btn.on_press(Message::AttachBackupGroup {
                                from_key: group_key.clone(),
                                to_login: target_login,
                            });
                        }
                        hdr = hdr.push(picker).push(attach_btn);
                    }

                    hdr = hdr.push(txt(count_str).size(11).color(tokens.text_muted));

                    let mut svc_col = column![hdr].spacing(6);
                    for (idx, code) in codes.into_iter().enumerate() {
                        svc_col = svc_col.push(backup_code_row(
                            &group_key,
                            idx,
                            code,
                            pending_confirm,
                            active_copied_id,
                            lang,
                            tokens,
                        ));
                    }
                    codes_section = codes_section.push(
                        container(svc_col)
                            .padding(Padding::from([12, 14]))
                            .width(Length::Fill)
                            .style(glass_card_style(tokens)),
                    );
                }
            }
            content = content.push(codes_section);
        }
    }

    scrollable(animated_detail_sheet(content, 960.0, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn totp_tile<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    now_unix: u64,
    now_subsec: f64,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    match totp::generate_totp_at(&entry.totp_secret, now_unix) {
        Ok(code) => {
            let rem_f32 = totp_subsec_remaining(code.period, now_subsec);
            let ratio = (rem_f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
            let bar_color = totp_countdown_color(rem_f32, tokens);
            let formatted = format_totp_code(&code.code);
            let email = if !entry.email.is_empty() {
                entry.email.as_str()
            } else if !entry.username.is_empty() {
                entry.username.as_str()
            } else {
                "—"
            };
            let copy_id = format!("totp:{service}");

            container(
                column![
                    row![
                        column![
                            txt_lang(service, lang).size(14),
                            txt_lang(email, lang).size(11).color(tokens.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        badge(
                            format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                            bar_color,
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        txt(formatted).size(24).font(mono).color(tokens.text),
                        space::horizontal(),
                        copy_btn_secondary(
                            &copy_id,
                            active_copied_id,
                            true,
                            Message::CopySecret {
                                label: format!("{service} 2FA"),
                                value: code.code,
                                copy_id: Some(copy_id.clone()),
                            },
                            lang,
                            tokens,
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    progress_bar(0.0..=1.0, ratio)
                        .girth(3.5)
                        .style(progress_style(tokens, bar_color)),
                ]
                .spacing(9),
            )
            .padding(Padding::from([14, 16]))
            .width(Length::Fill)
            .style(glass_card_style(tokens))
            .into()
        }
        Err(_) => container(
            row![
                txt_lang(service, lang).size(14).width(Length::Fill),
                t(lang, Key::InvalidSecret).size(11).color(tokens.danger),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([12, 14]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into(),
    }
}

pub fn strength_tier_label(tier: StrengthTier, lang: Lang) -> &'static str {
    let key = match tier {
        StrengthTier::VeryWeak => Key::StrengthVeryWeak,
        StrengthTier::Weak => Key::StrengthWeak,
        StrengthTier::Fair => Key::StrengthFair,
        StrengthTier::Strong => Key::StrengthStrong,
        StrengthTier::VeryStrong => Key::StrengthVeryStrong,
    };
    tr(lang, key)
}

pub fn strength_visual(tier: StrengthTier, tokens: ThemeTokens) -> (Color, f32) {
    match tier {
        StrengthTier::VeryWeak => (tokens.danger, 0.18),
        StrengthTier::Weak => (tokens.danger, 0.36),
        StrengthTier::Fair => (tokens.warning, 0.58),
        StrengthTier::Strong => (tokens.success, 0.80),
        StrengthTier::VeryStrong => (tokens.success, 1.0),
    }
}
