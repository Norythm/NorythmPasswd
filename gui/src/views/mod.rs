pub mod audit;
pub mod backups;
pub mod logins;
pub mod safe;
pub mod settings;
pub mod wallets;

use iced::widget::{button, column, container, row, rule};
use iced::{Alignment, Color, Element, Length, Padding};
use masterpasswd_core::audit::{DateTime, NaiveDate, TimeZone, Utc};

use crate::i18n::{t, tr, txt, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    category_dot_border, color_lerp, copied_btn, empty_state_badge_style, ghost_btn,
    hairline_rule, kbd_badge_style, muted_totp_badge_style, neutral_pill_style, pill_btn,
    pill_style, secondary_btn, ThemeTokens,
};
use crate::Message;

pub fn badge<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    container(txt(label.into()).size(11).color(color))
        .padding(Padding::from([2, 8]))
        .style(pill_style(color))
        .into()
}

pub fn pro_badge_btn<'a>(lang: Lang, tokens: ThemeTokens) -> Element<'a, Message> {
    button(txt(tr(lang, Key::ProRequired)).size(11).color(tokens.pro_accent))
        .on_press(Message::OpenLicenseTab)
        .padding(Padding::from([3, 9]))
        .style(pill_btn(tokens.pro_accent))
        .into()
}

/// Refined low-contrast neutral category pill where only the 6px dot carries the category color.
pub fn category_pill<'a>(
    label: impl Into<String>,
    raw_color: Color,
    pinned: bool,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let dot_border = category_dot_border(raw_color, tokens);
    let dot = container(iced::widget::Space::new())
        .width(Length::Fixed(6.0))
        .height(Length::Fixed(6.0))
        .style(move |_| container::Style {
            background: Some(iced::Background::Color(raw_color)),
            border: iced::Border {
                color: dot_border,
                width: 0.75,
                radius: 999.0.into(),
            },
            ..Default::default()
        });
    let mut inner = row![dot, txt(label.into()).size(11).color(tokens.text_muted)]
        .spacing(5)
        .align_y(Alignment::Center);
    if pinned {
        inner = inner.push(icon(Icon::StarFilled, 8.5, tokens.warning));
    }
    container(inner)
        .padding(Padding::from([3, 8]))
        .style(neutral_pill_style(tokens))
        .into()
}

/// Sleek, understated muted 2FA indicator badge (no neon border).
pub fn totp_badge<'a>(tokens: ThemeTokens) -> Element<'a, Message> {
    let fg = color_lerp(
        tokens.text_muted,
        tokens.success,
        if tokens.is_light { 0.25 } else { 0.30 },
    );
    container(txt("2FA").size(10.5).color(fg))
        .padding(Padding::from([2, 7]))
        .style(muted_totp_badge_style(tokens))
        .into()
}

/// Subtle muted keyboard shortcut keycap pill (`Ctrl+K`, `Ctrl+L`).
pub fn kbd_hint<'a>(label: &'a str, tokens: ThemeTokens) -> Element<'a, Message> {
    container(txt(label).size(10).color(tokens.text_muted))
        .padding(Padding::from([2, 6]))
        .style(kbd_badge_style(tokens))
        .into()
}

/// Centered, calm empty state card with icon squircle, title, helper subtitle, and optional CTA.
pub fn empty_state_card<'a>(
    icon_kind: Icon,
    title: &'a str,
    subtitle: &'a str,
    cta: Option<Element<'a, Message>>,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let icon_badge = container(icon(icon_kind, 24.0, tokens.accent))
        .width(Length::Fixed(52.0))
        .height(Length::Fixed(52.0))
        .center_x(Length::Fixed(52.0))
        .center_y(Length::Fixed(52.0))
        .style(empty_state_badge_style(tokens));

    let mut col = column![
        icon_badge,
        txt(title).size(15).color(tokens.text),
        container(
            txt(subtitle)
                .size(12)
                .color(tokens.text_muted)
                .align_x(iced::alignment::Horizontal::Center)
                .width(Length::Fill)
        )
        .max_width(360.0),
    ]
    .spacing(10)
    .align_x(Alignment::Center);

    if let Some(cta_el) = cta {
        col = col.push(container(cta_el).padding(Padding::from([6, 0])));
    }

    container(col)
        .width(Length::Fill)
        .padding(Padding::from([56, 20]))
        .center_x(Length::Fill)
        .into()
}

