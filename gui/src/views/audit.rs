use iced::widget::{button, column, container, progress_bar, row, scrollable, space, Space};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::audit::{AuditReport, BreachedEntry};

use crate::i18n::{t, tr, txt, txt_block, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    flat_row_btn, ghost_btn, primary_btn, progress_style, secondary_btn, subtle_tile_style,
    ThemeTokens,
};
use crate::views::logins::strength_tier_label;
use crate::views::{badge, centered_sheet, hairline, pro_badge_btn};
use crate::{Message, NavTab};

#[allow(clippy::too_many_arguments)]
pub fn audit_view<'a>(
    report: Option<&'a AuditReport>,
    hibp_enabled: bool,
    hibp_running: bool,
    hibp_results: Option<&'a [BreachedEntry]>,
    hibp_error: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let Some(report) = report else {
        return container(t(lang, Key::NoMatches).color(tokens.text_muted))
            .padding(24)
            .into();
    };

    let score_color = if report.score >= 80 {
        tokens.success
    } else if report.score >= 50 {
        tokens.warning
    } else {
        tokens.danger
    };

    let hibp_btn: Element<'a, Message> = if !hibp_enabled {
        row![
            pro_badge_btn(lang, tokens),
            button(t(lang, Key::RunHibp).size(12))
                .on_press(Message::SelectTab(NavTab::Settings))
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

    let header = column![
        row![
            icon(Icon::Shield, 18.0, tokens.accent),
            t(lang, Key::TabAudit).size(20),
            space::horizontal(),
            button(t(lang, Key::Refresh).size(12))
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
                txt(format!("{}/100", report.score))
                    .size(32)
                    .color(score_color),
            ]
            .spacing(2),
            Space::new().width(16),
            progress_bar(0.0..=100.0, report.score as f32)
                .girth(5.0)
                .style(progress_style(tokens, score_color)),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(12);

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
    .spacing(10);

    let mut weak_col = column![row![
        t(lang, Key::Weak).size(13),
        space::horizontal(),
        badge(report.weak_entries.len().to_string(), tokens.danger),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.weak_entries.is_empty() {
        weak_col = weak_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for w in &report.weak_entries {
            weak_col = weak_col.push(
                button(
                    row![
                        txt_lang(&w.platform, lang).size(13),
                        space::horizontal(),
                        txt(format!(
                            "{} · {:.0}b",
                            strength_tier_label(w.tier, lang),
                            w.entropy_bits
                        ))
                        .size(11)
                        .color(tokens.danger),
                    ]
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenLoginFromAudit(w.platform.clone()))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(flat_row_btn(tokens, false)),
            );
        }
    }

    let mut reused_col = column![row![
        t(lang, Key::Reused).size(13),
        space::horizontal(),
        badge(report.reused_groups.len().to_string(), tokens.warning),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.reused_groups.is_empty() {
        reused_col = reused_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for group in &report.reused_groups {
            let mut group_row = row![].spacing(6).align_y(Alignment::Center);
            for platform in &group.platforms {
                group_row = group_row.push(
                    button(txt_lang(platform, lang).size(12).color(tokens.warning))
                        .on_press(Message::OpenLoginFromAudit(platform.clone()))
                        .padding(Padding::from([4, 9]))
                        .style(ghost_btn(tokens)),
                );
            }
            reused_col = reused_col.push(group_row);
        }
    }

    let mut stale_col = column![row![
        t(lang, Key::Stale).size(13),
        space::horizontal(),
        badge(report.stale_entries.len().to_string(), tokens.warning),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.stale_entries.is_empty() {
        stale_col = stale_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for s in &report.stale_entries {
            stale_col = stale_col.push(
                button(
                    row![
                        txt_lang(&s.platform, lang).size(13),
                        space::horizontal(),
                        txt(format!("{}d", s.age_days))
                            .size(11)
                            .color(tokens.warning),
                    ]
                    .align_y(Alignment::Center),
                )
                .on_press(Message::OpenLoginFromAudit(s.platform.clone()))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(flat_row_btn(tokens, false)),
            );
        }
    }

    let mut totp_col = column![row![
        t(lang, Key::No2fa).size(13),
        space::horizontal(),
        badge(report.missing_totp.len().to_string(), tokens.accent),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.missing_totp.is_empty() {
        totp_col = totp_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for chunk in report.missing_totp.chunks(4) {
            let mut chip_row = row![].spacing(6).align_y(Alignment::Center);
            for platform in chunk {
                chip_row = chip_row.push(
                    button(txt_lang(platform, lang).size(12).color(tokens.text_muted))
                        .on_press(Message::OpenLoginFromAudit(platform.clone()))
                        .padding(Padding::from([4, 9]))
                        .style(ghost_btn(tokens)),
                );
            }
            totp_col = totp_col.push(chip_row);
        }
    }

    let mut content = column![
        header,
        summary_row,
        hairline(tokens),
        container(weak_col).padding(Padding::from([6, 0])).width(Length::Fill),
        hairline(tokens),
        container(reused_col).padding(Padding::from([6, 0])).width(Length::Fill),
        hairline(tokens),
        container(stale_col).padding(Padding::from([6, 0])).width(Length::Fill),
        hairline(tokens),
        container(totp_col).padding(Padding::from([6, 0])).width(Length::Fill),
    ]
    .spacing(10);

    if let Some(err) = hibp_error {
        content = content
            .push(hairline(tokens))
            .push(txt_block(err, lang).size(12).color(tokens.danger));
    } else if let Some(breached) = hibp_results {
        let mut hibp_col = column![row![
            t(lang, Key::Breached).size(13),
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
                hibp_col = hibp_col.push(
                    button(
                        row![
                            txt_lang(&b.platform, lang).size(13),
                            space::horizontal(),
                            txt(format!("{}x", b.breach_count))
                                .size(11)
                                .color(tokens.danger),
                        ]
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::OpenLoginFromAudit(b.platform.clone()))
                    .width(Length::Fill)
                    .padding(Padding::from([6, 8]))
                    .style(flat_row_btn(tokens, false)),
                );
            }
        }
        content = content.push(hairline(tokens)).push(
            container(hibp_col)
                .padding(Padding::from([6, 0]))
                .width(Length::Fill),
        );
    }

    scrollable(centered_sheet(content, 760.0))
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
            txt(count.to_string()).size(20).color(if count == 0 {
                tokens.success
            } else {
                color
            }),
        ]
        .spacing(3),
    )
    .padding(Padding::from([10, 12]))
    .width(Length::Fill)
    .style(subtle_tile_style(tokens))
    .into()
}
