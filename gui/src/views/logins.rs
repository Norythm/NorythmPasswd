use std::collections::BTreeSet;

use iced::widget::{
    button, checkbox, column, container, horizontal_rule, horizontal_space, row, scrollable, text,
    text_input,
};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::passgen::{evaluate_strength, StrengthTier};
use masterpasswd_core::totp;
use masterpasswd_core::vault::{VaultEntry, VaultPayload};

use crate::views::{
    card_style, surface_style, ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, TEXT_MUTED,
};
use crate::{EditorState, Message};

#[allow(clippy::too_many_arguments)]
pub fn logins_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    selected_section: Option<&'a str>,
    selected_service: Option<&'a str>,
    reveal_password: bool,
    editor: Option<&'a EditorState>,
    now_unix: u64,
    saving: bool,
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

    let search_bar = row![
        text_input("Search service, email, or section...", search_query)
            .on_input(Message::SearchChanged)
            .padding(10)
            .width(Length::Fill),
        button(text("+ Add Login").size(14))
            .on_press(Message::StartAddEntry)
            .padding(Padding::from([10, 16]))
            .style(button::primary),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut chips = row![button(text("All").size(12))
        .on_press(Message::SelectSection(None))
        .padding(Padding::from([6, 12]))
        .style(if selected_section.is_none() {
            button::primary
        } else {
            button::secondary
        })]
    .spacing(6);

    for sec in sections_set {
        let is_active = selected_section == Some(sec.as_str());
        let sec_label = sec.clone();
        chips = chips.push(
            button(text(sec_label).size(12))
                .on_press(Message::SelectSection(Some(sec)))
                .padding(Padding::from([6, 12]))
                .style(if is_active {
                    button::primary
                } else {
                    button::secondary
                }),
        );
    }

    let filter_bar = scrollable(chips)
        .direction(scrollable::Direction::Horizontal(
            scrollable::Scrollbar::new().width(4).scroller_width(4),
        ))
        .width(Length::Fill);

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

    let mut list_col = column![].spacing(6).padding(4);
    if entries.is_empty() {
        list_col = list_col.push(
            container(text("No accounts match your filter.").size(14).color(TEXT_MUTED))
                .padding(16),
        );
    } else {
        for (name, entry) in entries {
            let is_selected = selected_service == Some(name.as_str()) && editor.is_none();
            let star_prefix = if entry.starred { "* " } else { "" };
            let subtitle = if entry.email.is_empty() {
                "No email"
            } else {
                entry.email.as_str()
            };
            let sec_tag = if entry.section.trim().is_empty() {
                "Uncategorized"
            } else {
                entry.section.trim()
            };

            let item_content = column![
                row![
                    text(format!("{star_prefix}{name}")).size(15),
                    horizontal_space(),
                    text(sec_tag).size(11).color(TEXT_MUTED),
                ]
                .align_y(Alignment::Center),
                text(subtitle).size(12).color(TEXT_MUTED),
            ]
            .spacing(3);

            list_col = list_col.push(
                button(item_content)
                    .on_press(Message::SelectService(name.clone()))
                    .width(Length::Fill)
                    .padding(Padding::from([10, 12]))
                    .style(if is_selected {
                        button::primary
                    } else {
                        button::secondary
                    }),
            );
        }
    }

    let left_pane = container(scrollable(list_col).height(Length::Fill))
        .width(Length::FillPortion(4))
        .height(Length::Fill)
        .padding(8)
        .style(surface_style);

    let right_pane: Element<'a, Message> = if let Some(ed) = editor {
        editor_panel(ed, saving)
    } else if let Some(svc) = selected_service {
        if let Some(entry) = payload.vault.get(svc) {
            detail_panel(svc, entry, payload.backups.get(svc), reveal_password, now_unix)
        } else {
            empty_detail_panel()
        }
    } else {
        empty_detail_panel()
    };

    let right_container = container(scrollable(right_pane).height(Length::Fill))
        .width(Length::FillPortion(6))
        .height(Length::Fill)
        .padding(16)
        .style(card_style);

    column![
        search_bar,
        filter_bar,
        row![left_pane, right_container]
            .spacing(12)
            .height(Length::Fill),
    ]
    .spacing(10)
    .height(Length::Fill)
    .into()
}