/// Ghost-style copy button that briefly morphs into a green "Copied ✓" state for 1.5s.
pub fn copy_btn_ghost<'a>(
    copy_id: &str,
    active_copied_id: Option<&str>,
    show_label: bool,
    msg: Message,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let is_copied = active_copied_id == Some(copy_id);
    let content: Element<'a, Message> = if is_copied {
        if show_label {
            row![
                icon(Icon::Check, 13.0, tokens.success),
                t(lang, Key::CopiedShort).size(12).color(tokens.success),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
        } else {
            icon(Icon::Check, 14.0, tokens.success)
        }
    } else if show_label {
        row![
            icon(Icon::Copy, 13.0, tokens.accent),
            t(lang, Key::Copy).size(12).color(tokens.accent),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        icon(Icon::Copy, 14.0, tokens.text_muted)
    };

    button(content)
        .on_press(msg)
        .padding(if show_label {
            Padding::from([6, 10])
        } else {
            Padding::from([8, 9])
        })
        .style(if is_copied {
            copied_btn(tokens)
        } else {
            ghost_btn(tokens)
        })
        .into()
}

/// Secondary-style copy button that briefly morphs into a green "Copied ✓" state for 1.5s.
pub fn copy_btn_secondary<'a>(
    copy_id: &str,
    active_copied_id: Option<&str>,
    show_label: bool,
    msg: Message,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let is_copied = active_copied_id == Some(copy_id);
    let content: Element<'a, Message> = if is_copied {
        if show_label {
            row![
                icon(Icon::Check, 13.0, tokens.success),
                t(lang, Key::CopiedShort).size(11).color(tokens.success),
            ]
            .spacing(5)
            .align_y(Alignment::Center)
            .into()
        } else {
            icon(Icon::Check, 13.0, tokens.success)
        }
    } else if show_label {
        row![
            icon(Icon::Copy, 13.0, tokens.text),
            t(lang, Key::Copy).size(11),
        ]
        .spacing(5)
        .align_y(Alignment::Center)
        .into()
    } else {
        icon(Icon::Copy, 13.0, tokens.accent)
    };

    button(content)
        .on_press(msg)
        .padding(if show_label {
            Padding::from([6, 11])
        } else {
            Padding::from([8, 10])
        })
        .style(if is_copied {
            copied_btn(tokens)
        } else {
            secondary_btn(tokens)
        })
        .into()
}

/// Smooth sub-second remaining time within a TOTP period (e.g. 0.0..=30.0).
pub fn totp_subsec_remaining(period: u64, now_subsec: f64) -> f32 {
    let p = period.max(1) as f64;
    let rem = p - now_subsec.rem_euclid(p);
    (rem as f32).clamp(0.0, p as f32)
}

pub fn hairline<'a>(tokens: ThemeTokens) -> Element<'a, Message> {
    rule::horizontal(1).style(hairline_rule(tokens)).into()
}

/// Spacious full-width workspace sheet with smooth slide-in reveal offset (zero wasted void).
pub fn full_width_sheet<'a>(
    content: impl Into<Element<'a, Message>>,
    slide_offset: f32,
) -> Element<'a, Message> {
    container(content)
        .width(Length::Fill)
        .padding(Padding {
            top: 18.0 + slide_offset,
            right: 24.0,
            bottom: 28.0,
            left: 24.0,
        })
        .into()
}

/// Format a byte count into a human-readable size string (`512 B`, `4.2 KB`, `1.8 MB`).
pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes >= MB as u64 {
        format!("{:.1} MB", bytes as f64 / MB)
    } else if bytes >= KB as u64 {
        format!("{:.1} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Format a 6- or 8-digit ASCII TOTP code with clean spacing (`514 564` / `1234 5678`).
pub fn format_totp_code(code: &str) -> String {
    let bytes = code.as_bytes();
    if bytes.len() == 6 && bytes.iter().all(|b| b.is_ascii_digit()) {
        format!("{} {}", &code[..3], &code[3..])
    } else if bytes.len() == 8 && bytes.iter().all(|b| b.is_ascii_digit()) {
        format!("{} {}", &code[..4], &code[4..])
    } else {
        code.to_string()
    }
}

/// Format RFC 3339, Unix epoch (seconds/millis), or `YYYY-MM-DD` timestamps cleanly as
/// `Dec 29, 2026 · 4:37 PM` (never raw epoch integers).
pub fn format_timestamp_pretty(raw: &str) -> String {
    let s = raw.trim();
    if s.is_empty() {
        return String::new();
    }
    let dt_opt: Option<DateTime<Utc>> = DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|d| d.with_timezone(&Utc))
        .or_else(|| {
            s.parse::<i64>().ok().and_then(|epoch| {
                if epoch > 10_000_000_000 {
                    Utc.timestamp_millis_opt(epoch).single()
                } else {
                    Utc.timestamp_opt(epoch, 0).single()
                }
            })
        })
        .or_else(|| {
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .ok()
                .and_then(|d| d.and_hms_opt(0, 0, 0))
                .map(|ndt| Utc.from_utc_datetime(&ndt))
        });

    match dt_opt {
        Some(dt) => {
            let date_part = dt.format("%b %d, %Y").to_string();
            let raw_time = dt.format("%I:%M %p").to_string();
            let clean_time = raw_time.strip_prefix('0').unwrap_or(&raw_time);
            format!("{date_part} · {clean_time}")
        }
        None => s.to_string(),
    }
}
