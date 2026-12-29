use iced::widget::{
    button, column, container, progress_bar, row, rule, scrollable, space,
};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::audit::{AuditReport, BreachedEntry};

use crate::i18n::{t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    card_style, primary_btn, progress_style, secondary_btn, surface_style, ThemeTokens,
};
use crate::views::badge;
use crate::Message;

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
            .padding(16)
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
            badge(tr(lang, Key::ProRequired), tokens.warning),
            button(t(lang, Key::RunHibp).size(12))
                .padding(Padding::from([8, 12]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else if hibp_running {
        button(t(lang, Key::ScanningHibp).size(12))
            .padding(Padding::from([8, 14]))
            .style(secondary_btn(tokens))
            .into()
    } else {
        button(
            row![
                icon(Icon::Shield, 14.0, tokens.accent_text),
                t(lang, Key::RunHibp).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::RunHibpCheck)
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
        .into()
    };

    let header_card = container(
        column![
            row![
                column![
                    t(lang, Key::HealthScore)
                        .size(11)
                        .color(tokens.text_muted),
                    txt(format!("{}/100", report.score))
                        .size(34)
                        .color(score_color),
                ]
                .spacing(2),
                space::horizontal(),
                button(t(lang, Key::Refresh).size(12))
                    .on_press(Message::RefreshAudit)
                    .padding(Padding::from([8, 12]))
                    .style(secondary_btn(tokens)),
                hibp_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            progress_bar(0.0..=100.0, report.score as f32)
                .girth(6.0)
                .style(progress_style(tokens, score_color)),
        ]
        .spacing(10),
    )
    .padding(16)
    .width(Length::Fill)
    .style(card_style(tokens));

    let summary_row = row![
        metric_tile(tr(lang, Key::Weak), report.weak_entries.len(), tokens.danger, tokens),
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
        t(lang, Key::Weak).size(14),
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
                row![
                    txt_lang(&w.platform, lang).size(13),
                    space::horizontal(),
                    badge(format!("{} · {:.0}b", w.tier, w.entropy_bits), tokens.danger),
                ]
                .align_y(Alignment::Center),
            );
        }
    }

    let mut reused_col = column![row![
        t(lang, Key::Reused).size(14),
        space::horizontal(),
        badge(report.reused_groups.len().to_string(), tokens.warning),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.reused_groups.is_empty() {
        reused_col = reused_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        for group in &report.reused_groups {
            reused_col = reused_col.push(
                txt_lang(group.platforms.join(" · "), lang)
                    .size(13)
                    .color(tokens.warning),
            );
        }
    }

    let mut stale_col = column![row![
        t(lang, Key::Stale).size(14),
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
                row![
                    txt_lang(&s.platform, lang).size(13),
                    space::horizontal(),
                    badge(format!("{}d", s.age_days), tokens.warning),
                ]
                .align_y(Alignment::Center),
            );
        }
    }

    let mut totp_col = column![row![
        t(lang, Key::No2fa).size(14),
        space::horizontal(),
        badge(report.missing_totp.len().to_string(), tokens.accent),
    ]
    .align_y(Alignment::Center)]
    .spacing(6);
    if report.missing_totp.is_empty() {
        totp_col = totp_col.push(t(lang, Key::Clean).size(12).color(tokens.success));
    } else {
        totp_col = totp_col.push(
            txt_lang(report.missing_totp.join(" · "), lang)
                .size(12)
                .color(tokens.text_muted),
        );
    }

    let mut content = column![
        row![
            icon(Icon::Shield, 18.0, tokens.accent),
            t(lang, Key::TabAudit).size(20),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        rule::horizontal(1),
        header_card,
        summary_row,
        container(weak_col)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(tokens)),
        container(reused_col)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(tokens)),
        container(stale_col)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(tokens)),
        container(totp_col)
            .padding(14)
            .width(Length::Fill)
            .style(card_style(tokens)),
    ]
    .spacing(10);

    if let Some(err) = hibp_error {
        content = content.push(
            container(txt_lang(err, lang).size(13).color(tokens.danger))
                .padding(12)
                .width(Length::Fill)
                .style(card_style(tokens)),
        );
    } else if let Some(breached) = hibp_results {
        let mut hibp_col = column![row![
            t(lang, Key::Breached).size(14),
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
                    row![
                        txt_lang(&b.platform, lang).size(13),
                        space::horizontal(),
                        badge(format!("{}x", b.breach_count), tokens.danger),
                    ]
                    .align_y(Alignment::Center),
                );
            }
        }
        content = content.push(
            container(hibp_col)
                .padding(14)
                .width(Length::Fill)
                .style(card_style(tokens)),
        );
    }

    scrollable(content).height(Length::Fill).into()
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
            txt(count.to_string()).size(22).color(if count == 0 {
                tokens.success
            } else {
                color
            }),
        ]
        .spacing(4),
    )
    .padding(12)
    .width(Length::Fill)
    .style(surface_style(tokens))
    .into()
}