fn empty_detail_panel<'a>() -> Element<'a, Message> {
    container(
        column![
            text("Select a login to inspect").size(18),
            text("Or click '+ Add Login' to create a new encrypted entry.")
                .size(13)
                .color(TEXT_MUTED),
        ]
        .spacing(8)
        .align_x(Alignment::Center),
    )
    .height(Length::Shrink)
    .padding(Padding::from([48, 16]))
    .center_x(Length::Fill)
    .into()
}

fn detail_panel<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    backup_codes: Option<&'a Vec<String>>,
    reveal_password: bool,
    now_unix: u64,
) -> Element<'a, Message> {
    let section = if entry.section.trim().is_empty() {
        "Uncategorized"
    } else {
        entry.section.trim()
    };

    let header = row![
        column![
            text(service).size(22),
            text(section).size(13).color(ACCENT_CYAN),
        ]
        .spacing(2),
        horizontal_space(),
        button(text("Edit").size(13))
            .on_press(Message::StartEditEntry(service.to_string()))
            .padding(Padding::from([8, 14]))
            .style(button::secondary),
        button(text("Delete").size(13))
            .on_press(Message::DeleteEntry(service.to_string()))
            .padding(Padding::from([8, 14]))
            .style(button::danger),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let email_row = container(
        row![
            column![
                text("USERNAME / EMAIL").size(11).color(TEXT_MUTED),
                text(if entry.email.is_empty() {
                    "-"
                } else {
                    entry.email.as_str()
                })
                .size(15),
            ]
            .spacing(4),
            horizontal_space(),
            button(text("Copy").size(12))
                .on_press(Message::CopySecret {
                    label: format!("{service} email"),
                    value: entry.email.clone(),
                })
                .padding(Padding::from([6, 12]))
                .style(button::secondary),
        ]
        .align_y(Alignment::Center),
    )
    .padding(12)
    .width(Length::Fill)
    .style(surface_style);

    let pw_display = if entry.password.is_empty() {
        "-".to_string()
    } else if reveal_password {
        entry.password.clone()
    } else {
        "•".repeat(entry.password.chars().count().clamp(8, 24))
    };

    let strength = evaluate_strength(&entry.password);
    let strength_color = match strength.tier {
        StrengthTier::VeryStrong | StrengthTier::Strong => ACCENT_GREEN,
        StrengthTier::Fair => ACCENT_AMBER,
        StrengthTier::Weak | StrengthTier::VeryWeak => ACCENT_RED,
    };

    let password_row = container(
        column![
            row![
                column![
                    text("PASSWORD").size(11).color(TEXT_MUTED),
                    text(pw_display).size(15),
                ]
                .spacing(4),
                horizontal_space(),
                button(text(if reveal_password { "Hide" } else { "Reveal" }).size(12))
                    .on_press(Message::ToggleRevealPassword)
                    .padding(Padding::from([6, 10]))
                    .style(button::secondary),
                button(text("Copy").size(12))
                    .on_press(Message::CopySecret {
                        label: format!("{service} password"),
                        value: entry.password.clone(),
                    })
                    .padding(Padding::from([6, 12]))
                    .style(button::primary),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            text(format!(
                "Strength: {} ({:.0} bits)",
                strength.tier, strength.entropy_bits
            ))
            .size(12)
            .color(strength_color),
        ]
        .spacing(6),
    )
    .padding(12)
    .width(Length::Fill)
    .style(surface_style);

    let mut body = column![header, horizontal_rule(1), email_row, password_row].spacing(12);

    if !entry.totp_secret.trim().is_empty() {
        let totp_block = match totp::generate_totp_at(&entry.totp_secret, now_unix) {
            Ok(code) => container(
                row![
                    column![
                        text("LIVE 2FA / TOTP").size(11).color(TEXT_MUTED),
                        text(code.code.clone()).size(22).color(ACCENT_GREEN),
                        text(format!(
                            "Refreshes in {}s / {}s",
                            code.remaining_secs, code.period
                        ))
                        .size(11)
                        .color(TEXT_MUTED),
                    ]
                    .spacing(3),
                    horizontal_space(),
                    button(text("Copy 2FA").size(12))
                        .on_press(Message::CopySecret {
                            label: format!("{service} TOTP"),
                            value: code.code,
                        })
                        .padding(Padding::from([8, 12]))
                        .style(button::primary),
                ]
                .align_y(Alignment::Center),
            )
            .padding(12)
            .width(Length::Fill)
            .style(surface_style),
            Err(e) => container(
                column![
                    text("2FA / TOTP").size(11).color(TEXT_MUTED),
                    text(format!("Invalid TOTP secret: {e}"))
                        .size(13)
                        .color(ACCENT_RED),
                ]
                .spacing(4),
            )
            .padding(12)
            .width(Length::Fill)
            .style(surface_style),
        };
        body = body.push(totp_block);
    }

    if !entry.phone.is_empty() {
        body = body.push(
            container(
                column![
                    text("PHONE").size(11).color(TEXT_MUTED),
                    text(entry.phone.as_str()).size(14),
                ]
                .spacing(4),
            )
            .padding(12)
            .width(Length::Fill)
            .style(surface_style),
        );
    }

    if !entry.notes.is_empty() {
        body = body.push(
            container(
                column![
                    text("NOTES").size(11).color(TEXT_MUTED),
                    text(entry.notes.as_str()).size(14),
                ]
                .spacing(4),
            )
            .padding(12)
            .width(Length::Fill)
            .style(surface_style),
        );
    }

    if let Some(codes) = backup_codes {
        if !codes.is_empty() {
            body = body.push(
                container(
                    column![
                        text(format!("2FA BACKUP CODES ({})", codes.len()))
                            .size(11)
                            .color(TEXT_MUTED),
                        text(codes.join("   ")).size(13),
                    ]
                    .spacing(6),
                )
                .padding(12)
                .width(Length::Fill)
                .style(surface_style),
            );
        }
    }

    if !entry.last_modified.is_empty() {
        body = body.push(
            text(format!("Last modified: {}", entry.last_modified))
                .size(11)
                .color(TEXT_MUTED),
        );
    }

    body.into()
}

fn editor_panel<'a>(ed: &'a EditorState, saving: bool) -> Element<'a, Message> {
    let title = if ed.original_service.is_some() {
        "Edit Login"
    } else {
        "Add New Login"
    };

    let strength = evaluate_strength(&ed.password);
    let strength_color = match strength.tier {
        StrengthTier::VeryStrong | StrengthTier::Strong => ACCENT_GREEN,
        StrengthTier::Fair => ACCENT_AMBER,
        StrengthTier::Weak | StrengthTier::VeryWeak => ACCENT_RED,
    };

    let save_btn = if saving {
        button(text("Saving...").size(14))
            .padding(Padding::from([10, 18]))
            .style(button::primary)
    } else {
        button(text("Save Entry (V3)").size(14))
            .on_press(Message::SaveEntry)
            .padding(Padding::from([10, 18]))
            .style(button::primary)
    };

    column![
        row![
            text(title).size(20),
            horizontal_space(),
            button(text("Cancel").size(13))
                .on_press(Message::CancelEdit)
                .padding(Padding::from([8, 14]))
                .style(button::secondary),
        ]
        .align_y(Alignment::Center),
        horizontal_rule(1),
        text("Service Name").size(12).color(TEXT_MUTED),
        text_input("e.g. GitHub", &ed.service)
            .on_input(Message::EditorServiceChanged)
            .padding(9),
        text("Username / Email").size(12).color(TEXT_MUTED),
        text_input("user@example.com", &ed.email)
            .on_input(Message::EditorEmailChanged)
            .padding(9),
        text("Password").size(12).color(TEXT_MUTED),
        row![
            text_input("Strong password...", &ed.password)
                .on_input(Message::EditorPasswordChanged)
                .padding(9)
                .width(Length::Fill),
            button(text("Generate (20)").size(12))
                .on_press(Message::GeneratePassword(20))
                .padding(Padding::from([9, 12]))
                .style(button::secondary),
            button(text("32").size(12))
                .on_press(Message::GeneratePassword(32))
                .padding(Padding::from([9, 10]))
                .style(button::secondary),
        ]
        .spacing(6),
        text(format!(
            "Strength: {} ({:.0} bits)",
            strength.tier, strength.entropy_bits
        ))
        .size(12)
        .color(strength_color),
        text("Section / Category").size(12).color(TEXT_MUTED),
        text_input("Work, Finance, Social...", &ed.section)
            .on_input(Message::EditorSectionChanged)
            .padding(9),
        text("2FA / TOTP Secret or otpauth:// URI (optional)")
            .size(12)
            .color(TEXT_MUTED),
        text_input("Base32 secret or otpauth://...", &ed.totp_secret)
            .on_input(Message::EditorTotpChanged)
            .padding(9),
        text("Phone (optional)").size(12).color(TEXT_MUTED),
        text_input("+1 ...", &ed.phone)
            .on_input(Message::EditorPhoneChanged)
            .padding(9),
        text("Notes (optional)").size(12).color(TEXT_MUTED),
        text_input("Recovery info, hints...", &ed.notes)
            .on_input(Message::EditorNotesChanged)
            .padding(9),
        checkbox("Star / Favorite", ed.starred).on_toggle(Message::EditorStarredChanged),
        row![horizontal_space(), save_btn],
    ]
    .spacing(8)
    .into()
}

