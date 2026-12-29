pub mod audit;
pub mod backups;
pub mod logins;
pub mod safe;
pub mod settings;
pub mod wallets;

use iced::widget::{container, rule};
use iced::{Color, Element, Length, Padding};

use crate::i18n::txt;
use crate::theme::{hairline_rule, pill_style, ThemeTokens};
use crate::Message;

pub fn badge<'a>(label: impl Into<String>, color: Color) -> Element<'a, Message> {
    container(txt(label.into()).size(11).color(color))
        .padding(Padding::from([2, 8]))
        .style(pill_style(color))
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
