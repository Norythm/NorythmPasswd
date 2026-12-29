use std::collections::BTreeSet;

use iced::widget::{
    button, checkbox, column, container, pick_list, progress_bar, row, scrollable, space, text,
    Space,
};
use iced::{Alignment, Element, Font, Length, Padding};
use masterpasswd_core::passgen::{evaluate_strength, StrengthTier};
use masterpasswd_core::totp;
use masterpasswd_core::vault::{VaultEntry, VaultPayload};

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    flat_row_btn, ghost_btn, ghost_danger_btn, input_style, list_pane_style, menu_style,
    pick_list_style, primary_btn, progress_style, secondary_btn, subtle_tile_style, ThemeTokens,
};
use crate::views::{badge, centered_sheet, format_totp_code, hairline, v_hairline};
use crate::{EditorState, Message};

#[allow(clippy::too_many_arguments)]
pub fn logins_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    selected_section: Option<&'a str>,
    selected_service: Option<&'a str>,
    reveal_password: bool,
    editor: Option<&'a EditorState>,
    backup_codes_input: &'a str,
    now_unix: u64,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut sections_set: BTreeSet<String> = BTreeSet::new();
    for entry in payload.vault.values() {
        let sec = if entry.section.trim().is_empty() {
            "Uncategorized".to_string()
        } else {
            entry.section.trim().to_string()
        };
        sections_set.insert(sec);
    }

    let all_label = tr(lang, Key::AllSections).to_string();
    let mut section_options: Vec<String> = Vec::with_capacity(sections_set.len() + 1);
    section_options.push(all_label.clone());
    section_options.extend(sections_set);

    let active_option = selected_section
        .map(|s| s.to_string())
        .unwrap_or_else(|| all_label.clone());

    let all_for_cb = all_label;
    let section_picker = pick_list(section_options, Some(active_option), move |picked| {
        if picked == all_for_cb {
            Message::SelectSection(None)
        } else {
            Message::SelectSection(Some(picked))
        }
    })
    .text_size(12)
    .text_shaping(text::Shaping::Advanced)
    .padding(Padding::from([7, 10]))
    .width(Length::Fill)
    .style(pick_list_style(tokens))
    .menu_style(menu_style(tokens));

    let search_bar = row![
        icon(Icon::Search, 14.0, tokens.text_muted),
        input(tr(lang, Key::SearchPlaceholder), search_query, lang)
            .on_input(Message::SearchChanged)
            .padding(Padding::from([7, 10]))
            .style(input_style(tokens))
            .width(Length::Fill),
        button(icon(Icon::Plus, 15.0, tokens.accent_text))
            .on_press(Message::StartAddEntry)
            .padding(Padding::from([8, 10]))
            .style(primary_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let q = search_query.trim().to_lowercase();
    let mut entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(name, entry)| {
            let entry_sec = if entry.section.trim().is_empty() {
                "Uncategorized"
            } else {
                entry.section.trim()
            };
            let matches_sec = selected_section.map(|s| s == entry_sec).unwrap_or(true);
            let matches_q = q.is_empty()
                || name.to_lowercase().contains(&q)
                || entry.email.to_lowercase().contains(&q)
                || entry_sec.to_lowercase().contains(&q);
            matches_sec && matches_q
        })
        .collect();

    entries.sort_by(|a, b| {
        b.1.starred
            .cmp(&a.1.starred)
            .then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))
    });

    // Flat borderless account rows separated by subtle spacing & hairlines
    let mut list_col = column![].spacing(2).padding(Padding::from([4, 8]));
    if entries.is_empty() {
        list_col = list_col.push(
            container(t(lang, Key::NoMatches).size(13).color(tokens.text_muted)).padding(14),
        );
    } else {
        let total = entries.len();
        for (idx, (name, entry)) in entries.into_iter().enumerate() {
            let is_selected = selected_service == Some(name.as_str()) && editor.is_none();
            let star_prefix = if entry.starred { "★ " } else { "" };
            let subtitle = if entry.email.is_empty() {
                "—"
            } else {
                entry.email.as_str()
            };
            let has_totp = !entry.totp_secret.trim().is_empty();

            let mut top_row = row![
                txt_lang(format!("{star_prefix}{name}"), lang).size(13),
                space::horizontal(),
            ]
            .spacing(6)
            .align_y(Alignment::Center);

            if has_totp {
                top_row = top_row.push(
                    txt("2FA")
                        .size(10)
                        .color(if is_selected {
                            tokens.accent
                        } else {
                            tokens.success
                        }),
                );
            }

            let item_content = column![
                top_row,
                txt_lang(subtitle, lang).size(11).color(tokens.text_muted),
            ]
            .spacing(2);

            list_col = list_col.push(
                button(item_content)
                    .on_press(Message::SelectService(name.clone()))
                    .width(Length::Fill)
                    .padding(Padding::from([8, 10]))
                    .style(flat_row_btn(tokens, is_selected)),
            );

            if idx + 1 < total {
                list_col = list_col.push(
                    container(hairline(tokens)).padding(Padding::from([0, 8])),
                );
            }
        }
    }

    let middle_header = container(column![search_bar, section_picker].spacing(8))
        .padding(Padding::from([12, 10]));

    let middle_pane = container(
        column![
            middle_header,
            hairline(tokens),
            scrollable(list_col).height(Length::Fill),
        ]
        .height(Length::Fill),
    )
    .width(Length::Fixed(280.0))
    .height(Length::Fill)
    .style(list_pane_style(tokens));

    let right_pane: Element<'a, Message> = if let Some(ed) = editor {
        centered_sheet(editor_panel(ed, saving, lang, tokens), 740.0)
    } else if let Some(svc) = selected_service {
        if let Some(entry) = payload.vault.get(svc) {
            centered_sheet(
                detail_panel(
                    svc,
                    entry,
                    payload.backups.get(svc),
                    backup_codes_input,
                    reveal_password,
                    now_unix,
                    lang,
                    tokens,
                ),
                740.0,
            )
        } else {
            empty_detail_panel(lang, tokens)
        }
    } else {
        empty_detail_panel(lang, tokens)
    };

    let right_container = scrollable(right_pane)
        .width(Length::Fill)
        .height(Length::Fill);

    row![middle_pane, v_hairline(tokens), right_container]
        .height(Length::Fill)
        .into()
}

