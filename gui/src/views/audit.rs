use iced::widget::{button, column, container, progress_bar, row, scrollable, space, Space};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::audit::{AuditReport, BreachedEntry};
use masterpasswd_core::vault::VaultPayload;

use crate::brand_icons::service_avatar;
use crate::i18n::{t, tr, txt, txt_block, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    active_ui_font_semibold, avatar_color_for_tokens, banner_style, flat_row_btn, ghost_btn,
    glass_card_style, primary_btn, progress_style, secondary_btn, subtle_tile_style, sz,
    ThemeTokens,
};
use crate::views::logins::strength_tier_label;
use crate::views::{badge, count_label, empty_state_card, full_width_sheet, hairline, pro_badge_btn};
use crate::Message;

fn audit_platform_display<'a>(id: &'a str, payload: Option<&'a VaultPayload>) -> &'a str {
    payload.map(|p| p.login_display_name(id)).unwrap_or(id)
}

fn audit_platform_avatar<'a>(
    platform_id: &str,
    payload: Option<&'a VaultPayload>,
    size: f32,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let display = audit_platform_display(platform_id, payload);
    let custom_icon = payload
        .and_then(|p| p.vault.get(platform_id))
        .and_then(|e| e.icon.as_deref());
    let fallback = avatar_color_for_tokens(display, tokens);
    service_avatar(display, custom_icon, size, fallback, false, tokens)
}