pub fn totp_view<'a>(payload: &'a VaultPayload, now_unix: u64) -> Element<'a, Message> {
    let mut totp_entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(_, e)| !e.totp_secret.trim().is_empty())
        .collect();
    totp_entries.sort_by_key(|(k, _)| k.to_lowercase());

    let mut list = column![
        text("2FA / TOTP Authenticator").size(22),
        text("Live RFC 6238 codes refreshing every second. Click Copy for 20s auto-clear.")
            .size(13)
            .color(TEXT_MUTED),
        horizontal_rule(1),
    ]
    .spacing(10);

    if totp_entries.is_empty() {
        list = list.push(
            container(
                text("No accounts currently have a TOTP secret configured.")
                    .size(14)
                    .color(TEXT_MUTED),
            )
            .padding(20)
            .width(Length::Fill)
            .style(card_style),
        );
    } else {
        for (service, entry) in totp_entries {
            let card = match totp::generate_totp_at(&entry.totp_secret, now_unix) {
                Ok(code) => container(
                    row![
                        column![
                            text(service).size(16),
                            text(if entry.email.is_empty() {
                                "-"
                            } else {
                                entry.email.as_str()
                            })
                            .size(12)
                            .color(TEXT_MUTED),
                        ]
                        .spacing(2),
                        horizontal_space(),
                        column![
                            text(code.code.clone()).size(22).color(ACCENT_GREEN),
                            text(format!("{}s left", code.remaining_secs))
                                .size(11)
                                .color(if code.remaining_secs <= 5 {
                                    ACCENT_RED
                                } else {
                                    TEXT_MUTED
                                }),
                        ]
                        .align_x(Alignment::End)
                        .spacing(2),
                        button(text("Copy").size(13))
                            .on_press(Message::CopySecret {
                                label: format!("{service} 2FA"),
                                value: code.code,
                            })
                            .padding(Padding::from([8, 14]))
                            .style(button::primary),
                    ]
                    .spacing(16)
                    .align_y(Alignment::Center),
                )
                .padding(14)
                .width(Length::Fill)
                .style(card_style),
                Err(e) => container(
                    row![
                        text(service).size(15),
                        horizontal_space(),
                        text(format!("Invalid secret: {e}")).size(12).color(ACCENT_RED),
                    ]
                    .align_y(Alignment::Center),
                )
                .padding(14)
                .width(Length::Fill)
                .style(card_style),
            };
            list = list.push(card);
        }
    }

    scrollable(list).height(Length::Fill).into()
}
