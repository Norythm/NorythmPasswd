use iced::widget::{button, container, progress_bar, text_input};
use iced::{Background, Border, Color, Theme};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    ObsidianDark,
    SlateLight,
    CyberNeon,
    Nordic,
    Emerald,
    Crimson,
}

impl AppTheme {
    pub const ALL: [AppTheme; 6] = [
        Self::ObsidianDark,
        Self::SlateLight,
        Self::CyberNeon,
        Self::Nordic,
        Self::Emerald,
        Self::Crimson,
    ];

    pub fn is_pro(self) -> bool {
        !matches!(self, Self::ObsidianDark | Self::SlateLight)
    }

    pub fn can_use(self, pro_themes_enabled: bool) -> bool {
        !self.is_pro() || pro_themes_enabled
    }

    pub fn display_name(self) -> &'static str {
        match self {
            Self::ObsidianDark => "Obsidian Dark",
            Self::SlateLight => "Slate Light",
            Self::CyberNeon => "Cyber Neon",
            Self::Nordic => "Nordic",
            Self::Emerald => "Emerald",
            Self::Crimson => "Crimson",
        }
    }

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Self::ObsidianDark => ThemeTokens {
                bg: rgb(11, 13, 18),
                surface: rgb(18, 21, 28),
                surface_elevated: rgb(25, 29, 39),
                surface_hover: rgb(35, 41, 54),
                border: rgb(46, 54, 70),
                text: rgb(232, 238, 247),
                text_muted: rgb(138, 150, 168),
                accent: rgb(88, 156, 255),
                accent_text: rgb(10, 14, 22),
                success: rgb(62, 198, 108),
                warning: rgb(242, 178, 58),
                danger: rgb(240, 82, 82),
            },
            Self::SlateLight => ThemeTokens {
                bg: rgb(241, 245, 249),
                surface: rgb(248, 250, 252),
                surface_elevated: rgb(255, 255, 255),
                surface_hover: rgb(226, 232, 240),
                border: rgb(203, 213, 225),
                text: rgb(15, 23, 42),
                text_muted: rgb(100, 116, 139),
                accent: rgb(37, 99, 235),
                accent_text: rgb(255, 255, 255),
                success: rgb(22, 163, 74),
                warning: rgb(217, 119, 6),
                danger: rgb(220, 38, 38),
            },
            Self::CyberNeon => ThemeTokens {
                bg: rgb(9, 8, 20),
                surface: rgb(16, 14, 34),
                surface_elevated: rgb(24, 21, 48),
                surface_hover: rgb(37, 32, 72),
                border: rgb(70, 56, 128),
                text: rgb(236, 240, 255),
                text_muted: rgb(148, 146, 194),
                accent: rgb(0, 229, 255),
                accent_text: rgb(10, 12, 24),
                success: rgb(57, 255, 168),
                warning: rgb(255, 196, 61),
                danger: rgb(255, 64, 129),
            },
            Self::Nordic => ThemeTokens {
                bg: rgb(36, 41, 51),
                surface: rgb(46, 52, 64),
                surface_elevated: rgb(59, 66, 82),
                surface_hover: rgb(67, 76, 94),
                border: rgb(76, 86, 106),
                text: rgb(236, 239, 244),
                text_muted: rgb(176, 187, 204),
                accent: rgb(136, 192, 208),
                accent_text: rgb(30, 36, 46),
                success: rgb(163, 190, 140),
                warning: rgb(235, 203, 139),
                danger: rgb(191, 97, 106),
            },
            Self::Emerald => ThemeTokens {
                bg: rgb(8, 19, 16),
                surface: rgb(13, 29, 24),
                surface_elevated: rgb(19, 41, 34),
                surface_hover: rgb(27, 56, 46),
                border: rgb(42, 82, 68),
                text: rgb(228, 247, 239),
                text_muted: rgb(134, 179, 162),
                accent: rgb(52, 211, 153),
                accent_text: rgb(7, 22, 16),
                success: rgb(74, 222, 128),
                warning: rgb(250, 204, 21),
                danger: rgb(248, 113, 113),
            },
            Self::Crimson => ThemeTokens {
                bg: rgb(18, 10, 13),
                surface: rgb(28, 15, 20),
                surface_elevated: rgb(39, 21, 28),
                surface_hover: rgb(54, 29, 38),
                border: rgb(84, 43, 56),
                text: rgb(248, 234, 238),
                text_muted: rgb(186, 142, 154),
                accent: rgb(244, 63, 94),
                accent_text: rgb(255, 245, 247),
                success: rgb(74, 222, 128),
                warning: rgb(251, 191, 36),
                danger: rgb(251, 113, 133),
            },
        }
    }

    pub fn iced_theme(self) -> Theme {
        let t = self.tokens();
        Theme::custom(
            self.display_name().to_string(),
            iced::theme::Palette {
                background: t.bg,
                text: t.text,
                primary: t.accent,
                success: t.success,
                warning: t.warning,
                danger: t.danger,
            },
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub bg: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_hover: Color,
    pub border: Color,
    pub text: Color,
    pub text_muted: Color,
    pub accent: Color,
    pub accent_text: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

pub fn card_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface_elevated)),
        border: Border {
            color: tokens.border,
            width: 1.0,
            radius: 12.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn surface_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface)),
        border: Border {
            color: tokens.border,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn sidebar_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface)),
        border: Border {
            color: tokens.border,
            width: 1.0,
            radius: 0.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn pill_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(color, 0.16))),
        border: Border {
            color: with_alpha(color, 0.45),
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(color),
        ..Default::default()
    }
}

