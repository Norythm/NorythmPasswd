use iced::widget::{
    button, column, container, row, rule, scrollable, space, Space,
};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::license::{LicensePlan, LicenseStatus};

use crate::i18n::{input, t, tr, txt, txt_block, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    card_style, danger_btn, input_style, primary_btn, secondary_btn, surface_style, AppTheme,
    ThemeTokens,
};
use crate::views::badge;
use crate::Message;

const AUTO_LOCK_PRESETS: [(u64, &str); 6] = [
    (60, "1m"),
    (300, "5m"),
    (900, "15m"),
    (1800, "30m"),
    (3600, "60m"),
    (0, "Never"),
];

#[allow(clippy::too_many_arguments)]
pub fn settings_view<'a>(
    lang: Lang,
    current_theme: AppTheme,
    pro_themes_enabled: bool,
    auto_lock_secs: u64,
    license_status: &'a LicenseStatus,
    license_input: &'a str,
    pw_current: &'a str,
    pw_new: &'a str,
    pw_confirm: &'a str,
    pw_change_busy: bool,
    is_dev_pro: bool,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    // 1. Language card
    let lang_card = container(
        row![
            icon(Icon::Globe, 16.0, tokens.accent),
            t(lang, Key::Language).size(15),
            space::horizontal(),
            button(txt("EN").size(12))
                .on_press(Message::SetLang(Lang::En))
                .padding(Padding::from([7, 14]))
                .style(if lang == Lang::En {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
            button(txt("عربي").size(12))
                .on_press(Message::SetLang(Lang::Ar))
                .padding(Padding::from([7, 14]))
                .style(if lang == Lang::Ar {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    )
    .padding(14)
    .width(Length::Fill)
    .style(card_style(tokens));

    // 2. Theme grid (2 rows x 3 columns)
    let mut row1 = row![].spacing(8);
    let mut row2 = row![].spacing(8);
    for (idx, theme) in AppTheme::ALL.iter().copied().enumerate() {
        let selected = theme == current_theme;
        let allowed = theme.can_use(pro_themes_enabled);
        let preview = theme.tokens();

        let mut tile_header = row![
            container(Space::new())
                .width(Length::Fixed(14.0))
                .height(Length::Fixed(14.0))
                .style(move |_| container::Style {
                    background: Some(iced::Background::Color(preview.accent)),
                    border: iced::Border {
                        color: preview.border,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                }),
            txt(theme.display_name()).size(13),
            space::horizontal(),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        if theme.is_pro() {
            tile_header = tile_header.push(badge(tr(lang, Key::ProTier), tokens.warning));
        }

        let mut btn = button(tile_header)
            .width(Length::Fill)
            .padding(Padding::from([10, 12]))
            .style(if selected {
                primary_btn(tokens)
            } else {
                secondary_btn(tokens)
            });
        if allowed {
            btn = btn.on_press(Message::SetTheme(theme));
        }

        if idx < 3 {
            row1 = row1.push(btn);
        } else {
            row2 = row2.push(btn);
        }
    }

    let theme_card = container(
        column![t(lang, Key::Theme).size(15), row1, row2].spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(card_style(tokens));

    // 3. Auto-Lock selector
    let mut lock_row = row![].spacing(6);
    for (secs, label) in AUTO_LOCK_PRESETS {
        let active = auto_lock_secs == secs;
        let text_label = if secs == 0 {
            tr(lang, Key::Never)
        } else {
            label
        };
        lock_row = lock_row.push(
            button(txt(text_label).size(12))
                .on_press(Message::SetAutoLock(secs))
                .padding(Padding::from([7, 12]))
                .style(if active {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        );
    }

    let autolock_card = container(
        column![
            row![
                icon(Icon::Lock, 15.0, tokens.accent),
                t(lang, Key::AutoLock).size(15),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            lock_row,
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(card_style(tokens));

    // 4. Offline Ed25519 License card
    let (status_badge_text, status_color) = match license_status {
        LicenseStatus::Active(_) => (tr(lang, Key::StatusActive), tokens.success),
        LicenseStatus::Expired(_) => (tr(lang, Key::StatusExpired), tokens.warning),
        LicenseStatus::Unlicensed => (tr(lang, Key::StatusUnlicensed), tokens.text_muted),
        LicenseStatus::Invalid(_) => (tr(lang, Key::StatusInvalid), tokens.danger),
    };

    let mut lic_header = row![
        icon(Icon::Shield, 16.0, tokens.accent),
        t(lang, Key::License).size(15),
        space::horizontal(),
        badge(status_badge_text, status_color),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if is_dev_pro {
        lic_header = lic_header.push(badge(tr(lang, Key::DevProBadge), tokens.success));
    }

    let mut lic_col = column![lic_header].spacing(10);

    match license_status {
        LicenseStatus::Active(claims) | LicenseStatus::Expired(claims) => {
            let plan_str = match claims.plan {
                LicensePlan::Lifetime => tr(lang, Key::Lifetime).to_string(),
                LicensePlan::Yearly => "Yearly".to_string(),
                LicensePlan::Monthly => "Monthly".to_string(),
            };
            let exp_str = match claims.expires_at {
                Some(dt) => dt.format("%Y-%m-%d").to_string(),
                None => tr(lang, Key::Lifetime).to_string(),
            };
            lic_col = lic_col.push(
                container(
                    column![
                        row![
                            t(lang, Key::LicensedTo)
                                .size(12)
                                .color(tokens.text_muted),
                            space::horizontal(),
                            txt(&claims.sub).size(13),
                        ],
                        row![
                            t(lang, Key::PlanLabel)
                                .size(12)
                                .color(tokens.text_muted),
                            space::horizontal(),
                            txt(plan_str).size(13),
                        ],
                        row![
                            t(lang, Key::ExpiresLabel)
                                .size(12)
                                .color(tokens.text_muted),
                            space::horizontal(),
                            txt(exp_str).size(13),
                        ],
                    ]
                    .spacing(6),
                )
                .padding(10)
                .width(Length::Fill)
                .style(surface_style(tokens)),
            );
        }
        LicenseStatus::Invalid(reason) => {
            lic_col = lic_col.push(txt_block(reason, lang).size(12).color(tokens.danger));
        }
        LicenseStatus::Unlicensed => {}
    }

    lic_col = lic_col.push(
        row![
            input(tr(lang, Key::LicenseKeyPlaceholder), license_input, lang)
                .on_input(Message::LicenseInputChanged)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(t(lang, Key::Activate).size(12))
                .on_press(Message::ActivateLicense)
                .padding(Padding::from([8, 14]))
                .style(primary_btn(tokens)),
            button(t(lang, Key::Remove).size(12))
                .on_press(Message::RemoveLicense)
                .padding(Padding::from([8, 12]))
                .style(danger_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );

    let license_card = container(lic_col)
        .padding(14)
        .width(Length::Fill)
        .style(card_style(tokens));

    // 5. Security -> Change Master Password card
    let pw_btn = if pw_change_busy {
        button(t(lang, Key::UpdatingPassword).size(13))
            .padding(Padding::from([9, 16]))
            .style(primary_btn(tokens))
    } else {
        button(
            row![
                icon(Icon::Key, 14.0, tokens.accent_text),
                t(lang, Key::UpdatePassword).size(13),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::SubmitChangePassword)
        .padding(Padding::from([9, 16]))
        .style(primary_btn(tokens))
    };

    let change_pw_card = container(
        column![
            row![
                icon(Icon::Key, 16.0, tokens.accent),
                t(lang, Key::ChangePassword).size(15),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            input(tr(lang, Key::CurrentPassword), pw_current, lang)
                .on_input(Message::PwCurrentChanged)
                .secure(true)
                .padding(8)
                .style(input_style(tokens)),
            input(tr(lang, Key::NewPassword), pw_new, lang)
                .on_input(Message::PwNewChanged)
                .secure(true)
                .padding(8)
                .style(input_style(tokens)),
            input(tr(lang, Key::ConfirmNewPassword), pw_confirm, lang)
                .on_input(Message::PwConfirmChanged)
                .on_submit(Message::SubmitChangePassword)
                .secure(true)
                .padding(8)
                .style(input_style(tokens)),
            row![space::horizontal(), pw_btn],
        ]
        .spacing(10),
    )
    .padding(14)
    .width(Length::Fill)
    .style(card_style(tokens));

    let content = column![
        row![
            icon(Icon::Settings, 18.0, tokens.accent),
            t(lang, Key::TabSettings).size(20),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        rule::horizontal(1),
        lang_card,
        theme_card,
        autolock_card,
        change_pw_card,
        license_card,
    ]
    .spacing(12);

    scrollable(content).height(Length::Fill).into()
}
