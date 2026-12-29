pub mod audit;
pub mod backups;
pub mod logins;
pub mod safe;
pub mod settings;
pub mod wallets;

use iced::widget::{button, container, rule};
use iced::{Color, Element, Length, Padding};
use masterpasswd_core::audit::{DateTime, NaiveDate, TimeZone, Utc};

use crate::i18n::{tr, txt, Key, Lang};
use crate::theme::{hairline_rule, pill_btn, pill_style, ThemeTokens};
use crate::{Message, NavTab};

pub fn badge<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    container(txt(label.into()).size(11).color(color))
        .padding(Padding::from([2, 8]))
        .style(pill_style(color))
        .into()
}

pub fn pro_badge_btn<'a>(lang: Lang, tokens: ThemeTokens) -> Element<'a, Message> {
    button(txt(tr(lang, Key::ProRequired)).size(11).color(tokens.warning))
        .on_press(Message::SelectTab(NavTab::Settings))
        .padding(Padding::from([3, 9]))
        .style(pill_btn(tokens.warning))
        .into()
}

pub fn hairline<'a>(tokens: ThemeTokens) -> Element<'a, Message> {
    rule::horizontal(1).style(hairline_rule(tokens)).into()
}

pub fn v_hairline<'a>(tokens: ThemeTokens) -> Element<'a, Message> {
    rule::vertical(1).style(hairline_rule(tokens)).into()
}

pub fn centered_sheet<'a>(
    content: impl Into<Element<'a, Message>>,
    max_w: f32,
) -> Element<'a, Message> {
    container(
        container(content)
            .max_width(max_w)
            .width(Length::Fill)
            .padding(Padding::from([24, 28])),
    )
    .width(Length::Fill)
    .center_x(Length::Fill)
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