pub fn toast_style(tokens: ThemeTokens, is_error: bool) -> impl Fn(&Theme) -> container::Style {
    let accent = if is_error {
        tokens.danger
    } else {
        tokens.success
    };
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface_elevated)),
        border: Border {
            color: accent,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: Some(accent),
        ..Default::default()
    }
}

pub type ButtonStyleFn = Box<dyn Fn(&Theme, button::Status) -> button::Style>;

pub fn primary_btn(tokens: ThemeTokens) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = match status {
            button::Status::Hovered => with_alpha(tokens.accent, 0.88),
            button::Status::Pressed => with_alpha(tokens.accent, 0.76),
            button::Status::Disabled => with_alpha(tokens.accent, 0.4),
            button::Status::Active => tokens.accent,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.accent_text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn secondary_btn(tokens: ThemeTokens) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => tokens.surface_hover,
            button::Status::Disabled => with_alpha(tokens.surface, 0.5),
            button::Status::Active => tokens.surface,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.text,
            border: Border {
                color: tokens.border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn nav_btn(
    tokens: ThemeTokens,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if active {
            Some(Background::Color(with_alpha(tokens.accent, 0.18)))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(tokens.surface_hover))
                }
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if active { tokens.accent } else { tokens.text },
            border: Border {
                color: if active {
                    with_alpha(tokens.accent, 0.45)
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn list_item_btn(
    tokens: ThemeTokens,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = if selected {
            with_alpha(tokens.accent, 0.16)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => tokens.surface_hover,
                _ => tokens.surface_elevated,
            }
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.text,
            border: Border {
                color: if selected {
                    tokens.accent
                } else {
                    tokens.border
                },
                width: 1.0,
                radius: 9.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn danger_btn(tokens: ThemeTokens) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => with_alpha(tokens.danger, 0.28),
            button::Status::Pressed => with_alpha(tokens.danger, 0.38),
            _ => with_alpha(tokens.danger, 0.15),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.danger,
            border: Border {
                color: with_alpha(tokens.danger, 0.45),
                width: 1.0,
                radius: 8.0.into(),
            },
            ..Default::default()
        }
    }
}

pub fn input_style(tokens: ThemeTokens) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused { .. } => tokens.accent,
            text_input::Status::Hovered => with_alpha(tokens.accent, 0.55),
            _ => tokens.border,
        };
        text_input::Style {
            background: Background::Color(tokens.bg),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 8.0.into(),
            },
            icon: tokens.text_muted,
            placeholder: tokens.text_muted,
            value: tokens.text,
            selection: with_alpha(tokens.accent, 0.32),
        }
    }
}

pub fn progress_style(
    tokens: ThemeTokens,
    fill: Color,
) -> impl Fn(&Theme) -> progress_bar::Style {
    move |_| progress_bar::Style {
        background: Background::Color(tokens.surface),
        bar: Background::Color(fill),
        border: Border {
            color: tokens.border,
            width: 0.0,
            radius: 999.0.into(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn free_and_pro_theme_gating() {
        assert!(!AppTheme::ObsidianDark.is_pro());
        assert!(!AppTheme::SlateLight.is_pro());
        assert!(AppTheme::ObsidianDark.can_use(false));
        assert!(AppTheme::SlateLight.can_use(false));

        for pro in [
            AppTheme::CyberNeon,
            AppTheme::Nordic,
            AppTheme::Emerald,
            AppTheme::Crimson,
        ] {
            assert!(pro.is_pro());
            assert!(!pro.can_use(false));
            assert!(pro.can_use(true));
        }

        assert_eq!(AppTheme::ALL.len(), 6);
        for theme in AppTheme::ALL {
            assert!(!theme.display_name().is_empty());
            let _ = theme.tokens();
        }
    }
}
