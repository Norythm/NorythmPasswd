pub mod audit;
pub mod backups;
pub mod logins;
pub mod placeholders;

use iced::widget::container;
use iced::{Background, Border, Color, Theme};

pub const BG_SURFACE: Color = Color::from_rgb(0.085, 0.098, 0.125);
pub const BG_CARD: Color = Color::from_rgb(0.115, 0.130, 0.165);
pub const BG_SIDEBAR: Color = Color::from_rgb(0.068, 0.078, 0.102);
pub const BORDER_SUBTLE: Color = Color::from_rgb(0.20, 0.23, 0.29);
pub const TEXT_MUTED: Color = Color::from_rgb(0.58, 0.64, 0.72);
pub const ACCENT_CYAN: Color = Color::from_rgb(0.35, 0.65, 1.0);
pub const ACCENT_GREEN: Color = Color::from_rgb(0.25, 0.73, 0.35);
pub const ACCENT_AMBER: Color = Color::from_rgb(0.95, 0.70, 0.25);
pub const ACCENT_RED: Color = Color::from_rgb(0.97, 0.32, 0.29);

pub fn card_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_CARD)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn surface_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SURFACE)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 10.0.into(),
        },
        ..Default::default()
    }
}

pub fn sidebar_style(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(BG_SIDEBAR)),
        border: Border {
            color: BORDER_SUBTLE,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}