fn empty_detail_panel<'a>(lang: Lang, tokens: ThemeTokens) -> Element<'a, Message> {
    container(
        column![
            icon(Icon::Key, 26.0, tokens.text_muted),
            t(lang, Key::SelectEntry).size(14).color(tokens.text_muted),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .height(Length::Shrink)
    .padding(Padding::from([96, 16]))
    .center_x(Length::Fill)
    .into()
}

#[allow(clippy::too_many_arguments)]
fn detail_panel<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    backup_codes: Option<&'a Vec<String>>,
    backup_codes_input: &'a str,
    reveal_password: bool,
    now_unix: u64,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let section = if entry.section.trim().is_empty() {
        tr(lang, Key::Uncategorized)
    } else {
        entry.section.trim()
    };

    let header = row![
        column![
            txt_lang(service, lang).size(24),
            txt_lang(section, lang).size(12).color(tokens.text_muted),
        ]
        .spacing(2)
        .align_x(lang.col_align()),
        space::horizontal(),
        button(t(lang, Key::Edit).size(12))
            .on_press(Message::StartEditEntry(service.to_string()))
            .padding(Padding::from([6, 10]))
            .style(ghost_btn(tokens)),
        button(icon(Icon::Trash, 14.0, tokens.danger))
            .on_press(Message::DeleteEntry(service.to_string()))
            .padding(Padding::from([6, 8]))
            .style(ghost_danger_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Flat field row: Username / Email
    let email_row = container(
        row![
            column![
                t(lang, Key::UsernameEmail)
                    .size(11)
                    .color(tokens.text_muted),
                txt_lang(
                    if entry.email.is_empty() {
                        "—"
                    } else {
                        entry.email.as_str()
                    },
                    lang
                )
                .size(14),
            ]
            .spacing(3)
            .width(Length::Fill),
            button(
                row![
                    icon(Icon::Copy, 13.0, tokens.text_muted),
                    t(lang, Key::Copy).size(12)
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::CopySecret {
                label: service.to_string(),
                value: entry.email.clone(),
            })
            .padding(Padding::from([6, 8]))
            .style(ghost_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([12, 0]))
    .width(Length::Fill);

    // Flat field row: Password + subtle strength line
    let pw_display = if entry.password.is_empty() {
        "—".to_string()
    } else if reveal_password {
        entry.password.clone()
    } else {
        "•".repeat(entry.password.chars().count().clamp(8, 22))
    };

    let strength = evaluate_strength(&entry.password);
    let (strength_color, strength_ratio) = strength_visual(strength.tier, tokens);

    let pw_value_text = if reveal_password && entry.password.is_ascii() {
        txt(pw_display).size(14).font(Font::MONOSPACE)
    } else {
        txt_lang(pw_display, lang).size(14)
    };

    let password_row = container(
        column![
            row![
                column![
                    t(lang, Key::Password).size(11).color(tokens.text_muted),
                    pw_value_text,
                ]
                .spacing(3)
                .width(Length::Fill),
                button(
                    row![
                        icon(Icon::Eye, 13.0, tokens.text_muted),
                        t(lang, if reveal_password { Key::Hide } else { Key::Reveal }).size(12),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::ToggleRevealPassword)
                .padding(Padding::from([6, 8]))
                .style(ghost_btn(tokens)),
                button(
                    row![
                        icon(Icon::Copy, 13.0, tokens.accent),
                        t(lang, Key::Copy).size(12).color(tokens.accent),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::CopySecret {
                    label: service.to_string(),
                    value: entry.password.clone(),
                })
                .padding(Padding::from([6, 8]))
                .style(ghost_btn(tokens)),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
            row![
                progress_bar(0.0..=1.0, strength_ratio)
                    .girth(3.0)
                    .style(progress_style(tokens, strength_color)),
                txt(format!("{} · {:.0}b", strength.tier, strength.entropy_bits))
                    .size(11)
                    .color(strength_color),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding(Padding::from([12, 0]))
    .width(Length::Fill);

    let mut body = column![
        header,
        Space::new().height(6),
        hairline(tokens),
        email_row,
        hairline(tokens),
        password_row,
    ];

    if !entry.totp_secret.trim().is_empty() {
        let totp_block: Element<'a, Message> = match totp::generate_totp_at(&entry.totp_secret, now_unix) {
            Ok(code) => {
                let ratio = (code.remaining_secs as f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
                let bar_color = if code.remaining_secs <= 5 {
                    tokens.danger
                } else {
                    tokens.success
                };
                let formatted = format_totp_code(&code.code);
                container(
                    column![
                        row![
                            column![
                                txt("2FA / TOTP").size(11).color(tokens.text_muted),
                                txt(formatted)
                                    .size(22)
                                    .font(Font::MONOSPACE)
                                    .color(bar_color),
                            ]
                            .spacing(2),
                            space::horizontal(),
                            badge(
                                format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                                bar_color
                            ),
                            button(
                                row![
                                    icon(Icon::Copy, 13.0, tokens.accent),
                                    t(lang, Key::Copy).size(12).color(tokens.accent),
                                ]
                                .spacing(5)
                                .align_y(Alignment::Center),
                            )
                            .on_press(Message::CopySecret {
                                label: format!("{service} 2FA"),
                                value: code.code,
                            })
                            .padding(Padding::from([6, 8]))
                            .style(ghost_btn(tokens)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                        progress_bar(0.0..=1.0, ratio)
                            .girth(3.0)
                            .style(progress_style(tokens, bar_color)),
                    ]
                    .spacing(8),
                )
                .padding(Padding::from([12, 0]))
                .width(Length::Fill)
                .into()
            }
            Err(_) => container(
                row![
                    txt("2FA / TOTP").size(11).color(tokens.text_muted),
                    space::horizontal(),
                    badge(tr(lang, Key::InvalidSecret), tokens.danger),
                ]
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([12, 0]))
            .width(Length::Fill)
            .into(),
        };
        body = body.push(hairline(tokens)).push(totp_block);
    }

    if !entry.phone.is_empty() {
        body = body.push(hairline(tokens)).push(
            container(
                column![
                    t(lang, Key::Phone).size(11).color(tokens.text_muted),
                    txt_lang(entry.phone.as_str(), lang).size(14),
                ]
                .spacing(3),
            )
            .padding(Padding::from([12, 0]))
            .width(Length::Fill),
        );
    }

    if !entry.notes.is_empty() {
        body = body.push(hairline(tokens)).push(
            container(
                column![
                    t(lang, Key::Notes).size(11).color(tokens.text_muted),
                    txt_lang(entry.notes.as_str(), lang).size(14),
                ]
                .spacing(3),
            )
            .padding(Padding::from([12, 0]))
            .width(Length::Fill),
        );
    }

    // Flat hairline-separated Backup Codes section
    body = body.push(hairline(tokens)).push(backup_codes_panel(
        service,
        backup_codes,
        backup_codes_input,
        lang,
        tokens,
    ));

    if !entry.last_modified.is_empty() {
        body = body.push(hairline(tokens)).push(
            container(
                txt_lang(
                    format!("{}: {}", tr(lang, Key::LastModified), entry.last_modified),
                    lang,
                )
                .size(11)
                .color(tokens.text_muted),
            )
            .padding(Padding::from([10, 0])),
        );
    }

    body.into()
}

fn backup_codes_panel<'a>(
    service: &'a str,
    codes: Option<&'a Vec<String>>,
    codes_input: &'a str,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let count = codes.map(|c| c.len()).unwrap_or(0);
    let mut col = column![row![
        t(lang, Key::BackupCodes).size(12).color(tokens.text_muted),
        space::horizontal(),
        txt(count.to_string()).size(11).color(tokens.text_muted),
    ]
    .align_y(Alignment::Center)]
    .spacing(8);

    if let Some(list) = codes {
        if list.is_empty() {
            col = col.push(t(lang, Key::NoBackupCodes).size(12).color(tokens.text_muted));
        } else {
            for (idx, code) in list.iter().enumerate() {
                let code_txt = if code.is_ascii() {
                    txt(code).size(13).font(Font::MONOSPACE).width(Length::Fill)
                } else {
                    txt(code).size(13).width(Length::Fill)
                };
                col = col.push(
                    row![
                        code_txt,
                        button(t(lang, Key::MarkUsed).size(11))
                            .on_press(Message::UseBackupCode {
                                service: service.to_string(),
                                index: idx,
                            })
                            .padding(Padding::from([4, 8]))
                            .style(ghost_btn(tokens)),
                        button(icon(Icon::Trash, 12.0, tokens.danger))
                            .on_press(Message::RemoveBackupCode {
                                service: service.to_string(),
                                index: idx,
                            })
                            .padding(Padding::from([4, 6]))
                            .style(ghost_danger_btn(tokens)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
        }
    } else {
        col = col.push(t(lang, Key::NoBackupCodes).size(12).color(tokens.text_muted));
    }

    col = col.push(
        row![
            input(tr(lang, Key::PasteCodesPlaceholder), codes_input, lang)
                .on_input(Message::BackupCodesInputChanged)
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

    container(col)
        .padding(Padding::from([12, 0]))
        .width(Length::Fill)
        .into()
}

fn editor_panel<'a>(
    ed: &'a EditorState,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let title_key = if ed.original_service.is_some() {
        Key::EditLogin
    } else {
        Key::AddLogin
    };

    let strength = evaluate_strength(&ed.password);
    let (strength_color, strength_ratio) = strength_visual(strength.tier, tokens);

    let save_btn = if saving {
        button(t(lang, Key::Saving).size(13))
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Save).size(13))
            .on_press(Message::SaveEntry)
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    };

    column![
        row![
            t(lang, title_key).size(20),
            space::horizontal(),
            button(t(lang, Key::Cancel).size(12))
                .on_press(Message::CancelEdit)
                .padding(Padding::from([6, 12]))
                .style(ghost_btn(tokens)),
        ]
        .align_y(Alignment::Center),
        hairline(tokens),
        t(lang, Key::ServiceName).size(11).color(tokens.text_muted),
        input("GitHub", &ed.service, lang)
            .on_input(Message::EditorServiceChanged)
            .padding(8)
            .style(input_style(tokens)),
        t(lang, Key::UsernameEmail)
            .size(11)
            .color(tokens.text_muted),
        input("user@example.com", &ed.email, lang)
            .on_input(Message::EditorEmailChanged)
            .padding(8)
            .style(input_style(tokens)),
        t(lang, Key::Password).size(11).color(tokens.text_muted),
        row![
            input("••••••••", &ed.password, lang)
                .on_input(Message::EditorPasswordChanged)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(txt(format!("{} 20", tr(lang, Key::Generate))).size(11))
                .on_press(Message::GeneratePassword(20))
                .padding(Padding::from([8, 10]))
                .style(secondary_btn(tokens)),
            button(txt("32").size(11))
                .on_press(Message::GeneratePassword(32))
                .padding(Padding::from([8, 9]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6),
        row![
            progress_bar(0.0..=1.0, strength_ratio)
                .girth(3.0)
                .style(progress_style(tokens, strength_color)),
            txt(format!("{} · {:.0}b", strength.tier, strength.entropy_bits))
                .size(11)
                .color(strength_color),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        t(lang, Key::Section).size(11).color(tokens.text_muted),
        input("Work", &ed.section, lang)
            .on_input(Message::EditorSectionChanged)
            .padding(8)
            .style(input_style(tokens)),
        t(lang, Key::TotpSecret).size(11).color(tokens.text_muted),
        input("JBSWY3DPEHPK3PXP", &ed.totp_secret, lang)
            .on_input(Message::EditorTotpChanged)
            .padding(8)
            .style(input_style(tokens)),
        t(lang, Key::Phone).size(11).color(tokens.text_muted),
        input("+1 ...", &ed.phone, lang)
            .on_input(Message::EditorPhoneChanged)
            .padding(8)
            .style(input_style(tokens)),
        t(lang, Key::Notes).size(11).color(tokens.text_muted),
        input("", &ed.notes, lang)
            .on_input(Message::EditorNotesChanged)
            .padding(8)
            .style(input_style(tokens)),
        checkbox(ed.starred)
            .label(tr(lang, Key::Favorite))
            .text_shaping(text::Shaping::Advanced)
            .on_toggle(Message::EditorStarredChanged),
        row![space::horizontal(), save_btn],
    ]
    .spacing(8)
    .into()
}

pub fn totp_view<'a>(
    payload: &'a VaultPayload,
    now_unix: u64,
    backup_codes_service: &'a str,
    backup_codes_input: &'a str,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut totp_entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(_, e)| !e.totp_secret.trim().is_empty())
        .collect();
    totp_entries.sort_by_key(|(k, _)| k.to_lowercase());

    let mut content = column![
        row![
            icon(Icon::Key, 18.0, tokens.accent),
            t(lang, Key::TabTotp).size(20),
            space::horizontal(),
            badge(totp_entries.len().to_string(), tokens.accent),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        hairline(tokens),
    ]
    .spacing(12);

    if totp_entries.is_empty() {
        content = content.push(
            container(t(lang, Key::NoTotpEntries).size(13).color(tokens.text_muted))
                .padding(Padding::from([16, 0])),
        );
    } else {
        // Compact 2-column grid with spaced monospace codes and thin bottom progress line
        for pair in totp_entries.chunks(2) {
            let left_cell = totp_tile(pair[0].0, pair[0].1, now_unix, lang, tokens);
            let right_cell: Element<'a, Message> = if pair.len() == 2 {
                totp_tile(pair[1].0, pair[1].1, now_unix, lang, tokens)
            } else {
                Space::new().width(Length::Fill).into()
            };
            content = content.push(row![left_cell, right_cell].spacing(12).width(Length::Fill));
        }
    }

    // Hairline-separated Backup Codes section
    let mut sorted_backups: Vec<(&String, &Vec<String>)> = payload
        .backups
        .iter()
        .filter(|(_, c)| !c.is_empty())
        .collect();
    sorted_backups.sort_by_key(|(k, _)| k.to_lowercase());

    let mut codes_section = column![
        Space::new().height(8),
        hairline(tokens),
        row![
            t(lang, Key::BackupCodes).size(15),
            space::horizontal(),
            badge(sorted_backups.len().to_string(), tokens.accent),
        ]
        .align_y(Alignment::Center),
        row![
            input(tr(lang, Key::ServiceName), backup_codes_service, lang)
                .on_input(Message::TotpCodesServiceChanged)
                .padding(Padding::from([7, 10]))
                .style(input_style(tokens))
                .width(Length::Fixed(180.0)),
            input(tr(lang, Key::PasteCodesPlaceholder), backup_codes_input, lang)
                .on_input(Message::BackupCodesInputChanged)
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

    if sorted_backups.is_empty() {
        codes_section = codes_section.push(
            t(lang, Key::NoBackupCodes)
                .size(12)
                .color(tokens.text_muted),
        );
    } else {
        for (svc, codes) in sorted_backups {
            let mut svc_col = column![row![
                txt_lang(svc, lang).size(13),
                space::horizontal(),
                txt(codes.len().to_string())
                    .size(11)
                    .color(tokens.text_muted),
            ]
            .align_y(Alignment::Center)]
            .spacing(4);
            for (idx, code) in codes.iter().enumerate() {
                let code_txt = if code.is_ascii() {
                    txt(code).size(13).font(Font::MONOSPACE).width(Length::Fill)
                } else {
                    txt(code).size(13).width(Length::Fill)
                };
                svc_col = svc_col.push(
                    row![
                        code_txt,
                        button(t(lang, Key::MarkUsed).size(11))
                            .on_press(Message::UseBackupCode {
                                service: svc.clone(),
                                index: idx,
                            })
                            .padding(Padding::from([4, 8]))
                            .style(ghost_btn(tokens)),
                        button(icon(Icon::Trash, 12.0, tokens.danger))
                            .on_press(Message::RemoveBackupCode {
                                service: svc.clone(),
                                index: idx,
                            })
                            .padding(Padding::from([4, 6]))
                            .style(ghost_danger_btn(tokens)),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                );
            }
            codes_section = codes_section.push(hairline(tokens)).push(
                container(svc_col)
                    .padding(Padding::from([8, 0]))
                    .width(Length::Fill),
            );
        }
    }

    content = content.push(codes_section);
    scrollable(centered_sheet(content, 860.0))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn totp_tile<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    now_unix: u64,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    match totp::generate_totp_at(&entry.totp_secret, now_unix) {
        Ok(code) => {
            let ratio = (code.remaining_secs as f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
            let bar_color = if code.remaining_secs <= 5 {
                tokens.danger
            } else {
                tokens.success
            };
            let formatted = format_totp_code(&code.code);
            let email = if entry.email.is_empty() {
                "—"
            } else {
                entry.email.as_str()
            };

            container(
                column![
                    row![
                        column![
                            txt_lang(service, lang).size(14),
                            txt_lang(email, lang).size(11).color(tokens.text_muted),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        row![
                            txt(formatted)
                                .size(20)
                                .font(Font::MONOSPACE)
                                .color(tokens.text),
                            badge(
                                format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                                bar_color
                            ),
                            button(icon(Icon::Copy, 14.0, tokens.accent))
                                .on_press(Message::CopySecret {
                                    label: format!("{service} 2FA"),
                                    value: code.code,
                                })
                                .padding(Padding::from([6, 7]))
                                .style(ghost_btn(tokens)),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                    progress_bar(0.0..=1.0, ratio)
                        .girth(2.5)
                        .style(progress_style(tokens, bar_color)),
                ]
                .spacing(10),
            )
            .padding(Padding::from([12, 14]))
            .width(Length::Fill)
            .style(subtle_tile_style(tokens))
            .into()
        }
        Err(_) => container(
            row![
                txt_lang(service, lang).size(14),
                space::horizontal(),
                badge(tr(lang, Key::InvalidSecret), tokens.danger),
            ]
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([12, 14]))
        .width(Length::Fill)
        .style(subtle_tile_style(tokens))
        .into(),
    }
}

fn strength_visual(tier: StrengthTier, tokens: ThemeTokens) -> (iced::Color, f32) {
    match tier {
        StrengthTier::VeryWeak => (tokens.danger, 0.15),
        StrengthTier::Weak => (tokens.danger, 0.35),
        StrengthTier::Fair => (tokens.warning, 0.60),
        StrengthTier::Strong => (tokens.success, 0.82),
        StrengthTier::VeryStrong => (tokens.success, 1.0),
    }
}
