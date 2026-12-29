use std::collections::HashSet;

use iced::widget::{
    button, checkbox, column, container, row, rule, scrollable, space, text,
};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::vault::{VaultPayload, Wallet};

use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    card_style, danger_btn, input_style, list_item_btn, primary_btn, secondary_btn, surface_style,
    ThemeTokens,
};
use crate::views::badge;
use crate::{Message, WalletEditorState};

const WALLET_TYPES: [(&str, Key); 3] = [
    ("CREDIT_CARD", Key::TypeCreditCard),
    ("BANK_ACCOUNT", Key::TypeBankAccount),
    ("CRYPTO", Key::TypeCrypto),
];

#[allow(clippy::too_many_arguments)]
pub fn wallets_view<'a>(
    payload: &'a VaultPayload,
    selected_wallet_id: Option<&'a str>,
    revealed_fields: &'a HashSet<(String, usize)>,
    editor: Option<&'a WalletEditorState>,
    wallets_pro_enabled: bool,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let add_btn: Element<'a, Message> = if wallets_pro_enabled {
        button(
            row![
                icon(Icon::Plus, 14.0, tokens.accent_text),
                t(lang, Key::AddWallet).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::StartAddWallet)
        .padding(Padding::from([8, 12]))
        .style(primary_btn(tokens))
        .into()
    } else {
        row![
            badge(tr(lang, Key::ProRequired), tokens.warning),
            button(t(lang, Key::AddWallet).size(12))
                .padding(Padding::from([8, 10]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    };

    let mut list_col = column![].spacing(6).padding(2);
    if payload.wallets.is_empty() {
        list_col = list_col.push(
            container(t(lang, Key::NoWallets).size(13).color(tokens.text_muted)).padding(14),
        );
    } else {
        for w in &payload.wallets {
            let selected = selected_wallet_id == Some(w.id.as_str()) && editor.is_none();
            let wtype = if w.wallet_type.is_empty() {
                "CRYPTO"
            } else {
                w.wallet_type.as_str()
            };
            let item = column![
                row![
                    txt_lang(&w.name, lang).size(14),
                    space::horizontal(),
                    badge(wtype, tokens.accent),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                txt(format!("{} {}", w.fields.len(), tr(lang, Key::FieldsCount)))
                    .size(11)
                    .color(tokens.text_muted),
            ]
            .spacing(3);
            list_col = list_col.push(
                button(item)
                    .on_press(Message::SelectWallet(w.id.clone()))
                    .width(Length::Fill)
                    .padding(Padding::from([9, 10]))
                    .style(list_item_btn(tokens, selected)),
            );
        }
    }

    let left_pane = container(
        column![
            row![
                icon(Icon::Wallet, 16.0, tokens.accent),
                t(lang, Key::TabWallets).size(16),
                space::horizontal(),
                add_btn,
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            scrollable(list_col).height(Length::Fill),
        ]
        .spacing(8)
        .height(Length::Fill),
    )
    .width(Length::Fixed(280.0))
    .height(Length::Fill)
    .padding(10)
    .style(surface_style(tokens));

    let right_pane: Element<'a, Message> = if let Some(ed) = editor {
        wallet_editor_panel(ed, saving, lang, tokens)
    } else if let Some(id) = selected_wallet_id {
        if let Some(w) = payload.get_wallet(id) {
            wallet_detail_panel(w, revealed_fields, wallets_pro_enabled, lang, tokens)
        } else {
            empty_wallet_panel(lang, tokens)
        }
    } else {
        empty_wallet_panel(lang, tokens)
    };

    let right_container = container(scrollable(right_pane).height(Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(16)
        .style(card_style(tokens));

    row![left_pane, right_container]
        .spacing(12)
        .height(Length::Fill)
        .into()
}

fn empty_wallet_panel<'a>(lang: Lang, tokens: ThemeTokens) -> Element<'a, Message> {
    container(
        column![
            icon(Icon::Wallet, 28.0, tokens.text_muted),
            t(lang, Key::SelectEntry).size(15).color(tokens.text_muted),
        ]
        .spacing(10)
        .align_x(Alignment::Center),
    )
    .height(Length::Shrink)
    .padding(Padding::from([64, 16]))
    .center_x(Length::Fill)
    .into()
}

fn wallet_detail_panel<'a>(
    wallet: &'a Wallet,
    revealed_fields: &'a HashSet<(String, usize)>,
    wallets_pro_enabled: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut actions = row![].spacing(8).align_y(Alignment::Center);
    if wallets_pro_enabled {
        actions = actions.push(
            button(t(lang, Key::Edit).size(12))
                .on_press(Message::StartEditWallet(wallet.id.clone()))
                .padding(Padding::from([7, 12]))
                .style(secondary_btn(tokens)),
        );
    } else {
        actions = actions.push(badge(tr(lang, Key::ProRequired), tokens.warning));
    }
    actions = actions.push(
        button(icon(Icon::Trash, 14.0, tokens.danger))
            .on_press(Message::DeleteWallet(wallet.id.clone()))
            .padding(Padding::from([7, 10]))
            .style(danger_btn(tokens)),
    );

    let mut col = column![
        row![
            column![
                txt_lang(&wallet.name, lang).size(20),
                badge(
                    if wallet.wallet_type.is_empty() {
                        "CRYPTO"
                    } else {
                        wallet.wallet_type.as_str()
                    },
                    tokens.accent
                ),
            ]
            .spacing(4)
            .align_x(lang.col_align()),
            space::horizontal(),
            actions,
        ]
        .align_y(Alignment::Center),
        rule::horizontal(1),
    ]
    .spacing(10);

    for (idx, field) in wallet.fields.iter().enumerate() {
        let is_revealed = revealed_fields.contains(&(wallet.id.clone(), idx));
        let display_val = if field.is_secret && !is_revealed {
            "••••••••••••".to_string()
        } else {
            field.value.clone()
        };

        let mut field_row = row![
            column![
                txt_lang(&field.name, lang)
                    .size(11)
                    .color(tokens.text_muted),
                txt_lang(display_val, lang).size(14),
            ]
            .spacing(3)
            .width(Length::Fill),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if field.is_secret {
            field_row = field_row.push(
                button(icon(Icon::Eye, 13.0, tokens.text))
                    .on_press(Message::ToggleWalletFieldReveal(wallet.id.clone(), idx))
                    .padding(Padding::from([6, 9]))
                    .style(secondary_btn(tokens)),
            );
        }

        field_row = field_row.push(
            button(
                row![
                    icon(Icon::Copy, 13.0, tokens.accent_text),
                    t(lang, Key::Copy).size(12),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::CopySecret {
                label: format!("{} {}", wallet.name, field.name),
                value: field.value.clone(),
            })
            .padding(Padding::from([6, 10]))
            .style(primary_btn(tokens)),
        );

        col = col.push(
            container(field_row)
                .padding(12)
                .width(Length::Fill)
                .style(surface_style(tokens)),
        );
    }

    col.into()
}

fn wallet_editor_panel<'a>(
    ed: &'a WalletEditorState,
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
        fields_col = fields_col.push(
            row![
                input(tr(lang, Key::FieldName), &f.name, lang)
                    .on_input(move |v| Message::WalletEditorFieldNameChanged(idx, v))
                    .padding(7)
                    .style(input_style(tokens))
                    .width(Length::Fixed(140.0)),
                input(tr(lang, Key::FieldValue), &f.value, lang)
                    .on_input(move |v| Message::WalletEditorFieldValueChanged(idx, v))
                    .padding(7)
                    .style(input_style(tokens))
                    .width(Length::Fill),
                checkbox(f.is_secret)
                    .label(tr(lang, Key::SecretField))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(move |v| Message::WalletEditorFieldSecretChanged(idx, v)),
                button(icon(Icon::Trash, 13.0, tokens.danger))
                    .on_press(Message::WalletEditorRemoveField(idx))
                    .padding(Padding::from([6, 8]))
                    .style(danger_btn(tokens)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );
    }

    let save_btn = if saving {
        button(t(lang, Key::Saving).size(13))
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Save).size(13))
            .on_press(Message::SaveWallet)
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    };

    column![
        row![
            t(lang, title_key).size(18),
            space::horizontal(),
            button(t(lang, Key::Cancel).size(12))
                .on_press(Message::CancelWalletEdit)
                .padding(Padding::from([7, 12]))
                .style(secondary_btn(tokens)),
        ]
        .align_y(Alignment::Center),
        rule::horizontal(1),
        t(lang, Key::WalletName).size(11).color(tokens.text_muted),
        input(tr(lang, Key::WalletName), &ed.name, lang)
            .on_input(Message::WalletEditorNameChanged)
            .padding(8)
            .style(input_style(tokens)),
        t(lang, Key::WalletType).size(11).color(tokens.text_muted),
        type_row,
        fields_col,
        row![
            button(t(lang, Key::AddField).size(12))
                .on_press(Message::WalletEditorAddField)
                .padding(Padding::from([7, 12]))
                .style(secondary_btn(tokens)),
            space::horizontal(),
            save_btn,
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(10)
    .into()
}
