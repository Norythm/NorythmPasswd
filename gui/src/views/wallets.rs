use std::collections::HashSet;

use iced::widget::{
    button, checkbox, column, container, mouse_area, row, scrollable, space, text, Space,
};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Padding};
use masterpasswd_core::vault::{VaultPayload, Wallet};

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::paths::ViewMode;
use crate::theme::{
    accent_bar_style, account_card_btn, active_mono_font, active_ui_font_semibold,
    avatar_color_for_tokens, avatar_style, detail_row_style, docked_inspector_style, ghost_btn,
    ghost_danger_btn, hero_avatar_style, input_style, primary_btn, resize_handle_style,
    secondary_btn, sz, with_alpha, ThemeTokens,
};
use crate::views::logins::grid_columns_for_width;
use crate::views::{
    badge, copy_btn_ghost, count_label, empty_state_card, full_width_sheet, hairline, pro_badge_btn,
};
use crate::widgets::ellipsis_text;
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

fn wallet_type_color(raw: &str, tokens: ThemeTokens) -> Color {
    match raw {
        "CREDIT_CARD" => tokens.accent,
        "BANK_ACCOUNT" => tokens.success,
        "CRYPTO" | "" => tokens.pro_accent,
        _ => tokens.accent,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn wallets_view<'a>(
    payload: &'a VaultPayload,
    search_query: &'a str,
    selected_wallet_id: Option<&'a str>,
    view_mode: ViewMode,
    revealed_fields: &'a HashSet<(String, usize)>,
    revealed_editor_fields: &'a HashSet<usize>,
    editor: Option<&'a WalletEditorState>,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    inspector_slide: f32,
    inspector_progress: f32,
    inspector_width: f32,
    resizing_inspector: bool,
    workspace_width: f32,
    wallets_pro_enabled: bool,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let inspector_active = editor.is_some()
        || selected_wallet_id
            .and_then(|id| payload.get_wallet(id))
            .is_some();
    let show_inspector = inspector_active || inspector_progress > 0.02;
    let narrow_single_pane = workspace_width < 760.0;

    if narrow_single_pane && inspector_active {
        let body = build_wallet_inspector_content(
            payload,
            selected_wallet_id,
            editor,
            revealed_fields,
            revealed_editor_fields,
            pending_confirm,
            active_copied_id,
            inspector_slide,
            wallets_pro_enabled,
            saving,
            lang,
            tokens,
        );
        return container(scrollable(body).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(docked_inspector_style(tokens))
            .into();
    }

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

    let effective_inspector_w = if show_inspector {
        (inspector_width * inspector_progress.clamp(0.0, 1.0)).max(0.0)
    } else {
        0.0
    };
    let browse_avail_w = (workspace_width - effective_inspector_w - 48.0).max(320.0);

    let bold = active_ui_font_semibold();
    let header_row = row![
        icon(Icon::Wallet, 15.0, tokens.accent),
        t(lang, Key::TabWallets).size(sz(15.0)).font(bold),
        count_label(filtered_wallets.len().to_string(), tokens),
        space::horizontal(),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut browse_col = column![header_row].spacing(14).width(Length::Fill);

    if payload.wallets.is_empty() {
        let cta: Option<Element<'a, Message>> = if wallets_pro_enabled {
            Some(
                button(
                    row![
                        icon(Icon::Plus, 13.5, tokens.accent_text),
                        t(lang, Key::AddWallet).size(12.5).font(bold),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::StartAddWallet)
                .padding(Padding::from([10, 18]))
                .style(primary_btn(tokens))
                .into(),
            )
        } else {
            Some(pro_badge_btn(lang, tokens))
        };
        browse_col = browse_col.push(empty_state_card(
            Icon::Wallet,
            tr(lang, Key::NoWallets),
            tr(lang, Key::EmptyWalletsHint),
            cta,
            tokens,
        ));
    } else if filtered_wallets.is_empty() {
        browse_col = browse_col.push(empty_state_card(
            Icon::Search,
            tr(lang, Key::NoMatches),
            tr(lang, Key::EmptyWalletsHint),
            None,
            tokens,
        ));
    } else {
        match view_mode {
            ViewMode::Grid => {
                let cols = grid_columns_for_width(browse_avail_w);
                let mut grid = column![].spacing(12).width(Length::Fill);
                for chunk in filtered_wallets.chunks(cols) {
                    let mut grid_row = row![].spacing(12).width(Length::Fill);
                    for w in chunk {
                        grid_row = grid_row.push(wallet_grid_card(
                            w,
                            selected_wallet_id,
                            editor.is_some(),
                            lang,
                            tokens,
                        ));
                    }
                    for _ in chunk.len()..cols {
                        grid_row = grid_row.push(Space::new().width(Length::Fill));
                    }
                    grid = grid.push(grid_row);
                }
                browse_col = browse_col.push(grid);
            }
            ViewMode::List => {
                let mut list = column![].spacing(6).width(Length::Fill);
                for w in filtered_wallets {
                    list = list.push(wallet_list_row(
                        w,
                        selected_wallet_id,
                        editor.is_some(),
                        lang,
                        tokens,
                    ));
                }
                browse_col = browse_col.push(list);
            }
        }
    }

    let browse_pane = scrollable(full_width_sheet(browse_col, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill);

    if !show_inspector || effective_inspector_w < 24.0 {
        return browse_pane.into();
    }

    let inspector_body = build_wallet_inspector_content(
        payload,
        selected_wallet_id,
        editor,
        revealed_fields,
        revealed_editor_fields,
        pending_confirm,
        active_copied_id,
        inspector_slide,
        wallets_pro_enabled,
        saving,
        lang,
        tokens,
    );

    let inspector_panel = container(
        scrollable(inspector_body)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(effective_inspector_w))
    .height(Length::Fill)
    .style(docked_inspector_style(tokens));

    let splitter = mouse_area(
        container(
            container(Space::new())
                .width(Length::Fixed(if resizing_inspector { 2.5 } else { 1.0 }))
                .height(Length::Fill)
                .style(resize_handle_style(tokens, resizing_inspector)),
        )
        .width(Length::Fixed(6.0))
        .height(Length::Fill)
        .center_x(Length::Fixed(6.0)),
    )
    .on_press(Message::StartInspectorResize)
    .interaction(mouse::Interaction::ResizingHorizontally);

    if lang.is_rtl() {
        row![inspector_panel, splitter, browse_pane]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        row![browse_pane, splitter, inspector_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

fn wallet_grid_card<'a>(
    w: &'a Wallet,
    selected_wallet_id: Option<&'a str>,
    editor_open: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let selected = !editor_open && selected_wallet_id == Some(w.id.as_str());
    let wcolor = wallet_type_color(&w.wallet_type, tokens);
    let wtype = wallet_type_label(&w.wallet_type, lang);
    let initial = w
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "W".to_string());

    let avatar = container(txt(initial).size(sz(15.0)).font(bold).color(wcolor))
        .width(Length::Fixed(38.0))
        .height(Length::Fixed(38.0))
        .center_x(Length::Fixed(38.0))
        .center_y(Length::Fixed(38.0))
        .style(avatar_style(wcolor));

    let top_strip = container(Space::new())
        .width(Length::Fill)
        .height(Length::Fixed(3.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(with_alpha(
                wcolor,
                if selected { 0.95 } else { 0.55 },
            ))),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        });

    let card_inner = column![
        top_strip,
        row![
            avatar,
            column![
                ellipsis_text(&w.name).size(sz(14.0)).font(bold),
                txt(format!("{} {}", w.fields.len(), tr(lang, Key::FieldsCount)))
                    .size(sz(11.5))
                    .color(tokens.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![badge(wtype, wcolor), space::horizontal()].align_y(Alignment::Center),
    ]
    .spacing(10);

    button(card_inner)
        .on_press(Message::SelectWallet(w.id.clone()))
        .width(Length::Fill)
        .padding(Padding::from([14, 16]))
        .style(account_card_btn(tokens, wcolor, selected))
        .into()
}

fn wallet_list_row<'a>(
    w: &'a Wallet,
    selected_wallet_id: Option<&'a str>,
    editor_open: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let selected = !editor_open && selected_wallet_id == Some(w.id.as_str());
    let wcolor = wallet_type_color(&w.wallet_type, tokens);
    let wtype = wallet_type_label(&w.wallet_type, lang);
    let initial = w
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "W".to_string());

    let avatar = container(txt(initial).size(sz(13.5)).font(bold).color(wcolor))
        .width(Length::Fixed(34.0))
        .height(Length::Fixed(34.0))
        .center_x(Length::Fixed(34.0))
        .center_y(Length::Fixed(34.0))
        .style(avatar_style(wcolor));

    let strip = container(Space::new())
        .width(Length::Fixed(3.0))
        .height(Length::Fixed(24.0))
        .style(accent_bar_style(with_alpha(
            wcolor,
            if selected { 1.0 } else { 0.65 },
        )));

    let inner = row![
        strip,
        avatar,
        column![
            ellipsis_text(&w.name).size(sz(13.5)).font(bold),
            txt(format!("{} {}", w.fields.len(), tr(lang, Key::FieldsCount)))
                .size(sz(11.5))
                .color(tokens.text_muted),
        ]
        .spacing(1)
        .width(Length::Fill),
        badge(wtype, wcolor),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    button(inner)
        .on_press(Message::SelectWallet(w.id.clone()))
        .width(Length::Fill)
        .padding(Padding::from([9, 12]))
        .style(account_card_btn(tokens, wcolor, selected))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn build_wallet_inspector_content<'a>(
    payload: &'a VaultPayload,
    selected_wallet_id: Option<&'a str>,
    editor: Option<&'a WalletEditorState>,
    revealed_fields: &'a HashSet<(String, usize)>,
    revealed_editor_fields: &'a HashSet<usize>,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    inspector_slide: f32,
    wallets_pro_enabled: bool,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = if let Some(ed) = editor {
        wallet_editor_inspector(ed, revealed_editor_fields, saving, lang, tokens)
    } else if let Some(id) = selected_wallet_id {
        if let Some(w) = payload.get_wallet(id) {
            wallet_detail_inspector(
                w,
                revealed_fields,
                pending_confirm,
                active_copied_id,
                wallets_pro_enabled,
                lang,
                tokens,
            )
        } else {
            Space::new().into()
        }
    } else {
        Space::new().into()
    };

    container(body)
        .width(Length::Fill)
        .padding(Padding {
            top: 18.0 + inspector_slide,
            right: 20.0,
            bottom: 24.0,
            left: 20.0,
        })
        .into()
}

#[allow(clippy::too_many_arguments)]
fn wallet_detail_inspector<'a>(
    wallet: &'a Wallet,
    revealed_fields: &'a HashSet<(String, usize)>,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    wallets_pro_enabled: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let bold = active_ui_font_semibold();
    let mut actions = row![].spacing(6).align_y(Alignment::Center);
    if wallets_pro_enabled {
        actions = actions.push(
            button(
                row![
                    icon(Icon::Edit, 13.0, tokens.text_muted),
                    t(lang, Key::Edit).size(sz(11.5)),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::StartEditWallet(wallet.id.clone()))
            .padding(Padding::from([6, 11]))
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
                button(t(lang, Key::ConfirmDelete).size(sz(11.5)))
                    .on_press(Message::DeleteWallet(wallet.id.clone()))
                    .padding(Padding::from([6, 10]))
                    .style(ghost_danger_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Cancel).size(sz(11.5)))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([6, 9]))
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

    actions = actions.push(
        button(icon(Icon::Close, 15.0, tokens.text_muted))
            .on_press(Message::CloseInspector)
            .padding(Padding::from([6, 7]))
            .style(ghost_btn(tokens)),
    );

    let av_color = avatar_color_for_tokens(&wallet.name, tokens);
    let wcolor = wallet_type_color(&wallet.wallet_type, tokens);
    let initial = wallet
        .name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "W".to_string());
    let avatar = container(txt(initial).size(sz(22.0)).font(bold).color(av_color))
        .width(Length::Fixed(50.0))
        .height(Length::Fixed(50.0))
        .center_x(Length::Fixed(50.0))
        .center_y(Length::Fixed(50.0))
        .style(hero_avatar_style(av_color));

    let header = column![
        row![space::horizontal(), actions].align_y(Alignment::Center),
        row![
            avatar,
            column![
                txt_lang(&wallet.name, lang).size(sz(20.0)).font(bold),
                badge(wallet_type_label(wallet.wallet_type.as_str(), lang), wcolor),
            ]
            .spacing(6)
            .align_x(lang.col_align())
            .width(Length::Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    let mut fields_col = column![].spacing(8);
    for (idx, field) in wallet.fields.iter().enumerate() {
        let is_revealed = revealed_fields.contains(&(wallet.id.clone(), idx));
        let display_val = if field.is_secret && !is_revealed {
            "••••••••••••".to_string()
        } else {
            field.value.clone()
        };

        let val_widget = if (!field.is_secret || is_revealed) && display_val.is_ascii() {
            txt(display_val).size(sz(13.5)).font(mono)
        } else {
            txt_lang(display_val, lang).size(sz(13.5))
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

    column![header, hairline(tokens), fields_col]
        .spacing(16)
        .into()
}

fn wallet_editor_inspector<'a>(
    ed: &'a WalletEditorState,
    revealed_editor_fields: &'a HashSet<usize>,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let title_key = if ed.id.is_some() {
        Key::EditWallet
    } else {
        Key::AddWallet
    };

    let mut type_row = row![].spacing(6);
    for (type_id, label_key) in WALLET_TYPES {
        let active = ed.wallet_type == type_id;
        type_row = type_row.push(
            button(t(lang, label_key).size(12.0).font(bold))
                .on_press(Message::WalletEditorTypeChanged(type_id.to_string()))
                .padding(Padding::from([8, 12]))
                .style(if active {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        );
    }

    let mut fields_col = column![].spacing(10);
    for (idx, f) in ed.fields.iter().enumerate() {
        let field_revealed = revealed_editor_fields.contains(&idx);
        let mut val_row = row![
            input(tr(lang, Key::FieldValue), &f.value, lang)
                .on_input(move |v| Message::WalletEditorFieldValueChanged(idx, v))
                .secure(f.is_secret && !field_revealed)
                .padding(Padding::from([10, 12]))
                .style(input_style(tokens))
                .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if f.is_secret {
            val_row = val_row.push(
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
                .padding(Padding::from([8, 10]))
                .style(ghost_btn(tokens)),
            );
        }

        let field_block = container(
            column![
                row![
                    input(tr(lang, Key::FieldName), &f.name, lang)
                        .on_input(move |v| Message::WalletEditorFieldNameChanged(idx, v))
                        .padding(Padding::from([10, 12]))
                        .style(input_style(tokens))
                        .width(Length::Fill),
                    checkbox(f.is_secret)
                        .label(tr(lang, Key::SecretField))
                        .text_shaping(text::Shaping::Advanced)
                        .on_toggle(move |v| Message::WalletEditorFieldSecretChanged(idx, v)),
                    button(icon(Icon::Trash, 13.0, tokens.danger))
                        .on_press(Message::WalletEditorRemoveField(idx))
                        .padding(Padding::from([8, 9]))
                        .style(ghost_danger_btn(tokens)),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                val_row,
            ]
            .spacing(8),
        )
        .padding(Padding::from([10, 12]))
        .width(Length::Fill)
        .style(detail_row_style(tokens));

        fields_col = fields_col.push(field_block);
    }

    let name_empty = ed.name.trim().is_empty();
    let save_btn = if saving || name_empty {
        button(
            t(lang, if saving { Key::Saving } else { Key::Save })
                .size(13)
                .font(bold),
        )
        .padding(Padding::from([10, 20]))
        .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Save).size(13).font(bold))
            .on_press(Message::SaveWallet)
            .padding(Padding::from([10, 20]))
            .style(primary_btn(tokens))
    };

    let mut form = column![
        row![
            t(lang, title_key).size(sz(17.0)).font(bold),
            space::horizontal(),
            button(t(lang, Key::Cancel).size(12))
                .on_press(Message::CancelWalletEdit)
                .padding(Padding::from([7, 12]))
                .style(ghost_btn(tokens)),
            button(icon(Icon::Close, 14.0, tokens.text_muted))
                .on_press(Message::CancelWalletEdit)
                .padding(Padding::from([7, 8]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        hairline(tokens),
        t(lang, Key::WalletName).size(11).color(tokens.text_muted),
        input(tr(lang, Key::WalletName), &ed.name, lang)
            .on_input(Message::WalletEditorNameChanged)
            .padding(Padding::from([10, 12]))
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
        .push(hairline(tokens))
        .push(fields_col)
        .push(hairline(tokens))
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
