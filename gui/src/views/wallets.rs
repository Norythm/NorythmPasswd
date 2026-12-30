use std::collections::HashSet;

use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, space, text, Space,
};
use iced::{mouse, Alignment, Color, Element, Length, Padding};
use masterpasswd_core::vault::{VaultPayload, Wallet};

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    accent_bar_style, active_mono_font, active_ui_font_semibold, avatar_color_for_tokens,
    detail_row_style, flat_row_btn, ghost_btn, ghost_danger_btn, glass_card_style,
    hero_avatar_style, input_style, list_pane_style, primary_btn, resize_handle_style,
    secondary_btn, sz, ThemeTokens,
};
use crate::views::{
    animated_detail_sheet, badge, centered_sheet, copy_btn_ghost, empty_state_card, hairline,
    kbd_hint, pro_badge_btn,
};
use crate::{Message, PendingConfirm, WalletEditorState};

const WALLET_TYPES: [(&str, Key); 3] = [
    ("CREDIT_CARD", Key::TypeCreditCard),
    ("BANK_ACCOUNT", Key::TypeBankAccount),
    ("CRYPTO", Key::TypeCrypto),
];

fn wallet_type_label(raw: &str, lang: Lang) -> &str {
    match raw {
        "CREDIT_CARD" => tr(lang, Key::TypeCreditCard),
        "BANK_ACCOUNT" => tr(lang, Key::TypeBankAccount),
        "CRYPTO" | "" => tr(lang, Key::TypeCrypto),
        other => other,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn wallets_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    selected_wallet_id: Option<&'a str>,
    revealed_fields: &'a HashSet<(String, usize)>,
    revealed_editor_fields: &'a HashSet<usize>,
    editor: Option<&'a WalletEditorState>,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    list_pane_width: f32,
    resizing_list: bool,
    is_split_pane: bool,
    wallets_pro_enabled: bool,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    // Narrow single-pane fallback
    if !is_split_pane {
        if let Some(ed) = editor {
            return scrollable(animated_detail_sheet(
                wallet_editor_panel(ed, revealed_editor_fields, saving, lang, tokens),
                860.0,
                slide_offset,
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
        }
        if let Some(id) = selected_wallet_id {
            if let Some(w) = payload.get_wallet(id) {
                return scrollable(animated_detail_sheet(
                    wallet_detail_panel(
                        w,
                        revealed_fields,
                        pending_confirm,
                        active_copied_id,
                        true,
                        wallets_pro_enabled,
                        lang,
                        tokens,
                    ),
                    860.0,
                    slide_offset,
                ))
                .width(Length::Fill)
                .height(Length::Fill)
                .into();
            }
        }
    }

    let add_btn: Element<'a, Message> = if wallets_pro_enabled {
        button(icon(Icon::Plus, 14.0, tokens.accent_text))
            .on_press(Message::StartAddWallet)
            .padding(Padding::from([7, 9]))
            .style(primary_btn(tokens))
            .into()
    } else {
        pro_badge_btn(lang, tokens)
    };

    let q = search_query.trim().to_lowercase();
    let filtered_wallets: Vec<&Wallet> = payload
        .wallets
        .iter()
        .filter(|w| {
            q.is_empty()
                || w.name.to_lowercase().contains(&q)
                || w.wallet_type.to_lowercase().contains(&q)
                || wallet_type_label(w.wallet_type.as_str(), lang)
                    .to_lowercase()
                    .contains(&q)
                || w.fields.iter().any(|f| {
                    f.name.to_lowercase().contains(&q)
                        || (!f.is_secret && f.value.to_lowercase().contains(&q))
                })
        })
        .collect();

    let mut list_col = column![].spacing(3).padding(Padding::from([8, 8]));
    if payload.wallets.is_empty() {
        let cta: Option<Element<'a, Message>> = if wallets_pro_enabled {
            Some(
                button(
                    row![
                        icon(Icon::Plus, 13.0, tokens.accent_text),
                        t(lang, Key::AddWallet).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::StartAddWallet)
                .padding(Padding::from([8, 16]))
                .style(primary_btn(tokens))
                .into(),
            )
        } else {
            None
        };
        list_col = list_col.push(empty_state_card(
            Icon::Wallet,
            tr(lang, Key::NoWallets),
            tr(lang, Key::EmptyWalletsHint),
            cta,
            tokens,
        ));
    } else if filtered_wallets.is_empty() {
        list_col = list_col.push(
            container(t(lang, Key::NoMatches).size(13).color(tokens.text_muted)).padding(14),
        );
    } else {
        for w in filtered_wallets {
            let selected =
                is_split_pane && selected_wallet_id == Some(w.id.as_str()) && editor.is_none();
            let wtype = wallet_type_label(w.wallet_type.as_str(), lang);
            let sel_bar = container(Space::new())
                .width(Length::Fixed(2.5))
                .height(Length::Fixed(24.0))
                .style(accent_bar_style(if selected {
                    tokens.accent
                } else {
                    Color::TRANSPARENT
                }));
            let item = row![
                sel_bar,
                column![
                    row![
                        txt_lang(&w.name, lang).size(13),
                        space::horizontal(),
                        badge(wtype, tokens.accent),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                    txt(format!("{} {}", w.fields.len(), tr(lang, Key::FieldsCount)))
                        .size(11)
                        .color(tokens.text_muted),
                ]
                .spacing(3)
                .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);
            list_col = list_col.push(
                button(item)
                    .on_press(Message::SelectWallet(w.id.clone()))
                    .width(Length::Fill)
                    .padding(Padding::from([9, 10]))
                    .style(flat_row_btn(tokens, selected)),
            );
        }
    }

    let mut search_row = row![
        icon(Icon::Search, 12.0, tokens.text_muted),
        input(tr(lang, Key::SearchPlaceholder), search_query, lang)
            .id(iced::widget::Id::new(crate::WALLETS_SEARCH_ID))
            .on_input(Message::WalletsSearchChanged)
            .padding(Padding::from([6, 8]))
            .style(input_style(tokens))
            .width(Length::Fill),
    ]
    .spacing(5)
    .align_y(Alignment::Center);
    if !search_query.is_empty() {
        search_row = search_row.push(
            button(t(lang, Key::Clear).size(10))
                .on_press(Message::WalletsSearchChanged(String::new()))
                .padding(Padding::from([5, 7]))
                .style(ghost_btn(tokens)),
        );
    } else {
        search_row = search_row.push(kbd_hint("Ctrl+K", tokens));
    }

    let left_header = container(
        column![
            row![
                icon(Icon::Wallet, 15.0, tokens.accent),
                t(lang, Key::TabWallets).size(15),
                space::horizontal(),
                add_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            search_row,
        ]
        .spacing(8),
    )
    .padding(Padding::from([12, 12]));

    if !is_split_pane {
        return scrollable(centered_sheet(
            column![left_header, hairline(tokens), list_col].spacing(8),
            760.0,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .into();
    }

    let left_pane = container(
        column![
            left_header,
            hairline(tokens),
            scrollable(list_col).height(Length::Fill),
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

    let right_pane: Element<'a, Message> = if let Some(ed) = editor {
        animated_detail_sheet(
            wallet_editor_panel(ed, revealed_editor_fields, saving, lang, tokens),
            1120.0,
            slide_offset,
        )
    } else if let Some(id) = selected_wallet_id {
        if let Some(w) = payload.get_wallet(id) {
            animated_detail_sheet(
                wallet_detail_panel(
                    w,
                    revealed_fields,
                    pending_confirm,
                    active_copied_id,
                    false,
                    wallets_pro_enabled,
                    lang,
                    tokens,
                ),
                1120.0,
                slide_offset,
            )
        } else {
            empty_wallet_panel(wallets_pro_enabled, lang, tokens)
        }
    } else {
        empty_wallet_panel(wallets_pro_enabled, lang, tokens)
    };

    let right_container = scrollable(right_pane)
        .width(Length::Fill)
        .height(Length::Fill);

    if lang.is_rtl() {
        row![right_container, list_splitter, left_pane]
            .height(Length::Fill)
            .into()
    } else {
        row![left_pane, list_splitter, right_container]
            .height(Length::Fill)
            .into()
    }
}

fn empty_wallet_panel<'a>(
    wallets_pro_enabled: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let cta: Option<Element<'a, Message>> = if wallets_pro_enabled {
        Some(
            button(
                row![
                    icon(Icon::Plus, 13.0, tokens.accent_text),
                    t(lang, Key::AddWallet).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::StartAddWallet)
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
            .into(),
        )
    } else {
        None
    };
    empty_state_card(
        Icon::Wallet,
        tr(lang, Key::SelectWallet),
        tr(lang, Key::EmptyWalletsHint),
        cta,
        tokens,
    )
}

#[allow(clippy::too_many_arguments)]
fn wallet_detail_panel<'a>(
    wallet: &'a Wallet,
    revealed_fields: &'a HashSet<(String, usize)>,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    show_back_btn: bool,
    wallets_pro_enabled: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let mut actions = row![].spacing(6).align_y(Alignment::Center);
    if wallets_pro_enabled {
        actions = actions.push(
            button(
                row![
                    icon(Icon::Edit, 13.0, tokens.text_muted),
                    t(lang, Key::Edit).size(12),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::StartEditWallet(wallet.id.clone()))
            .padding(Padding::from([6, 12]))
            .style(secondary_btn(tokens)),
        );
    } else {
        actions = actions.push(pro_badge_btn(lang, tokens));
    }
    let is_confirming_delete = matches!(
        pending_confirm,
        Some(PendingConfirm::DeleteWallet(id)) if id == &wallet.id
    );
    if is_confirming_delete {
        actions = actions
            .push(
                button(t(lang, Key::ConfirmDelete).size(12))
                    .on_press(Message::DeleteWallet(wallet.id.clone()))
                    .padding(Padding::from([6, 10]))
                    .style(ghost_danger_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Cancel).size(12))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([6, 10]))
                    .style(ghost_btn(tokens)),
            );
    } else {
        actions = actions.push(
            button(icon(Icon::Trash, 14.0, tokens.danger))
                .on_press(Message::RequestConfirm(PendingConfirm::DeleteWallet(
                    wallet.id.clone(),
                )))
                .padding(Padding::from([6, 8]))
                .style(ghost_danger_btn(tokens)),
        );
    }

    let av_color = avatar_color_for_tokens(&wallet.name, tokens);
    let bold = active_ui_font_semibold();
    let initial = wallet
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "W".to_string());
    let avatar = container(txt(initial).size(sz(22.0)).font(bold).color(av_color))
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0))
        .center_x(Length::Fixed(52.0))
        .center_y(Length::Fixed(52.0))
        .style(hero_avatar_style(av_color));

    let hero_card = container(
        row![
            avatar,
            column![
                txt_lang(&wallet.name, lang).size(sz(24.0)).font(bold),
                badge(
                    wallet_type_label(wallet.wallet_type.as_str(), lang),
                    tokens.accent
                ),
            ]
            .spacing(6)
            .align_x(lang.col_align())
            .width(Length::Fill),
            actions,
        ]
        .spacing(16)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([18, 22]))
    .width(Length::Fill)
    .style(glass_card_style(tokens));

    let mut fields_col = column![].spacing(8);
    for (idx, field) in wallet.fields.iter().enumerate() {
        let is_revealed = revealed_fields.contains(&(wallet.id.clone(), idx));
        let display_val = if field.is_secret && !is_revealed {
            "••••••••••••".to_string()
        } else {
            field.value.clone()
        };

        let val_widget = if (!field.is_secret || is_revealed) && display_val.is_ascii() {
            txt(display_val).size(14).font(mono)
        } else {
            txt_lang(display_val, lang).size(14)
        };

        let mut field_row = row![column![
            txt_lang(&field.name, lang)
                .size(11)
                .color(tokens.text_muted),
            val_widget,
        ]
        .spacing(3)
        .width(Length::Fill)]
        .spacing(6)
        .align_y(Alignment::Center);

        if field.is_secret {
            field_row = field_row.push(
                button(icon(
                    if is_revealed { Icon::EyeOff } else { Icon::Eye },
                    13.0,
                    tokens.text_muted,
                ))
                .on_press(Message::ToggleWalletFieldReveal(wallet.id.clone(), idx))
                .padding(Padding::from([6, 8]))
                .style(ghost_btn(tokens)),
            );
        }

        let copy_id = format!("wallet:{}:{idx}", wallet.id);
        field_row = field_row.push(copy_btn_ghost(
            &copy_id,
            active_copied_id,
            true,
            Message::CopySecret {
                label: format!("{} {}", wallet.name, field.name),
                value: field.value.clone(),
                copy_id: Some(copy_id.clone()),
            },
            lang,
            tokens,
        ));

        fields_col = fields_col.push(
            container(field_row)
                .padding(Padding::from([10, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
        );
    }

    let fields_card = container(fields_col)
        .padding(Padding::from([14, 16]))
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
                .on_press(Message::BackToWalletsList)
                .padding(Padding::from([6, 10]))
                .style(ghost_btn(tokens)),
                space::horizontal(),
            ]
            .align_y(Alignment::Center),
        );
    }
    body.push(hero_card).push(fields_card).into()
}

fn wallet_editor_panel<'a>(
    ed: &'a WalletEditorState,
    revealed_editor_fields: &'a HashSet<usize>,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let title_key = if ed.id.is_some() {
        Key::EditWallet
    } else {
        Key::AddWallet
    };

    let mut type_row = row![].spacing(6);
    for (type_id, label_key) in WALLET_TYPES {
        let active = ed.wallet_type == type_id;
        type_row = type_row.push(
            button(t(lang, label_key).size(12))
                .on_press(Message::WalletEditorTypeChanged(type_id.to_string()))
                .padding(Padding::from([6, 10]))
                .style(if active {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        );
    }

    let mut fields_col = column![].spacing(8);
    for (idx, f) in ed.fields.iter().enumerate() {
        let field_revealed = revealed_editor_fields.contains(&idx);
        let mut field_row = row![
            input(tr(lang, Key::FieldName), &f.name, lang)
                .on_input(move |v| Message::WalletEditorFieldNameChanged(idx, v))
                .padding(7)
                .style(input_style(tokens))
                .width(Length::Fixed(140.0)),
            input(tr(lang, Key::FieldValue), &f.value, lang)
                .on_input(move |v| Message::WalletEditorFieldValueChanged(idx, v))
                .secure(f.is_secret && !field_revealed)
                .padding(7)
                .style(input_style(tokens))
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if f.is_secret {
            field_row = field_row.push(
                button(icon(
                    if field_revealed {
                        Icon::EyeOff
                    } else {
                        Icon::Eye
                    },
                    13.0,
                    tokens.text_muted,
                ))
                .on_press(Message::ToggleWalletEditorFieldReveal(idx))
                .padding(Padding::from([6, 8]))
                .style(ghost_btn(tokens)),
            );
        }

        field_row = field_row
            .push(
                checkbox(f.is_secret)
                    .label(tr(lang, Key::SecretField))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(move |v| Message::WalletEditorFieldSecretChanged(idx, v)),
            )
            .push(
                button(icon(Icon::Trash, 13.0, tokens.danger))
                    .on_press(Message::WalletEditorRemoveField(idx))
                    .padding(Padding::from([6, 8]))
                    .style(ghost_danger_btn(tokens)),
            );

        fields_col = fields_col.push(field_row);
    }

    let name_empty = ed.name.trim().is_empty();
    let save_btn = if saving || name_empty {
        button(t(lang, if saving { Key::Saving } else { Key::Save }).size(13))
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Save).size(13))
            .on_press(Message::SaveWallet)
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    };

    let mut form = column![
        row![
            t(lang, title_key).size(20),
            space::horizontal(),
            button(t(lang, Key::Cancel).size(12))
                .on_press(Message::CancelWalletEdit)
                .padding(Padding::from([6, 12]))
                .style(ghost_btn(tokens)),
        ]
        .align_y(Alignment::Center),
        hairline(tokens),
        t(lang, Key::WalletName).size(11).color(tokens.text_muted),
        input(tr(lang, Key::WalletName), &ed.name, lang)
            .on_input(Message::WalletEditorNameChanged)
            .padding(8)
            .style(input_style(tokens)),
    ]
    .spacing(10)
    .align_x(lang.col_align());

    if name_empty {
        form = form.push(
            t(lang, Key::WalletNameRequired)
                .size(11)
                .color(tokens.text_muted),
        );
    }

    form.push(t(lang, Key::WalletType).size(11).color(tokens.text_muted))
        .push(type_row)
        .push(fields_col)
        .push(
            row![
                button(t(lang, Key::AddField).size(12))
                    .on_press(Message::WalletEditorAddField)
                    .padding(Padding::from([7, 12]))
                    .style(secondary_btn(tokens)),
                space::horizontal(),
                save_btn,
            ]
            .align_y(Alignment::Center),
        )
        .into()
}
