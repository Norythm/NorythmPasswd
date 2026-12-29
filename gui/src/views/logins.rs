use std::collections::{BTreeSet, HashMap};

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
    avatar_color_for, avatar_style, flat_row_btn, ghost_btn, ghost_danger_btn, input_style,
    menu_style, pick_list_style, primary_btn, progress_style, secondary_btn, subtle_tile_style,
    ThemeTokens,
};
use crate::views::{badge, centered_sheet, format_totp_code, hairline};
use crate::{EditorState, Message, PendingCodesImport, TotpSubTab};

#[allow(clippy::too_many_arguments)]
pub fn logins_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    selected_section: Option<&'a str>,
    selected_service: Option<&'a str>,
    reveal_password: bool,
    editor: Option<&'a EditorState>,
    backup_codes_input: &'a str,
    pending_import: Option<&'a PendingCodesImport>,
    now_unix: u64,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    // Focused Editor view
    if let Some(ed) = editor {
        return scrollable(centered_sheet(
            editor_panel(ed, saving, lang, tokens),
            720.0,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    }

    // Focused Detail view (with ← Back button)
    if let Some(svc) = selected_service {
        if let Some(entry) = payload.vault.get(svc) {
            let resolved_codes = payload.get_backup_codes_for(svc);
            let canonical_codes_key = payload.resolve_backup_codes_key(svc);
            return scrollable(centered_sheet(
                detail_panel(
                    svc,
                    entry,
                    canonical_codes_key,
                    resolved_codes,
                    backup_codes_input,
                    pending_import,
                    payload,
                    reveal_password,
                    now_unix,
                    lang,
                    tokens,
                ),
                740.0,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }
    }

    // Focused List view (spacious single-column sheet, zero dead gray right half)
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
    .padding(Padding::from([8, 10]))
    .width(Length::Fixed(165.0))
    .style(pick_list_style(tokens))
    .menu_style(menu_style(tokens));

    let toolbar = row![
        icon(Icon::Search, 14.0, tokens.text_muted),
        input(tr(lang, Key::SearchPlaceholder), search_query, lang)
            .on_input(Message::SearchChanged)
            .padding(Padding::from([8, 10]))
            .style(input_style(tokens))
            .width(Length::Fill),
        section_picker,
        button(
            row![
                icon(Icon::Upload, 13.0, tokens.text_muted),
                t(lang, Key::ImportTxt).size(12),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickBackupCodesTxt)
        .padding(Padding::from([8, 10]))
        .style(secondary_btn(tokens)),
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
        .style(primary_btn(tokens)),
    ]
    .spacing(8)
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

    let mut sheet = column![toolbar].spacing(12);

    if let Some(imp) = pending_import {
        sheet = sheet.push(import_preview_bar(imp, payload, lang, tokens));
    }

    sheet = sheet.push(hairline(tokens));

    if entries.is_empty() {
        sheet = sheet.push(
            container(t(lang, Key::NoMatches).size(13).color(tokens.text_muted))
                .padding(Padding::from([24, 4])),
        );
    } else {
        let total = entries.len();
        let mut rows_col = column![].spacing(2);
        for (idx, (name, entry)) in entries.into_iter().enumerate() {
            let av_color = avatar_color_for(name);
            let initial = name
                .chars()
                .next()
                .map(|c| c.to_uppercase().to_string())
                .unwrap_or_else(|| "?".to_string());
            let avatar = container(txt(initial).size(14).color(av_color))
                .width(Length::Fixed(34.0))
                .height(Length::Fixed(34.0))
                .center_x(Length::Fixed(34.0))
                .center_y(Length::Fixed(34.0))
                .style(avatar_style(av_color));

            let star_prefix = if entry.starred { "★ " } else { "" };
            let subtitle = if entry.email.is_empty() {
                "—"
            } else {
                entry.email.as_str()
            };
            let sec_tag = if entry.section.trim().is_empty() {
                tr(lang, Key::Uncategorized)
            } else {
                entry.section.trim()
            };
            let has_totp = !entry.totp_secret.trim().is_empty();

            let mut meta_row = row![
                txt_lang(sec_tag, lang).size(11).color(tokens.text_muted),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if has_totp {
                meta_row = meta_row.push(badge("2FA", tokens.success));
            }

            let row_main = button(
                row![
                    avatar,
                    column![
                        txt_lang(format!("{star_prefix}{name}"), lang).size(14),
                        txt_lang(subtitle, lang).size(12).color(tokens.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    meta_row,
                ]
                .spacing(12)
                .align_y(Alignment::Center),
            )
            .on_press(Message::SelectService(name.clone()))
            .width(Length::Fill)
            .padding(Padding::from([10, 10]))
            .style(flat_row_btn(tokens, false));

            let quick_copy = button(icon(Icon::Copy, 14.0, tokens.text_muted))
                .on_press(Message::CopySecret {
                    label: name.clone(),
                    value: entry.password.clone(),
                })
                .padding(Padding::from([10, 10]))
                .style(ghost_btn(tokens));

            rows_col = rows_col.push(
                row![row_main, quick_copy]
                    .spacing(4)
                    .align_y(Alignment::Center),
            );

            if idx + 1 < total {
                rows_col = rows_col.push(hairline(tokens));
            }
        }
        sheet = sheet.push(rows_col);
    }

    scrollable(centered_sheet(sheet, 860.0))
        .width(Length::Fill)
        .height(Length::Fill)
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
    payload: &'a VaultPayload,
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

    let av_color = avatar_color_for(service);
    let initial = service
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string());
    let avatar = container(txt(initial).size(18).color(av_color))
        .width(Length::Fixed(42.0))
        .height(Length::Fixed(42.0))
        .center_x(Length::Fixed(42.0))
        .center_y(Length::Fixed(42.0))
        .style(avatar_style(av_color));

    let nav_row = row![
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

    let header = row![
        avatar,
        column![
            txt_lang(service, lang).size(22),
            txt_lang(section, lang).size(12).color(tokens.text_muted),
        ]
        .spacing(2)
        .align_x(lang.col_align()),
    ]
    .spacing(12)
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

    // Flat field row: Password + subtle strength bar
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

    let mut body = column![nav_row, Space::new().height(6), header, Space::new().height(6)];

    if let Some(imp) = pending_import {
        body = body.push(import_preview_bar(imp, payload, lang, tokens));
    }

    body = body
        .push(hairline(tokens))
        .push(email_row)
        .push(hairline(tokens))
        .push(password_row);

    if !entry.totp_secret.trim().is_empty() {
        let totp_block: Element<'a, Message> =
            match totp::generate_totp_at(&entry.totp_secret, now_unix) {
                Ok(code) => {
                    let ratio =
                        (code.remaining_secs as f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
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
                                    format!(
                                        "{}{}",
                                        code.remaining_secs,
                                        tr(lang, Key::SecondsLeft)
                                    ),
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

    body = body.push(hairline(tokens)).push(backup_codes_panel(
        &backup_codes_key,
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

fn backup_code_row<'a>(
    service: &str,
    idx: usize,
    code: String,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let code_txt = if code.is_ascii() {
        txt(code.clone())
            .size(13)
            .font(Font::MONOSPACE)
            .width(Length::Fill)
    } else {
        txt(code.clone()).size(13).width(Length::Fill)
    };
    row![
        code_txt,
        button(
            row![
                icon(Icon::Copy, 12.0, tokens.text_muted),
                t(lang, Key::Copy).size(11),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .on_press(Message::CopySecret {
            label: format!("{service} code"),
            value: code,
        })
        .padding(Padding::from([4, 8]))
        .style(ghost_btn(tokens)),
        button(t(lang, Key::MarkUsed).size(11))
            .on_press(Message::UseBackupCode {
                service: service.to_string(),
                index: idx,
            })
            .padding(Padding::from([4, 8]))
            .style(secondary_btn(tokens)),
        button(icon(Icon::Trash, 12.0, tokens.danger))
            .on_press(Message::RemoveBackupCode {
                service: service.to_string(),
                index: idx,
            })
            .padding(Padding::from([4, 6]))
            .style(ghost_danger_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn backup_codes_panel<'a>(
    service: &str,
    codes: Vec<String>,
    codes_input: &'a str,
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
            col = col.push(backup_code_row(service, idx, code, lang, tokens));
        }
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

#[allow(clippy::too_many_arguments)]
pub fn totp_view<'a>(
    payload: &'a VaultPayload,
    sub_tab: TotpSubTab,
    now_unix: u64,
    backup_codes_service: &'a str,
    backup_codes_input: &'a str,
    attach_targets: &'a HashMap<String, String>,
    pending_import: Option<&'a PendingCodesImport>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut totp_entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(_, e)| !e.totp_secret.trim().is_empty())
        .collect();
    totp_entries.sort_by_key(|(k, _)| k.to_lowercase());

    let all_groups = payload.all_backup_code_groups();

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
    ]
    .spacing(12);

    if let Some(imp) = pending_import {
        content = content.push(import_preview_bar(imp, payload, lang, tokens));
    }

    content = content.push(hairline(tokens));

    match sub_tab {
        TotpSubTab::Live2fa => {
            if totp_entries.is_empty() {
                content = content.push(
                    container(t(lang, Key::NoTotpEntries).size(13).color(tokens.text_muted))
                        .padding(Padding::from([16, 0])),
                );
            } else {
                for pair in totp_entries.chunks(2) {
                    let left_cell = totp_tile(pair[0].0, pair[0].1, now_unix, lang, tokens);
                    let right_cell: Element<'a, Message> = if pair.len() == 2 {
                        totp_tile(pair[1].0, pair[1].1, now_unix, lang, tokens)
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
                            hdr = hdr.push(badge(format!("→ {login}"), tokens.accent));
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
                        svc_col = svc_col.push(backup_code_row(&group_key, idx, code, lang, tokens));
                    }
                    codes_section = codes_section.push(hairline(tokens)).push(
                        container(svc_col)
                            .padding(Padding::from([10, 0]))
                            .width(Length::Fill),
                    );
                }
            }
            content = content.push(codes_section);
        }
    }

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
