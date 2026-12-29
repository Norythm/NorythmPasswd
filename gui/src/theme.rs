#[cfg(target_os = "windows")]
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use iced::gradient;
use iced::widget::overlay::menu;
use iced::widget::{button, container, pick_list, progress_bar, rule, text_editor, text_input};
use iced::{Background, Border, Color, Font, Radians, Shadow, Theme, Vector};
use serde::{Deserialize, Serialize};

const BUNDLED_SANS_REGULAR: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf");
const BUNDLED_SANS_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf");
const BUNDLED_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const BUNDLED_ARABIC_REGULAR: &[u8] = include_bytes!("../assets/fonts/NotoSansArabic-Regular.ttf");

pub const GLASS_OPACITY_MIN: f32 = 0.60;
pub const GLASS_OPACITY_MAX: f32 = 0.96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    #[serde(alias = "obsidian_dark")]
    Dark,
    #[serde(alias = "slate_light")]
    Light,
    Monochrome,
    Glassy,
}

impl AppTheme {
    pub const ALL: [AppTheme; 4] = [Self::Dark, Self::Light, Self::Monochrome, Self::Glassy];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Monochrome => "Monochrome",
            Self::Glassy => "Glassy",
        }
    }

    pub fn is_glassy(self) -> bool {
        matches!(self, Self::Glassy)
    }

    pub fn base_tokens(self, glass_opacity: f32) -> ThemeTokens {
        self.base_tokens_with_blur(glass_opacity, true)
    }

    pub fn base_tokens_with_blur(self, glass_opacity: f32, backdrop_blur: bool) -> ThemeTokens {
        let alpha = glass_opacity.clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX);
        match self {
            Self::Dark => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(9, 11, 16),        // #090B10
                list_bg: rgb(13, 16, 22),    // #0D1016
                bg: rgb(15, 18, 24),         // #0F1218
                surface: rgb(21, 25, 33),    // #151921
                surface_elevated: rgb(26, 31, 41),
                surface_hover: rgb(32, 38, 50),
                hairline: rgb(34, 40, 52),
                border: rgb(48, 56, 72),
                text: rgb(236, 240, 247),
                text_muted: rgb(132, 145, 164),
                accent: rgb(94, 162, 255),
                accent_text: rgb(9, 12, 18),
                success: rgb(62, 198, 108),
                warning: rgb(240, 178, 60),
                danger: rgb(238, 86, 86),
            },
            Self::Light => ThemeTokens {
                is_glassy: false,
                is_light: true,
                rail: rgb(237, 240, 245),    // #EDF0F5
                list_bg: rgb(246, 247, 250), // #F6F7FA
                bg: rgb(246, 247, 250),      // #F6F7FA
                surface: rgb(255, 255, 255),
                surface_elevated: rgb(255, 255, 255),
                surface_hover: rgb(232, 237, 245),
                hairline: rgb(222, 228, 238),
                border: rgb(198, 208, 222),
                text: rgb(17, 19, 24),       // #111318
                text_muted: rgb(98, 108, 126),
                accent: rgb(37, 99, 235),
                accent_text: rgb(255, 255, 255),
                success: rgb(21, 128, 61),
                warning: rgb(180, 83, 9),
                danger: rgb(185, 28, 28),
            },
            Self::Monochrome => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(0, 0, 0),          // #000000
                list_bg: rgb(8, 8, 8),       // #080808
                bg: rgb(0, 0, 0),            // #000000
                surface: rgb(14, 14, 14),    // #0E0E0E
                surface_elevated: rgb(20, 20, 20),
                surface_hover: rgb(28, 28, 28),
                hairline: rgb(38, 38, 38),
                border: rgb(62, 62, 62),
                text: rgb(255, 255, 255),    // #FFFFFF
                text_muted: rgb(146, 146, 146),
                accent: rgb(255, 255, 255),
                accent_text: rgb(0, 0, 0),
                success: rgb(224, 224, 224),
                warning: rgb(196, 196, 196),
                danger: rgb(235, 112, 112),
            },
            Self::Glassy if backdrop_blur => ThemeTokens {
                is_glassy: true,
                is_light: false,
                bg: rgba(14, 19, 30, alpha),                                          // default 0.78 canvas tint
                rail: rgba(18, 24, 38, (alpha + 0.08).clamp(0.68, 0.96)),             // default 0.86 sidebar
                list_bg: rgba(17, 23, 36, (alpha + 0.05).clamp(0.65, 0.95)),
                surface: rgba(25, 33, 50, (alpha + 0.08).clamp(0.68, 0.96)),          // default 0.86 cards
                surface_elevated: rgba(31, 40, 60, (alpha + 0.14).clamp(0.74, 0.98)), // default 0.92 inputs/modals
                surface_hover: rgba(255, 255, 255, 0.12),
                hairline: rgba(255, 255, 255, 0.16),
                border: rgba(255, 255, 255, 0.24),
                text: rgb(246, 249, 255),
                text_muted: rgb(180, 193, 216),
                accent: rgb(118, 186, 255),
                accent_text: rgb(8, 12, 20),
                success: rgb(86, 222, 138),
                warning: rgb(248, 194, 82),
                danger: rgb(250, 108, 108),
            },
            Self::Glassy => ThemeTokens {
                // Self-contained rich frosted slate glass (works without OS compositor blur)
                is_glassy: true,
                is_light: false,
                bg: rgb(17, 23, 36),
                rail: rgb(22, 30, 46),
                list_bg: rgb(20, 27, 42),
                surface: rgba(32, 42, 64, 0.95),
                surface_elevated: rgba(40, 52, 78, 0.98),
                surface_hover: rgba(255, 255, 255, 0.11),
                hairline: rgba(255, 255, 255, 0.16),
                border: rgba(255, 255, 255, 0.24),
                text: rgb(246, 249, 255),
                text_muted: rgb(180, 193, 216),
                accent: rgb(118, 186, 255),
                accent_text: rgb(8, 12, 20),
                success: rgb(86, 222, 138),
                warning: rgb(248, 194, 82),
                danger: rgb(250, 108, 108),
            },
        }
    }

    pub fn tokens(self, custom: &CustomColors) -> ThemeTokens {
        let mut t = self.base_tokens_with_blur(custom.glass_opacity, custom.backdrop_blur);
        if let Some(accent) = parse_hex_color(&custom.accent_hex) {
            t.accent = accent;
            t.accent_text = contrasting_ink(accent);
        }
        if let Some(bg) = parse_hex_color(&custom.bg_hex) {
            let a = if self.is_glassy() && custom.backdrop_blur {
                custom.glass_opacity.clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX)
            } else {
                1.0
            };
            t.is_light = relative_luma(bg) > 0.55;
            t.bg = with_alpha(bg, a);
            t.rail = with_alpha(darken(bg, 0.88), (a + 0.08).min(0.98));
            t.list_bg = with_alpha(darken(bg, 0.94), (a + 0.05).min(0.96));
        }
        if let Some(surface) = parse_hex_color(&custom.surface_hex) {
            let a = if self.is_glassy() && custom.backdrop_blur {
                (custom.glass_opacity + 0.08).clamp(0.68, 0.96)
            } else {
                1.0
            };
            t.surface = with_alpha(surface, a);
            t.surface_elevated = with_alpha(surface, (a + 0.06).min(0.98));
        }
        if let Some(text) = parse_hex_color(&custom.text_hex) {
            t.text = text;
        }
        t
    }

    pub fn iced_theme(self, custom: &CustomColors) -> Theme {
        let t = self.tokens(custom);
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CustomColors {
    #[serde(default)]
    pub accent_hex: String,
    #[serde(default)]
    pub bg_hex: String,
    #[serde(default)]
    pub surface_hex: String,
    #[serde(default)]
    pub text_hex: String,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f32,
    #[serde(default = "default_backdrop_blur")]
    pub backdrop_blur: bool,
}

fn default_glass_opacity() -> f32 {
    0.78
}

fn default_backdrop_blur() -> bool {
    true
}

impl Default for CustomColors {
    fn default() -> Self {
        Self {
            accent_hex: String::new(),
            bg_hex: String::new(),
            surface_hex: String::new(),
            text_hex: String::new(),
            glass_opacity: default_glass_opacity(),
            backdrop_blur: default_backdrop_blur(),
        }
    }
}

pub const ACCENT_SWATCHES: [(&str, &str); 6] = [
    ("Blue", "#5EA2FF"),
    ("Cyan", "#22D3EE"),
    ("Emerald", "#34D399"),
    ("Violet", "#A78BFA"),
    ("Amber", "#F59E0B"),
    ("Rose", "#F43F5E"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontPreference {
    System,
    #[default]
    Sans,
    Mono,
}

impl FontPreference {
    pub const ALL: [FontPreference; 3] = [Self::System, Self::Sans, Self::Mono];

    pub fn resolve(self, loaded: &LoadedFonts) -> Font {
        match self {
            Self::System => Font::DEFAULT,
            Self::Sans => loaded
                .sans_name
                .map(Font::with_name)
                .unwrap_or(Font::DEFAULT),
            Self::Mono => loaded
                .mono_name
                .map(Font::with_name)
                .unwrap_or(Font::MONOSPACE),
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct LoadedFonts {
    pub files: Vec<Vec<u8>>,
    pub sans_name: Option<&'static str>,
    pub mono_name: Option<&'static str>,
}

static LOADED_FONTS: OnceLock<LoadedFonts> = OnceLock::new();
static ACTIVE_FONT_PREF: AtomicU8 = AtomicU8::new(0);

pub fn init_loaded_fonts(loaded: LoadedFonts) {
    let _ = LOADED_FONTS.set(loaded);
}

pub fn set_active_font_pref(pref: FontPreference) {
    let code = match pref {
        FontPreference::System => 0,
        FontPreference::Sans => 1,
        FontPreference::Mono => 2,
    };
    ACTIVE_FONT_PREF.store(code, Ordering::Relaxed);
}

pub fn active_ui_font() -> Font {
    let pref = match ACTIVE_FONT_PREF.load(Ordering::Relaxed) {
        1 => FontPreference::Sans,
        2 => FontPreference::Mono,
        _ => FontPreference::System,
    };
    match LOADED_FONTS.get() {
        Some(loaded) => pref.resolve(loaded),
        None => match pref {
            FontPreference::Mono => Font::MONOSPACE,
            _ => Font::DEFAULT,
        },
    }
}

pub fn active_mono_font() -> Font {
    match LOADED_FONTS.get().and_then(|l| l.mono_name) {
        Some(name) => Font::with_name(name),
        None => Font::MONOSPACE,
    }
}

/// Load bundled OFL Plus Jakarta Sans + JetBrains Mono + Noto Sans Arabic TTFs
/// so Latin, code, and Arabic glyphs render reliably on every Linux distro and Windows.
pub fn load_system_fonts() -> LoadedFonts {
    #[allow(unused_mut)]
    let mut out = LoadedFonts {
        files: vec![
            BUNDLED_SANS_REGULAR.to_vec(),
            BUNDLED_SANS_SEMIBOLD.to_vec(),
            BUNDLED_MONO_REGULAR.to_vec(),
            BUNDLED_ARABIC_REGULAR.to_vec(),
        ],
        sans_name: Some("Plus Jakarta Sans"),
        mono_name: Some("JetBrains Mono"),
    };

    #[cfg(target_os = "windows")]
    {
        let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".to_string());
        let segoe = Path::new(&windir).join("Fonts").join("segoeui.ttf");
        if segoe.exists() {
            if let Ok(bytes) = std::fs::read(&segoe) {
                out.files.push(bytes);
            }
        }
    }

    out
}

pub fn parse_hex_color(raw: &str) -> Option<Color> {
    let s = raw.trim().trim_start_matches('#');
    if s.len() != 6 || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(rgb(r, g, b))
}

fn relative_luma(c: Color) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

fn contrasting_ink(c: Color) -> Color {
    if relative_luma(c) > 0.58 {
        rgb(10, 12, 18)
    } else {
        rgb(255, 255, 255)
    }
}

fn darken(c: Color, factor: f32) -> Color {
    Color {
        r: (c.r * factor).clamp(0.0, 1.0),
        g: (c.g * factor).clamp(0.0, 1.0),
        b: (c.b * factor).clamp(0.0, 1.0),
        a: c.a,
    }
}

fn lighten(c: Color, amount: f32) -> Color {
    Color {
        r: (c.r + amount).clamp(0.0, 1.0),
        g: (c.g + amount).clamp(0.0, 1.0),
        b: (c.b + amount).clamp(0.0, 1.0),
        a: c.a,
    }
}

pub fn avatar_color_for(name: &str) -> Color {
    const DARK_PALETTE: [Color; 7] = [
        rgb(88, 146, 245),
        rgb(52, 198, 148),
        rgb(168, 124, 248),
        rgb(240, 162, 64),
        rgb(236, 98, 132),
        rgb(56, 189, 218),
        rgb(122, 196, 94),
    ];
    let hash = name
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    DARK_PALETTE[hash % DARK_PALETTE.len()]
}

pub fn avatar_color_for_tokens(name: &str, tokens: ThemeTokens) -> Color {
    if !tokens.is_light {
        return avatar_color_for(name);
    }
    const LIGHT_PALETTE: [Color; 7] = [
        rgb(29, 78, 216),
        rgb(4, 120, 87),
        rgb(109, 40, 217),
        rgb(180, 83, 9),
        rgb(190, 18, 60),
        rgb(14, 116, 144),
        rgb(63, 98, 18),
    ];
    let hash = name
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    LIGHT_PALETTE[hash % LIGHT_PALETTE.len()]
}

#[derive(Debug, Clone, Copy)]
pub struct ThemeTokens {
    pub is_glassy: bool,
    pub is_light: bool,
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

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

fn frosted_background(base: Color, is_glassy: bool) -> Background {
    if is_glassy {
        let top = lighten(base, 0.055);
        let bottom = darken(base, 0.88);
        Background::Gradient(iced::Gradient::Linear(
            gradient::Linear::new(Radians(2.5))
                .add_stop(0.0, top)
                .add_stop(1.0, bottom),
        ))
    } else {
        Background::Color(base)
    }
}

pub fn workspace_bg_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.bg, tokens.is_glassy)),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn rail_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.rail, tokens.is_glassy)),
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

pub fn topbar_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_glassy {
            with_alpha(tokens.rail, (tokens.rail.a * 0.82).clamp(0.22, 0.88))
        } else {
            tokens.bg
        })),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn sheet_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface_elevated, tokens.is_glassy)),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: 12.0.into(),
        },
        shadow: if tokens.is_glassy {
            Shadow {
                color: with_alpha(Color::BLACK, 0.28),
                offset: Vector::new(0.0, 6.0),
                blur_radius: 18.0,
            }
        } else {
            Shadow::default()
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Sleek hairline / frosted interactive card for grouped Detail & Editor sections.
pub fn glass_card_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface, tokens.is_glassy)),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: 11.0.into(),
        },
        shadow: if tokens.is_glassy {
            Shadow {
                color: with_alpha(Color::BLACK, 0.20),
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            }
        } else {
            Shadow::default()
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn subtle_tile_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface, tokens.is_glassy)),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: 9.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn tooltip_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface_elevated)),
        border: Border {
            color: tokens.border,
            width: 1.0,
            radius: 7.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, 0.32),
            offset: Vector::new(0.0, 2.0),
            blur_radius: 8.0,
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn resize_handle_style(
    tokens: ThemeTokens,
    dragging: bool,
) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if dragging {
            with_alpha(tokens.accent, 0.65)
        } else {
            tokens.hairline
        })),
        ..Default::default()
    }
}

