use iced::widget::overlay::menu;
use iced::widget::{button, container, pick_list, progress_bar, rule, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};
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
                rail: rgb(13, 15, 18),      // #0D0F12
                list_bg: rgb(16, 18, 22),   // #101216
                bg: rgb(19, 22, 27),        // #13161B
                surface: rgb(24, 28, 35),
                surface_elevated: rgb(28, 33, 42),
                surface_hover: rgb(33, 39, 50),
                hairline: rgb(35, 40, 50),
                border: rgb(48, 55, 68),
                text: rgb(233, 238, 245),
                text_muted: rgb(132, 144, 162),
                accent: rgb(94, 162, 255),
                accent_text: rgb(10, 14, 20),
                success: rgb(62, 198, 108),
                warning: rgb(240, 178, 60),
                danger: rgb(238, 86, 86),
            },
            Self::SlateLight => ThemeTokens {
                rail: rgb(243, 245, 248),
                list_bg: rgb(248, 250, 252),
                bg: rgb(255, 255, 255),
                surface: rgb(244, 247, 250),
                surface_elevated: rgb(255, 255, 255),
                surface_hover: rgb(234, 239, 246),
                hairline: rgb(226, 232, 240),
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
                rail: rgb(10, 9, 20),
                list_bg: rgb(13, 12, 26),
                bg: rgb(16, 15, 32),
                surface: rgb(22, 20, 44),
                surface_elevated: rgb(28, 25, 56),
                surface_hover: rgb(38, 34, 74),
                hairline: rgb(46, 39, 86),
                border: rgb(72, 60, 128),
                text: rgb(236, 240, 255),
                text_muted: rgb(146, 144, 192),
                accent: rgb(0, 229, 255),
                accent_text: rgb(10, 12, 24),
                success: rgb(57, 255, 168),
                warning: rgb(255, 196, 61),
                danger: rgb(255, 64, 129),
            },
            Self::Nordic => ThemeTokens {
                rail: rgb(36, 41, 51),
                list_bg: rgb(41, 47, 58),
                bg: rgb(46, 52, 64),
                surface: rgb(53, 60, 74),
                surface_elevated: rgb(59, 66, 82),
                surface_hover: rgb(67, 76, 94),
                hairline: rgb(66, 74, 92),
                border: rgb(80, 90, 110),
                text: rgb(236, 239, 244),
                text_muted: rgb(172, 184, 202),
                accent: rgb(136, 192, 208),
                accent_text: rgb(30, 36, 46),
                success: rgb(163, 190, 140),
                warning: rgb(235, 203, 139),
                danger: rgb(191, 97, 106),
            },
            Self::Emerald => ThemeTokens {
                rail: rgb(9, 18, 15),
                list_bg: rgb(12, 24, 20),
                bg: rgb(15, 29, 24),
                surface: rgb(20, 38, 32),
                surface_elevated: rgb(24, 46, 38),
                surface_hover: rgb(30, 56, 47),
                hairline: rgb(32, 60, 50),
                border: rgb(46, 86, 72),
                text: rgb(228, 247, 239),
                text_muted: rgb(134, 179, 162),
                accent: rgb(52, 211, 153),
                accent_text: rgb(7, 22, 16),
                success: rgb(74, 222, 128),
                warning: rgb(250, 204, 21),
                danger: rgb(248, 113, 113),
            },
            Self::Crimson => ThemeTokens {
                rail: rgb(18, 11, 14),
                list_bg: rgb(23, 14, 18),
                bg: rgb(28, 17, 22),
                surface: rgb(36, 22, 28),
                surface_elevated: rgb(44, 26, 34),
                surface_hover: rgb(56, 33, 43),
                hairline: rgb(60, 34, 45),
                border: rgb(88, 46, 60),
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
    pub rail: Color,
    pub list_bg: Color,
    pub bg: Color,
    pub surface: Color,
    pub surface_elevated: Color,
    pub surface_hover: Color,
    pub hairline: Color,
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

pub fn rail_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.rail)),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn list_pane_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.list_bg)),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn sheet_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface_elevated)),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: 12.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn subtle_tile_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface)),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn hairline_rule(tokens: ThemeTokens) -> impl Fn(&Theme) -> rule::Style {
    move |_| rule::Style {
        color: tokens.hairline,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

pub fn accent_bar_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(color)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 2.0.into(),
        },
        ..Default::default()
    }
}

pub fn pill_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(color, 0.14))),
        border: Border {
            color: with_alpha(color, 0.35),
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
            color: with_alpha(accent, 0.7),
            width: 1.0,
            radius: 8.0.into(),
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
            button::Status::Disabled => with_alpha(tokens.accent, 0.38),
            button::Status::Active => tokens.accent,
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.accent_text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 7.0.into(),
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
                color: tokens.hairline,
                width: 1.0,
                radius: 7.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn ghost_btn(tokens: ThemeTokens) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Some(Background::Color(tokens.surface_hover))
            }
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: tokens.text_muted,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn ghost_danger_btn(tokens: ThemeTokens) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = match status {
            button::Status::Hovered | button::Status::Pressed => {
                Some(Background::Color(with_alpha(tokens.danger, 0.14)))
            }
            _ => None,
        };
        button::Style {
            background: bg,
            text_color: tokens.danger,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn nav_rail_btn(tokens: ThemeTokens, active: bool) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = if active {
            Some(Background::Color(with_alpha(tokens.accent, 0.09)))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(with_alpha(tokens.text, 0.05)))
                }
                _ => None,
            }
        };
        button::Style {
            background: bg,
            text_color: if active {
                tokens.text
            } else {
                tokens.text_muted
            },
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn flat_row_btn(tokens: ThemeTokens, selected: bool) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = if selected {
            Some(Background::Color(with_alpha(tokens.accent, 0.13)))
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
            text_color: tokens.text,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 6.0.into(),
            },
            ..Default::default()
        }
    })
}

pub fn input_style(tokens: ThemeTokens) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused { .. } => tokens.accent,
            text_input::Status::Hovered => tokens.border,
            _ => tokens.hairline,
        };
        text_input::Style {
            background: Background::Color(tokens.surface),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 7.0.into(),
            },
            icon: tokens.text_muted,
            placeholder: tokens.text_muted,
            value: tokens.text,
            selection: with_alpha(tokens.accent, 0.30),
        }
    }
}

pub fn pick_list_style(
    tokens: ThemeTokens,
) -> impl Fn(&Theme, pick_list::Status) -> pick_list::Style {
    move |_, status| {
        let border_color = match status {
            pick_list::Status::Opened { .. } => tokens.accent,
            pick_list::Status::Hovered => tokens.border,
            pick_list::Status::Active => tokens.hairline,
        };
        pick_list::Style {
            text_color: tokens.text,
            placeholder_color: tokens.text_muted,
            handle_color: tokens.text_muted,
            background: Background::Color(tokens.surface),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 7.0.into(),
            },
        }
    }
}

pub fn menu_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> menu::Style {
    move |_| menu::Style {
        background: Background::Color(tokens.surface_elevated),
        border: Border {
            color: tokens.border,
            width: 1.0,
            radius: 8.0.into(),
        },
        text_color: tokens.text,
        selected_text_color: tokens.accent,
        selected_background: Background::Color(with_alpha(tokens.accent, 0.14)),
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.35),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}

pub fn progress_style(
    tokens: ThemeTokens,
    fill: Color,
) -> impl Fn(&Theme) -> progress_bar::Style {
    move |_| progress_bar::Style {
        background: Background::Color(tokens.hairline),
        bar: Background::Color(fill),
        border: Border {
            color: Color::TRANSPARENT,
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
