use iced::widget::{button, column, container, horizontal_rule, horizontal_space, row, scrollable, text};
use iced::{Alignment, Element, Length, Padding};
use masterpasswd_core::audit::{AuditReport, BreachedEntry, STALE_PASSWORD_DAYS};

use crate::views::{
    card_style, surface_style, ACCENT_AMBER, ACCENT_CYAN, ACCENT_GREEN, ACCENT_RED, TEXT_MUTED,
};
use crate::Message;

pub fn audit_view<'a>(
    report: Option<&'a AuditReport>,
    hibp_running: bool,
    hibp_results: Option<&'a [BreachedEntry]>,
    hibp_error: Option<&'a str>,
) -> Element<'a, Message> {
    let Some(report) = report else {
        return container(text("Unlock a vault to view security audit.").color(TEXT_MUTED))
            .padding(20)
            .into();
    };

    let score_color = if report.score >= 80 {
        ACCENT_GREEN
    } else if report.score >= 50 {
        ACCENT_AMBER
    } else {
        ACCENT_RED
    };

    let hibp_btn = if hibp_running {
        button(text("Scanning HIBP...").size(13))
            .padding(Padding::from([10, 16]))
            .style(button::secondary)
    } else {
        button(text("Run HIBP Breach Scan (k-Anonymity)").size(13))
            .on_press(Message::RunHibpCheck)
            .padding(Padding::from([10, 16]))
            .style(button::primary)
    };

    let header_card = container(
        row![
            column![
                text("SECURITY HEALTH SCORE").size(11).color(TEXT_MUTED),
                text(format!("{}/100", report.score))
                    .size(36)
                    .color(score_color),
                text(format!("Across {} vault entries", report.total_entries))
                    .size(12)
                    .color(TEXT_MUTED),
            ]
            .spacing(4),
            horizontal_space(),
            column![
                button(text("Refresh Offline Audit").size(13))
                    .on_press(Message::RefreshAudit)
                    .padding(Padding::from([8, 14]))
                    .style(button::secondary),
                hibp_btn,
            ]
            .spacing(8)
            .align_x(Alignment::End),
        ]
        .align_y(Alignment::Center),
    )
    .padding(18)
    .width(Length::Fill)
    .style(card_style);

    let summary_row = row![
        metric_tile("Weak", report.weak_entries.len(), ACCENT_RED),
        metric_tile("Reused Groups", report.reused_groups.len(), ACCENT_AMBER),
        metric_tile(
            &format!("Stale (>{STALE_PASSWORD_DAYS}d)"),
            report.stale_entries.len(),
            ACCENT_AMBER,
        ),
        metric_tile("Missing 2FA", report.missing_totp.len(), ACCENT_CYAN),
    ]
    .spacing(10);

    let mut weak_col = column![text(format!("Weak Passwords ({})", report.weak_entries.len())).size(16)]
        .spacing(6);
    if report.weak_entries.is_empty() {
        weak_col = weak_col.push(text("All passwords pass minimum strength.").size(13).color(ACCENT_GREEN));
    } else {
        for w in &report.weak_entries {
            weak_col = weak_col.push(
                text(format!(
                    "- {} ({}, {:.0} bits)",
                    w.platform, w.tier, w.entropy_bits
                ))
                .size(13)
                .color(ACCENT_RED),
            );
        }
    }

    let mut reused_col = column![text(format!(
        "Reused Password Groups ({})",
        report.reused_groups.len()
    ))
    .size(16)]
    .spacing(6);
    if report.reused_groups.is_empty() {
        reused_col = reused_col.push(text("No password reuse detected.").size(13).color(ACCENT_GREEN));
    } else {
        for (i, group) in report.reused_groups.iter().enumerate() {
            reused_col = reused_col.push(
                text(format!("[{}] {}", i + 1, group.platforms.join(", ")))
                    .size(13)
                    .color(ACCENT_AMBER),
            );
        }
    }

    let mut stale_col = column![text(format!(
        "Stale Passwords > {STALE_PASSWORD_DAYS} Days ({})",
        report.stale_entries.len()
    ))
    .size(16)]
    .spacing(6);
    if report.stale_entries.is_empty() {
        stale_col = stale_col.push(text("No stale passwords detected.").size(13).color(ACCENT_GREEN));
    } else {
        for s in &report.stale_entries {
            stale_col = stale_col.push(
                text(format!("- {} ({} days old)", s.platform, s.age_days))
                    .size(13)
                    .color(ACCENT_AMBER),
            );
        }
    }

    let mut totp_col = column![text(format!(
        "Accounts Without 2FA / TOTP ({})",
        report.missing_totp.len()
    ))
    .size(16)]
    .spacing(6);
    if report.missing_totp.is_empty() {
        totp_col = totp_col.push(text("Every account has 2FA configured.").size(13).color(ACCENT_GREEN));
    } else {
        totp_col = totp_col.push(
            text(report.missing_totp.join(", "))
                .size(13)
                .color(TEXT_MUTED),
        );
    }

    let mut content = column![
        text("Security Audit").size(22),
        header_card,
        summary_row,
        container(weak_col).padding(14).width(Length::Fill).style(card_style),
        container(reused_col).padding(14).width(Length::Fill).style(card_style),
        container(stale_col).padding(14).width(Length::Fill).style(card_style),
        container(totp_col).padding(14).width(Length::Fill).style(card_style),
    ]
    .spacing(12);

    if let Some(err) = hibp_error {
        content = content.push(
            container(
                column![
                    text("HIBP Breach Check Error").size(15).color(ACCENT_RED),
                    text(err).size(13).color(ACCENT_RED),
                ]
                .spacing(4),
            )
            .padding(14)
            .width(Length::Fill)
            .style(card_style),
        );
    } else if let Some(breached) = hibp_results {
        let mut hibp_col = column![
            text(format!("HIBP Breach Scan Results ({})", breached.len())).size(16),
            horizontal_rule(1),
        ]
        .spacing(6);

        if breached.is_empty() {
            hibp_col = hibp_col.push(
                text("No vault passwords appeared in known HIBP breaches.")
                    .size(13)
                    .color(ACCENT_GREEN),
            );
        } else {
            for b in breached {
                hibp_col = hibp_col.push(
                    text(format!(
                        "- {} — seen {} times in public breaches",
                        b.platform, b.breach_count
                    ))
                    .size(13)
                    .color(ACCENT_RED),
                );
            }
        }

        content = content.push(
            container(hibp_col)
                .padding(14)
                .width(Length::Fill)
                .style(card_style),
        );
    }

    scrollable(content).height(Length::Fill).into()
}

fn metric_tile<'a>(label: &str, count: usize, color: iced::Color) -> Element<'a, Message> {
    container(
        column![
            text(label.to_string()).size(12).color(TEXT_MUTED),
            text(count.to_string()).size(24).color(if count == 0 {
                ACCENT_GREEN
            } else {
                color
            }),
        ]
        .spacing(4),
    )
    .padding(14)
    .width(Length::Fill)
    .style(surface_style)
    .into()
}