pub fn avatar_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(color, 0.18))),
        border: Border {
            color: with_alpha(color, 0.35),
            width: 1.0,
            radius: 9.0.into(),
        },
        text_color: Some(color),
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

pub fn pill_btn(color: Color) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg_alpha = match status {
            button::Status::Hovered => 0.24,
            button::Status::Pressed => 0.30,
            _ => 0.14,
        };
        button::Style {
            background: Some(Background::Color(with_alpha(color, bg_alpha))),
            text_color: color,
            border: Border {
                color: with_alpha(color, 0.42),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    })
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
            Some(Background::Color(with_alpha(tokens.accent, 0.12)))
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    Some(Background::Color(with_alpha(tokens.text, 0.07)))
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
                radius: 7.0.into(),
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
                radius: 7.0.into(),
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
        let bg = if tokens.is_glassy {
            tokens.surface_elevated
        } else {
            tokens.surface
        };
        text_input::Style {
            background: Background::Color(bg),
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

pub fn text_editor_style(
    tokens: ThemeTokens,
) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |_, status| {
        let border_color = match status {
            text_editor::Status::Focused { .. } => tokens.accent,
            text_editor::Status::Hovered => tokens.border,
            _ => tokens.hairline,
        };
        let bg = if tokens.is_glassy {
            tokens.surface_elevated
        } else {
            tokens.surface
        };
        text_editor::Style {
            background: Background::Color(bg),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 7.0.into(),
            },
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
        let bg = if tokens.is_glassy {
            tokens.surface_elevated
        } else {
            tokens.surface
        };
        pick_list::Style {
            text_color: tokens.text,
            placeholder_color: tokens.text_muted,
            handle_color: tokens.text_muted,
            background: Background::Color(bg),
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
    fn four_free_themes_and_custom_color_overrides() {
        assert_eq!(AppTheme::ALL.len(), 4);
        let default_custom = CustomColors::default();
        for theme in AppTheme::ALL {
            assert!(!theme.display_name().is_empty());
            let _ = theme.tokens(&default_custom);
        }

        // Glassy must produce frosted translucent canvas + higher-opacity cards,
        // and enforce the 0.60 minimum readability floor.
        let glassy = AppTheme::Glassy.tokens(&default_custom);
        assert!(glassy.bg.a < 1.0);
        assert!(glassy.surface.a > glassy.bg.a);
        let too_low = CustomColors {
            glass_opacity: 0.10,
            ..Default::default()
        };
        let floored = AppTheme::Glassy.tokens(&too_low);
        assert!((floored.bg.a - GLASS_OPACITY_MIN).abs() < 0.001);

        // Light theme uses darkened avatar ink colors for readable contrast on white surfaces
        let light = AppTheme::Light.tokens(&default_custom);
        let dark = AppTheme::Dark.tokens(&default_custom);
        assert!(light.is_light);
        assert!(!dark.is_light);
        assert!(
            relative_luma(avatar_color_for_tokens("GitHub", light))
                < relative_luma(avatar_color_for_tokens("GitHub", dark))
        );

        // Bundled fonts present (Plus Jakarta Sans Regular/SemiBold + JetBrains Mono + Noto Sans Arabic)
        let fonts = load_system_fonts();
        assert_eq!(fonts.sans_name, Some("Plus Jakarta Sans"));
        assert_eq!(fonts.mono_name, Some("JetBrains Mono"));
        assert!(fonts.files.len() >= 4);

        // System, Sans, and Mono resolve to distinct font preferences
        assert_eq!(FontPreference::System.resolve(&fonts), Font::DEFAULT);
        assert_ne!(
            FontPreference::System.resolve(&fonts),
            FontPreference::Sans.resolve(&fonts)
        );
        assert_ne!(
            FontPreference::Sans.resolve(&fonts),
            FontPreference::Mono.resolve(&fonts)
        );

        // Custom accent hex overrides cleanly
        let custom = CustomColors {
            accent_hex: "#22D3EE".to_string(),
            bg_hex: "#101010".to_string(),
            ..Default::default()
        };
        let t = AppTheme::Dark.tokens(&custom);
        assert_eq!(parse_hex_color("#22D3EE"), Some(t.accent));
        assert_eq!(parse_hex_color("not-hex"), None);
    }
}