#[allow(clippy::too_many_arguments)]
pub fn audit_view<'a>(
    report: Option<&'a AuditReport>,
    payload: Option<&'a VaultPayload>,
    hibp_enabled: bool,
    hibp_running: bool,
    hibp_results: Option<&'a [BreachedEntry]>,
    hibp_error: Option<&'a str>,
    slide_offset: f32,
    workspace_width: f32,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let Some(report) = report else {
        return empty_state_card(
            Icon::ShieldCheck,
            tr(lang, Key::TabAudit),
            tr(lang, Key::EmptyLoginsHint),
            None,
            tokens,
        );
    };

    let bold = active_ui_font_semibold();
    let (score_color, score_tier_key) = if report.score >= 80 {
        (tokens.success, Key::AuditScoreExcellent)
    } else if report.score >= 50 {
        (tokens.warning, Key::AuditScoreFair)
    } else {
        (tokens.danger, Key::AuditScoreNeedsAttention)
    };

    let hibp_btn: Element<'a, Message> = if !hibp_enabled {
        row![
            pro_badge_btn(lang, tokens),
            button(t(lang, Key::RunHibp).size(12))
                .on_press(Message::OpenLicenseTab)
                .padding(Padding::from([7, 12]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else if hibp_running {
        button(t(lang, Key::ScanningHibp).size(12))
            .padding(Padding::from([7, 12]))
            .style(secondary_btn(tokens))
            .into()
    } else {
        button(
            row![
                icon(Icon::Shield, 13.0, tokens.accent_text),
                t(lang, Key::RunHibp).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::RunHibpCheck)
        .padding(Padding::from([7, 12]))
        .style(primary_btn(tokens))
        .into()
    };

    let hero_card = container(
        column![
            row![
                icon(Icon::ShieldCheck, 18.0, score_color),
                t(lang, Key::TabAudit).size(sz(17.0)).font(bold),
                badge(
                    format!("{} {}", report.total_entries, tr(lang, Key::AccountsLabel)),
                    tokens.accent,
                ),
                space::horizontal(),
                button(
                    row![
                        icon(Icon::Refresh, 13.0, tokens.text_muted),
                        t(lang, Key::Refresh).size(12),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::RefreshAudit)
                .padding(Padding::from([7, 10]))
                .style(ghost_btn(tokens)),
                hibp_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            hairline(tokens),
            row![
                column![
                    t(lang, Key::HealthScore)
                        .size(11)
                        .color(tokens.text_muted),
                    row![
                        txt(format!("{}", report.score))
                            .size(34)
                            .font(bold)
                            .color(score_color),
                        txt("/100").size(14).color(tokens.text_muted),
                    ]
                    .spacing(3)
                    .align_y(Alignment::End),
                ]
                .spacing(2),
                Space::new().width(16),
                column![
                    row![
                        badge(tr(lang, score_tier_key), score_color),
                        space::horizontal(),
                        txt(format!("{}%", report.score))
                            .size(12)
                            .color(score_color),
                    ]
                    .align_y(Alignment::Center),
                    progress_bar(0.0..=100.0, report.score as f32)
                        .girth(8.0)
                        .style(progress_style(tokens, score_color)),
                ]
                .spacing(8)
                .width(Length::Fill),
            ]
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .padding(Padding::from([16, 20]))
    .width(Length::Fill)
    .style(glass_card_style(tokens));

    let summary_row = row![
        metric_tile(
            tr(lang, Key::Weak),
            report.weak_entries.len(),
            tokens.danger,
            tokens
        ),
        metric_tile(
            tr(lang, Key::Reused),
            report.reused_groups.len(),
            tokens.warning,
            tokens
        ),
        metric_tile(
            tr(lang, Key::Stale),
            report.stale_entries.len(),
            tokens.warning,
            tokens
        ),
        metric_tile(
            tr(lang, Key::No2fa),
            report.missing_totp.len(),
            tokens.accent,
            tokens
        ),
    ]
    .spacing(12);

    let mut weak_col = column![row![
        t(lang, Key::Weak).size(sz(13.5)).font(bold),
        space::horizontal(),
        count_label(report.weak_entries.len().to_string(), tokens),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.weak_entries.is_empty() {
        weak_col = weak_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for w in &report.weak_entries {
            let disp = audit_platform_display(&w.platform, payload);
            weak_col = weak_col.push(
                button(
                    row![
                        audit_platform_avatar(&w.platform, payload, 22.0, tokens),
                        txt_lang(disp, lang).size(13),
                        space::horizontal(),
                        txt(format!(
                            "{} · {:.0}b",
                            strength_tier_label(w.tier, lang),
                            w.entropy_bits
                        ))
                        .size(11)
                        .color(tokens.danger),
                        icon(Icon::ChevronRight, 13.0, tokens.text_muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenLoginFromAudit(w.platform.clone()))
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(flat_row_btn(tokens, false)),
            );
        }
    }

    let mut reused_col = column![row![
        t(lang, Key::Reused).size(sz(13.5)).font(bold),
        space::horizontal(),
        count_label(report.reused_groups.len().to_string(), tokens),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.reused_groups.is_empty() {
        reused_col = reused_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for group in &report.reused_groups {
            let mut group_row = row![].spacing(6).align_y(Alignment::Center);
            for platform in &group.platforms {
                let disp = audit_platform_display(platform, payload);
                group_row = group_row.push(
                    button(
                        row![
                            audit_platform_avatar(platform, payload, 18.0, tokens),
                            txt_lang(disp, lang).size(12).color(tokens.warning),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::OpenLoginFromAudit(platform.clone()))
                    .padding(Padding::from([4, 9]))
                    .style(ghost_btn(tokens)),
                );
            }
            reused_col = reused_col.push(group_row);
        }
    }

    let mut stale_col = column![row![
        t(lang, Key::Stale).size(sz(13.5)).font(bold),
        space::horizontal(),
        count_label(report.stale_entries.len().to_string(), tokens),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.stale_entries.is_empty() {
        stale_col = stale_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for s in &report.stale_entries {
            let disp = audit_platform_display(&s.platform, payload);
            stale_col = stale_col.push(
                button(
                    row![
                        audit_platform_avatar(&s.platform, payload, 22.0, tokens),
                        txt_lang(disp, lang).size(13),
                        space::horizontal(),
                        txt(format!("{}d", s.age_days))
                            .size(11)
                            .color(tokens.warning),
                        icon(Icon::ChevronRight, 13.0, tokens.text_muted),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenLoginFromAudit(s.platform.clone()))
                .width(Length::Fill)
                .padding(Padding::from([7, 10]))
                .style(flat_row_btn(tokens, false)),
            );
        }
    }

    let mut totp_col = column![row![
        t(lang, Key::No2fa).size(sz(13.5)).font(bold),
        space::horizontal(),
        count_label(report.missing_totp.len().to_string(), tokens),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.missing_totp.is_empty() {
        totp_col = totp_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for chunk in report.missing_totp.chunks(3) {
            let mut chip_row = row![].spacing(6).align_y(Alignment::Center);
            for platform in chunk {
                let disp = audit_platform_display(platform, payload);
                chip_row = chip_row.push(
                    button(
                        row![
                            audit_platform_avatar(platform, payload, 18.0, tokens),
                            txt_lang(disp, lang).size(12).color(tokens.text_muted),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::OpenLoginFromAudit(platform.clone()))
                    .padding(Padding::from([4, 9]))
                    .style(ghost_btn(tokens)),
                );
            }
            totp_col = totp_col.push(chip_row);
        }
    }

    let weak_card = container(weak_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));
    let reused_card = container(reused_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));
    let stale_card = container(stale_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));
    let totp_card = container(totp_col)
        .padding(Padding::from([14, 16]))
        .width(Length::Fill)
        .style(glass_card_style(tokens));

    // Responsive 2-column finding cards
    let findings: Element<'a, Message> = if workspace_width >= 760.0 {
        column![
            row![weak_card, reused_card].spacing(12).width(Length::Fill),
            row![stale_card, totp_card].spacing(12).width(Length::Fill),
        ]
        .spacing(12)
        .width(Length::Fill)
        .into()
    } else {
        column![weak_card, reused_card, stale_card, totp_card]
            .spacing(12)
            .width(Length::Fill)
            .into()
    };

    let mut content = column![hero_card, summary_row, findings]
        .spacing(14)
        .width(Length::Fill);

    if let Some(err) = hibp_error {
        content = content.push(
            container(
                row![
                    icon(Icon::AlertCircle, 14.0, tokens.danger),
                    txt_block(err, lang).size(12).color(tokens.danger),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([10, 14]))
            .width(Length::Fill)
            .style(banner_style(tokens, tokens.danger)),
        );
    } else if let Some(breached) = hibp_results {
        let mut hibp_col = column![row![
            t(lang, Key::Breached).size(sz(13.5)).font(bold),
            space::horizontal(),
            badge(
                breached.len().to_string(),
                if breached.is_empty() {
                    tokens.success
                } else {
                    tokens.danger
                }
            ),
        ]
        .align_y(Alignment::Center)]
        .spacing(6);
        if breached.is_empty() {
            hibp_col = hibp_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
        } else {
            for b in breached {
                let disp = audit_platform_display(&b.platform, payload);
                hibp_col = hibp_col.push(
                    button(
                        row![
                            audit_platform_avatar(&b.platform, payload, 22.0, tokens),
                            txt_lang(disp, lang).size(13),
                            space::horizontal(),
                            txt(format!("{}x", b.breach_count))
                                .size(11)
                                .color(tokens.danger),
                            icon(Icon::ChevronRight, 13.0, tokens.text_muted),
                        ]
                        .spacing(8)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::OpenLoginFromAudit(b.platform.clone()))
                    .width(Length::Fill)
                    .padding(Padding::from([7, 10]))
                    .style(flat_row_btn(tokens, false)),
                );
            }
        }
        content = content.push(
            container(hibp_col)
                .padding(Padding::from([14, 16]))
                .width(Length::Fill)
                .style(glass_card_style(tokens)),
        );
    }

    scrollable(full_width_sheet(content, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn metric_tile<'a>(
    label: &str,
    count: usize,
    color: iced::Color,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    container(
        column![
            txt(label.to_string()).size(11).color(tokens.text_muted),
            txt(count.to_string())
                .size(22)
                .font(active_ui_font_semibold())
                .color(if count == 0 { tokens.success } else { color }),
        ]
        .spacing(3),
    )
    .padding(Padding::from([12, 14]))
    .width(Length::Fill)
    .style(subtle_tile_style(tokens))
    .into()
}
