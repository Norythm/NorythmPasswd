#[cfg(target_os = "windows")]
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::OnceLock;

use iced::gradient;
use iced::widget::overlay::menu;
use iced::widget::{button, container, pick_list, progress_bar, rule, text_editor, text_input};
use iced::{Background, Border, Color, Font, Radians, Shadow, Theme, Vector};
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

// Bundled OFL static fonts (Regular + SemiBold) for crisp Latin, Arabic, and Monospace rendering.
const FONT_INTER_REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const FONT_INTER_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");
const FONT_IBM_AR_REGULAR: &[u8] = include_bytes!("../assets/fonts/IBMPlexSansArabic-Regular.ttf");
const FONT_IBM_AR_SEMIBOLD: &[u8] =
    include_bytes!("../assets/fonts/IBMPlexSansArabic-SemiBold.ttf");
const FONT_JAKARTA_REGULAR: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-Regular.ttf");
const FONT_JAKARTA_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/PlusJakartaSans-SemiBold.ttf");
const FONT_OUTFIT_REGULAR: &[u8] = include_bytes!("../assets/fonts/Outfit-Regular.ttf");
const FONT_OUTFIT_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Outfit-SemiBold.ttf");
const FONT_MANROPE_REGULAR: &[u8] = include_bytes!("../assets/fonts/Manrope-Regular.ttf");
const FONT_MANROPE_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Manrope-SemiBold.ttf");
const FONT_SPACE_REGULAR: &[u8] = include_bytes!("../assets/fonts/SpaceGrotesk-Regular.ttf");
const FONT_SPACE_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SpaceGrotesk-SemiBold.ttf");
const FONT_CAIRO_REGULAR: &[u8] = include_bytes!("../assets/fonts/Cairo-Regular.ttf");
const FONT_CAIRO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Cairo-SemiBold.ttf");
const FONT_MONO_REGULAR: &[u8] = include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf");
const FONT_NOTO_AR_REGULAR: &[u8] = include_bytes!("../assets/fonts/NotoSansArabic-Regular.ttf");

/// True frosted-glass alpha bounds (`20%–95%`, default `42%`).
pub const GLASS_OPACITY_MIN: f32 = 0.20;
pub const GLASS_OPACITY_MAX: f32 = 0.95;

/// 16 curated high-contrast instant-pick palette swatches for Categories (2 rows × 8).
pub const CATEGORY_COLOR_SWATCHES: [&str; 16] = [
    "#DC2626", // Crimson
    "#F97316", // Coral
    "#F59E0B", // Amber
    "#EAB308", // Gold
    "#84CC16", // Lime
    "#10B981", // Emerald
    "#14B8A6", // Teal
    "#06B6D4", // Cyan
    "#0EA5E9", // Sky
    "#2563EB", // Cobalt
    "#6366F1", // Indigo
    "#8B5CF6", // Violet
    "#A855F7", // Purple
    "#D946EF", // Magenta
    "#F43F5E", // Rose
    "#64748B", // Slate
];

/// Resolve a category's display color: prefers an active live-drag preview, then its saved custom
/// hex, otherwise picks a distinct deterministic swatch from `CATEGORY_COLOR_SWATCHES`.
pub fn resolved_category_color(name: &str, saved_hex: Option<&str>, fallback: Color) -> Color {
    if let Some(hex) = saved_hex {
        if let Some(c) = parse_hex_color(hex) {
            return c;
        }
    }
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return fallback;
    }
    let hash = trimmed
        .to_lowercase()
        .bytes()
        .fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize));
    parse_hex_color(CATEGORY_COLOR_SWATCHES[hash % CATEGORY_COLOR_SWATCHES.len()])
        .unwrap_or(fallback)
}

/// Resolve a category's color honoring an in-flight live color-picker preview (`(cat_name, hex)`).
pub fn resolved_category_color_with_preview(
    name: &str,
    saved_hex: Option<&str>,
    preview: Option<(&str, &str)>,
    fallback: Color,
) -> Color {
    if let Some((p_cat, p_hex)) = preview {
        if p_cat.trim().eq_ignore_ascii_case(name.trim()) {
            if let Some(c) = parse_hex_color(p_hex) {
                return c;
            }
        }
    }
    resolved_category_color(name, saved_hex, fallback)
}

/// Adapt any custom category color (even pure yellow, cyan, white, or near-black) so text,
/// icons, and pill borders stay crisp and readable across both Dark and Light themes.
pub fn category_ink_color(raw: Color, tokens: ThemeTokens) -> Color {
    let luma = relative_luma(raw);
    if tokens.is_light {
        // Darken overly bright custom colors (yellow, cyan, lime, white) on light surfaces
        if luma > 0.54 {
            let factor = (0.46 / luma).clamp(0.32, 0.85);
            darken(raw, factor)
        } else {
            raw
        }
    } else {
        // Lift overly dark custom colors (near-black, deep navy) on dark surfaces
        if luma < 0.32 {
            let lift = ((0.44 - luma) / (1.0 - luma).max(0.1)).clamp(0.28, 0.72);
            color_lerp(raw, Color::WHITE, lift)
        } else {
            raw
        }
    }
}

/// Contrasting 1px outline for circular category dots so white dots on light themes and black
/// dots on dark themes remain clearly visible.
pub fn category_dot_border(raw: Color, tokens: ThemeTokens) -> Color {
    let luma = relative_luma(raw);
    if tokens.is_light && luma > 0.72 {
        with_alpha(tokens.text, 0.35)
    } else if !tokens.is_light && luma < 0.22 {
        with_alpha(Color::WHITE, 0.42)
    } else {
        with_alpha(raw, 0.30)
    }
}

/// Unified 4/8/12/16/24px spacing rhythm across all screens.
#[allow(dead_code)]
pub mod space_scale {
    pub const XS: u16 = 4;
    pub const SM: u16 = 8;
    pub const MD: u16 = 12;
    pub const LG: u16 = 16;
    pub const XL: u16 = 24;
}

/// Consistent corner-radius scale for buttons, inputs, cards, hero sheets, and pills.
#[allow(dead_code)]
pub mod radius {
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 8.0;
    pub const LG: f32 = 12.0;
    pub const XL: f32 = 16.0;
    pub const PILL: f32 = 999.0;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    #[default]
    #[serde(
        alias = "dark",
        alias = "obsidian_dark",
        alias = "obsidian_luxury",
        alias = "noir_studio",
        alias = "noir"
    )]
    Obsidian,
    #[serde(alias = "glassy")]
    FrostedGlass,
    PitchOled,
    TokyoNight,
    CatppuccinMocha,
    #[serde(alias = "nordic_frost")]
    NordFrost,
    RosePine,
    #[serde(alias = "dracula")]
    CyberpunkNeon,
    #[serde(alias = "emerald_forest")]
    EmeraldNight,
    #[serde(alias = "light", alias = "slate_light")]
    AlabasterLight,
    WarmPaper,
    #[serde(alias = "brutalist_mono")]
    Monochrome,
}

impl AppTheme {
    pub const ALL: [AppTheme; 12] = [
        Self::Obsidian,
        Self::CyberpunkNeon,
        Self::EmeraldNight,
        Self::NordFrost,
        Self::CatppuccinMocha,
        Self::RosePine,
        Self::PitchOled,
        Self::TokyoNight,
        Self::FrostedGlass,
        Self::AlabasterLight,
        Self::WarmPaper,
        Self::Monochrome,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Obsidian => "Noir Studio",
            Self::FrostedGlass => "Frosted Glass",
            Self::PitchOled => "Pitch OLED",
            Self::TokyoNight => "Tokyo Night",
            Self::CatppuccinMocha => "Catppuccin Mocha",
            Self::NordFrost => "Nordic Frost",
            Self::RosePine => "Rosé Pine",
            Self::CyberpunkNeon => "Cyberpunk Neon",
            Self::EmeraldNight => "Emerald Forest",
            Self::AlabasterLight => "Alabaster Light",
            Self::WarmPaper => "Warm Paper",
            Self::Monochrome => "Brutalist Mono",
        }
    }

    pub fn is_glassy(self) -> bool {
        matches!(self, Self::FrostedGlass)
    }

    pub fn is_light_base(self) -> bool {
        matches!(self, Self::AlabasterLight | Self::WarmPaper)
    }

    /// Solid base palette + structural personality tokens for each of the 12 crafted themes.
    pub fn solid_tokens(self) -> ThemeTokens {
        match self {
            // 1. Noir Studio (Flagship Default) — matte #09090B obsidian canvas + pure #FFFFFF CTAs + hairline borders
            Self::Obsidian => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(9, 9, 11),
                list_bg: rgb(9, 9, 11),
                bg: rgb(9, 9, 11),
                surface: rgb(17, 17, 19),
                surface_elevated: rgb(20, 20, 23),
                surface_hover: rgb(24, 24, 27),
                hairline: rgb(36, 36, 40),
                border: rgb(58, 58, 66),
                text: rgb(250, 250, 250),
                text_muted: rgb(142, 142, 147),
                accent: rgb(255, 255, 255),
                accent_text: rgb(9, 9, 11),
                pro_accent: rgb(228, 228, 231),
                success: rgb(52, 211, 153),
                warning: rgb(245, 158, 11),
                danger: rgb(248, 113, 113),
                card_radius: 12.0,
                input_radius: 12.0,
                border_width: 1.0,
                card_elevation_contrast: 0.16,
                accent_glow: 0.0,
            },
            // 2. Cyberpunk Neon — deep indigo-void #090616 + electric magenta/cyan + sharp 6px corners
            Self::CyberpunkNeon => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(6, 4, 16),
                list_bg: rgb(11, 7, 28),
                bg: rgb(9, 6, 22),
                surface: rgb(20, 13, 44),
                surface_elevated: rgb(30, 19, 64),
                surface_hover: rgb(42, 27, 86),
                hairline: rgba(0, 240, 255, 0.22),
                border: rgba(255, 46, 151, 0.52),
                text: rgb(248, 245, 255),
                text_muted: rgb(178, 166, 218),
                accent: rgb(255, 46, 151),
                accent_text: rgb(12, 4, 22),
                pro_accent: rgb(0, 240, 255),
                success: rgb(0, 245, 160),
                warning: rgb(255, 214, 10),
                danger: rgb(255, 77, 109),
                card_radius: 6.0,
                input_radius: 5.0,
                border_width: 1.25,
                card_elevation_contrast: 0.34,
                accent_glow: 0.36,
            },
            // 3. Emerald Forest — rich deep pine #071510 + jade surfaces #0F241C + vibrant emerald
            Self::EmeraldNight => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(4, 15, 11),
                list_bg: rgb(8, 24, 18),
                bg: rgb(7, 21, 16),
                surface: rgb(15, 36, 28),
                surface_elevated: rgb(22, 51, 40),
                surface_hover: rgb(30, 68, 54),
                hairline: rgba(110, 231, 183, 0.14),
                border: rgba(110, 231, 183, 0.30),
                text: rgb(238, 253, 246),
                text_muted: rgb(150, 198, 178),
                accent: rgb(16, 185, 129),
                accent_text: rgb(4, 20, 14),
                pro_accent: rgb(251, 191, 36),
                success: rgb(74, 222, 128),
                warning: rgb(251, 191, 36),
                danger: rgb(248, 113, 113),
                card_radius: 14.0,
                input_radius: 10.0,
                border_width: 1.0,
                card_elevation_contrast: 0.24,
                accent_glow: 0.18,
            },
            // 4. Nordic Frost — cool arctic slate-blue #1B2230 + icy glacier cards #242E40
            Self::NordFrost => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(21, 27, 38),
                list_bg: rgb(25, 32, 46),
                bg: rgb(27, 34, 48),
                surface: rgb(36, 46, 64),
                surface_elevated: rgb(46, 58, 80),
                surface_hover: rgb(58, 73, 100),
                hairline: rgba(186, 230, 253, 0.14),
                border: rgba(186, 230, 253, 0.28),
                text: rgb(242, 247, 252),
                text_muted: rgb(168, 188, 214),
                accent: rgb(125, 211, 252),
                accent_text: rgb(12, 22, 36),
                pro_accent: rgb(235, 203, 139),
                success: rgb(163, 190, 140),
                warning: rgb(235, 203, 139),
                danger: rgb(224, 108, 117),
                card_radius: 11.0,
                input_radius: 8.0,
                border_width: 1.0,
                card_elevation_contrast: 0.20,
                accent_glow: 0.16,
            },
            // 5. Catppuccin Mocha — warm mauve-tinted dark #1E1E2E + pastel lavender/peach surfaces
            Self::CatppuccinMocha => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(24, 24, 37),
                list_bg: rgb(27, 27, 42),
                bg: rgb(30, 30, 46),
                surface: rgb(43, 44, 63),
                surface_elevated: rgb(54, 55, 78),
                surface_hover: rgb(68, 70, 96),
                hairline: rgba(203, 166, 247, 0.14),
                border: rgba(203, 166, 247, 0.30),
                text: rgb(226, 232, 252),
                text_muted: rgb(172, 179, 206),
                accent: rgb(203, 166, 247),
                accent_text: rgb(24, 24, 37),
                pro_accent: rgb(250, 179, 135),
                success: rgb(166, 227, 161),
                warning: rgb(250, 179, 135),
                danger: rgb(243, 139, 168),
                card_radius: 14.0,
                input_radius: 10.0,
                border_width: 1.0,
                card_elevation_contrast: 0.22,
                accent_glow: 0.18,
            },
            // 6. Rosé Pine — deep plum-rose #191724 + soft rose-gold #EBBCBA accent
            Self::RosePine => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(19, 17, 28),
                list_bg: rgb(24, 22, 35),
                bg: rgb(25, 23, 36),
                surface: rgb(38, 35, 58),
                surface_elevated: rgb(49, 45, 74),
                surface_hover: rgb(62, 57, 92),
                hairline: rgba(235, 188, 186, 0.14),
                border: rgba(235, 188, 186, 0.28),
                text: rgb(242, 239, 252),
                text_muted: rgb(180, 174, 204),
                accent: rgb(235, 188, 186),
                accent_text: rgb(25, 23, 36),
                pro_accent: rgb(246, 193, 119),
                success: rgb(156, 207, 216),
                warning: rgb(246, 193, 119),
                danger: rgb(235, 111, 146),
                card_radius: 15.0,
                input_radius: 11.0,
                border_width: 1.0,
                card_elevation_contrast: 0.20,
                accent_glow: 0.16,
            },
            // 7. Pitch OLED — true #000000 canvas + stark minimal #0D0D0D cards + crisp cyan
            Self::PitchOled => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(0, 0, 0),
                list_bg: rgb(4, 4, 5),
                bg: rgb(0, 0, 0),
                surface: rgb(13, 13, 13),
                surface_elevated: rgb(22, 22, 25),
                surface_hover: rgb(33, 33, 38),
                hairline: rgb(36, 36, 40),
                border: rgb(66, 68, 76),
                text: rgb(255, 255, 255),
                text_muted: rgb(164, 168, 178),
                accent: rgb(34, 211, 238),
                accent_text: rgb(2, 10, 14),
                pro_accent: rgb(251, 191, 36),
                success: rgb(52, 211, 153),
                warning: rgb(251, 191, 36),
                danger: rgb(248, 113, 113),
                card_radius: 10.0,
                input_radius: 8.0,
                border_width: 1.0,
                card_elevation_contrast: 0.08,
                accent_glow: 0.10,
            },
            // 8. Tokyo Night — deep twilight indigo with crisp luminous periwinkle separation
            Self::TokyoNight => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(17, 19, 31),
                list_bg: rgb(21, 23, 38),
                bg: rgb(22, 24, 39),
                surface: rgb(35, 39, 62),
                surface_elevated: rgb(46, 52, 82),
                surface_hover: rgb(59, 67, 104),
                hairline: rgba(122, 162, 247, 0.16),
                border: rgba(122, 162, 247, 0.32),
                text: rgb(220, 228, 255),
                text_muted: rgb(154, 168, 212),
                accent: rgb(122, 162, 247),
                accent_text: rgb(16, 20, 34),
                pro_accent: rgb(187, 154, 247),
                success: rgb(158, 206, 106),
                warning: rgb(224, 175, 104),
                danger: rgb(247, 118, 142),
                card_radius: 10.0,
                input_radius: 8.0,
                border_width: 1.0,
                card_elevation_contrast: 0.24,
                accent_glow: 0.20,
            },
            // 9. Frosted Glass — luminous midnight sapphire glass with clear surface separation
            Self::FrostedGlass => ThemeTokens {
                is_glassy: true,
                is_light: false,
                rail: rgb(14, 25, 48),
                list_bg: rgb(13, 23, 44),
                bg: rgb(10, 20, 38),
                surface: rgb(26, 42, 72),
                surface_elevated: rgb(36, 56, 94),
                surface_hover: rgba(255, 255, 255, 0.14),
                hairline: rgba(255, 255, 255, 0.16),
                border: rgba(255, 255, 255, 0.28),
                text: rgb(248, 251, 255),
                text_muted: rgb(192, 210, 236),
                accent: rgb(96, 184, 255),
                accent_text: rgb(8, 14, 24),
                pro_accent: rgb(252, 200, 92),
                success: rgb(86, 226, 144),
                warning: rgb(248, 194, 82),
                danger: rgb(252, 110, 116),
                card_radius: 15.0,
                input_radius: 11.0,
                border_width: 1.0,
                card_elevation_contrast: 0.26,
                accent_glow: 0.22,
            },
            // 10. Alabaster Light — crisp Apple-style #F5F7FA + pure #FFFFFF floating cards
            Self::AlabasterLight => ThemeTokens {
                is_glassy: false,
                is_light: true,
                rail: rgb(236, 240, 247),
                list_bg: rgb(242, 245, 250),
                bg: rgb(245, 247, 250),
                surface: rgb(255, 255, 255),
                surface_elevated: rgb(255, 255, 255),
                surface_hover: rgb(234, 239, 248),
                hairline: rgb(220, 227, 238),
                border: rgb(192, 203, 222),
                text: rgb(15, 23, 42),
                text_muted: rgb(78, 91, 112),
                accent: rgb(37, 99, 235),
                accent_text: rgb(255, 255, 255),
                pro_accent: rgb(180, 83, 9),
                success: rgb(21, 128, 61),
                warning: rgb(180, 83, 9),
                danger: rgb(190, 28, 28),
                card_radius: 13.0,
                input_radius: 9.0,
                border_width: 1.0,
                card_elevation_contrast: 0.16,
                accent_glow: 0.12,
            },
            // 11. Warm Paper — editorial cream #F6F1E7 + warm sand cards #EFE8DA + terracotta/espresso
            Self::WarmPaper => ThemeTokens {
                is_glassy: false,
                is_light: true,
                rail: rgb(236, 228, 213),
                list_bg: rgb(242, 236, 223),
                bg: rgb(246, 241, 231),
                surface: rgb(239, 232, 218),
                surface_elevated: rgb(251, 248, 241),
                surface_hover: rgb(230, 221, 204),
                hairline: rgb(216, 204, 186),
                border: rgb(188, 173, 151),
                text: rgb(35, 26, 20),
                text_muted: rgb(104, 88, 74),
                accent: rgb(194, 89, 46),
                accent_text: rgb(255, 252, 248),
                pro_accent: rgb(161, 98, 7),
                success: rgb(22, 128, 68),
                warning: rgb(180, 83, 9),
                danger: rgb(185, 28, 28),
                card_radius: 9.0,
                input_radius: 7.0,
                border_width: 1.0,
                card_elevation_contrast: 0.14,
                accent_glow: 0.08,
            },
            // 12. Brutalist Mono — stark #0A0A0A / #FFFFFF + sharp 2px corners + bold 1.5px borders
            Self::Monochrome => ThemeTokens {
                is_glassy: false,
                is_light: false,
                rail: rgb(5, 5, 5),
                list_bg: rgb(10, 10, 10),
                bg: rgb(10, 10, 10),
                surface: rgb(18, 18, 18),
                surface_elevated: rgb(28, 28, 28),
                surface_hover: rgb(40, 40, 40),
                hairline: rgb(82, 82, 82),
                border: rgb(163, 163, 163),
                text: rgb(255, 255, 255),
                text_muted: rgb(182, 182, 182),
                accent: rgb(255, 255, 255),
                accent_text: rgb(0, 0, 0),
                pro_accent: rgb(232, 232, 232),
                success: rgb(230, 230, 230),
                warning: rgb(204, 204, 204),
                danger: rgb(248, 113, 113),
                card_radius: 2.0,
                input_radius: 2.0,
                border_width: 1.5,
                card_elevation_contrast: 0.06,
                accent_glow: 0.0,
            },
        }
    }

    pub fn base_tokens(self, glass_opacity: f32) -> ThemeTokens {
        self.base_tokens_with_glass(glass_opacity, self.is_glassy(), true)
    }

    /// Build tokens with optional true translucent frosted-glass layering (works on `FrostedGlass`
    /// or ANY theme when `glass_enabled` is toggled on).
    pub fn base_tokens_with_glass(
        self,
        glass_opacity: f32,
        glass_enabled: bool,
        backdrop_blur: bool,
    ) -> ThemeTokens {
        let mut t = self.solid_tokens();
        let active_glass = self.is_glassy() || glass_enabled;
        if !active_glass {
            t.is_glassy = false;
            return t;
        }

        let alpha = glass_opacity.clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX);
        t.is_glassy = true;

        // Genuine frosted glass with guaranteed readability: root canvas stays translucent so OS
        // wallpaper & compositor blur shine through, while sidebar, cards, and docked inspector
        // receive a strong frosted backing (`clamp(opacity + 0.30, 0.72, 0.94)`) + crisp 1px
        // luminous edge borders so text never turns unreadable against busy wallpapers.
        if backdrop_blur {
            let frosted_panel = (alpha + 0.30).clamp(0.72, 0.94);
            let frosted_elevated = (alpha + 0.36).clamp(0.78, 0.96);
            t.bg = with_alpha(t.bg, alpha);
            t.rail = with_alpha(
                if t.is_light {
                    lighten(t.rail, 0.03)
                } else {
                    lighten(t.rail, 0.02)
                },
                frosted_panel,
            );
            t.list_bg = with_alpha(t.list_bg, frosted_panel);
            t.surface = if t.is_light {
                with_alpha(rgb(255, 255, 255), (alpha + 0.34).clamp(0.76, 0.95))
            } else {
                with_alpha(lighten(t.surface, 0.05), frosted_panel)
            };
            t.surface_elevated = if t.is_light {
                with_alpha(rgb(255, 255, 255), (alpha + 0.40).clamp(0.82, 0.97))
            } else {
                with_alpha(lighten(t.surface_elevated, 0.07), frosted_elevated)
            };
        } else {
            let frosted_panel = (alpha + 0.36).clamp(0.76, 0.96);
            t.bg = with_alpha(t.bg, (alpha + 0.34).clamp(0.72, 0.96));
            t.rail = with_alpha(t.rail, (alpha + 0.38).clamp(0.78, 0.97));
            t.list_bg = with_alpha(t.list_bg, frosted_panel);
            t.surface = with_alpha(lighten(t.surface, 0.05), (alpha + 0.40).clamp(0.80, 0.97));
            t.surface_elevated =
                with_alpha(lighten(t.surface_elevated, 0.07), (alpha + 0.44).clamp(0.86, 0.98));
        }

        if t.is_light {
            t.surface_hover = rgba(15, 23, 42, 0.08);
            t.hairline = rgba(15, 23, 42, 0.14);
            t.border = rgba(15, 23, 42, 0.22);
        } else {
            t.surface_hover = rgba(255, 255, 255, 0.13);
            t.hairline = rgba(255, 255, 255, 0.18);
            t.border = rgba(255, 255, 255, 0.30);
        }
        t
    }

    pub fn tokens(self, custom: &CustomColors) -> ThemeTokens {
        let active_glass = self.is_glassy() || custom.glass_mode;
        let mut t =
            self.base_tokens_with_glass(custom.glass_opacity, active_glass, custom.backdrop_blur);
        if let Some(accent) = parse_hex_color(&custom.accent_hex) {
            t.accent = accent;
            t.accent_text = contrasting_ink(accent);
        }
        if let Some(bg) = parse_hex_color(&custom.bg_hex) {
            t.is_light = relative_luma(bg) > 0.55;
            let a = if active_glass && custom.backdrop_blur {
                custom.glass_opacity.clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX)
            } else if active_glass {
                (custom.glass_opacity + 0.42).clamp(0.76, 0.98)
            } else {
                1.0
            };
            t.bg = with_alpha(bg, a);
            t.rail = with_alpha(
                darken(bg, 0.88),
                if active_glass {
                    (custom.glass_opacity + 0.30).clamp(0.72, 0.94)
                } else {
                    1.0
                },
            );
            t.list_bg = with_alpha(
                darken(bg, 0.94),
                if active_glass {
                    (custom.glass_opacity + 0.30).clamp(0.72, 0.94)
                } else {
                    1.0
                },
            );
            if t.is_light {
                t.hairline = if active_glass {
                    rgba(255, 255, 255, 0.65)
                } else {
                    rgba(15, 23, 42, 0.12)
                };
                t.border = rgba(15, 23, 42, 0.20);
                t.surface_hover = rgba(15, 23, 42, 0.08);
            } else {
                t.hairline = rgba(255, 255, 255, if active_glass { 0.14 } else { 0.09 });
                t.border = rgba(255, 255, 255, if active_glass { 0.24 } else { 0.17 });
                t.surface_hover = rgba(255, 255, 255, 0.10);
            }
        }
        if let Some(surface) = parse_hex_color(&custom.surface_hex) {
            let a = if active_glass && custom.backdrop_blur {
                (custom.glass_opacity + 0.30).clamp(0.72, 0.94)
            } else if active_glass {
                (custom.glass_opacity + 0.40).clamp(0.80, 0.97)
            } else {
                1.0
            };
            t.surface = with_alpha(surface, a);
            t.surface_elevated = with_alpha(
                if t.is_light {
                    surface
                } else {
                    lighten(surface, 0.05)
                },
                (a + 0.05).min(0.97),
            );
        }
        if let Some(text) = parse_hex_color(&custom.text_hex) {
            t.text = text;
            t.text_muted = if relative_luma(text) > 0.5 {
                darken(text, 0.64)
            } else {
                lighten(text, 0.34)
            };
        }
        t
    }

    pub fn iced_theme_from_tokens(self, t: ThemeTokens) -> Theme {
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
    #[serde(default)]
    pub glass_mode: bool,
    #[serde(default = "default_glass_opacity")]
    pub glass_opacity: f32,
    #[serde(default = "default_backdrop_blur")]
    pub backdrop_blur: bool,
    #[serde(default)]
    pub auto_harmonize: bool,
}

fn default_glass_opacity() -> f32 {
    0.42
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
            glass_mode: false,
            glass_opacity: default_glass_opacity(),
            backdrop_blur: default_backdrop_blur(),
            auto_harmonize: false,
        }
    }
}

/// Curated OFL font library + System fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FontPreference {
    #[default]
    #[serde(alias = "sans")]
    Inter,
    IbmPlexArabic,
    PlusJakartaSans,
    Outfit,
    Manrope,
    SpaceGrotesk,
    Cairo,
    #[serde(alias = "mono")]
    JetBrainsMono,
    System,
}

impl FontPreference {
    pub const ALL: [FontPreference; 9] = [
        Self::Inter,
        Self::IbmPlexArabic,
        Self::PlusJakartaSans,
        Self::Outfit,
        Self::Manrope,
        Self::SpaceGrotesk,
        Self::Cairo,
        Self::JetBrainsMono,
        Self::System,
    ];

    pub fn display_name(self) -> &'static str {
        match self {
            Self::Inter => "Inter",
            Self::IbmPlexArabic => "IBM Plex Arabic",
            Self::PlusJakartaSans => "Plus Jakarta Sans",
            Self::Outfit => "Outfit",
            Self::Manrope => "Manrope",
            Self::SpaceGrotesk => "Space Grotesk",
            Self::Cairo => "Cairo",
            Self::JetBrainsMono => "JetBrains Mono",
            Self::System => "System Default",
        }
    }

    pub fn family_name(self) -> Option<&'static str> {
        match self {
            Self::Inter => Some("Inter"),
            Self::IbmPlexArabic => Some("IBM Plex Sans Arabic"),
            Self::PlusJakartaSans => Some("Plus Jakarta Sans"),
            Self::Outfit => Some("Outfit"),
            Self::Manrope => Some("Manrope"),
            Self::SpaceGrotesk => Some("Space Grotesk"),
            Self::Cairo => Some("Cairo"),
            Self::JetBrainsMono => Some("JetBrains Mono"),
            Self::System => None,
        }
    }

    pub fn sample_text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::IbmPlexArabic | Self::Cairo, _) | (_, Lang::Ar) => {
                "خزنة كلمات المرور · Aa 123"
            }
            (Self::JetBrainsMono, _) => "k8#Px9!mQ · 482 910",
            _ => "Vault Security · Aa Bb 123",
        }
    }

    pub fn resolve(self, lang: Lang) -> Font {
        // Default `Inter` automatically pairs with `IBM Plex Sans Arabic` in Arabic mode!
        if self == Self::Inter && lang.is_rtl() {
            return Font::with_name("IBM Plex Sans Arabic");
        }
        match self.family_name() {
            Some(name) => Font::with_name(name),
            None => Font::DEFAULT,
        }
    }

    /// Direct preview font regardless of active language (so each font card shows its own face).
    pub fn preview_font(self) -> Font {
        match self.family_name() {
            Some(name) => Font::with_name(name),
            None => Font::DEFAULT,
        }
    }

    /// SemiBold preview font so each Font Picker card showcases its authentic weight & character.
    pub fn preview_font_semibold(self) -> Font {
        Font {
            weight: iced::font::Weight::Semibold,
            ..self.preview_font()
        }
    }
}

/// UI Density / Font Scale presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UiDensity {
    Compact,
    #[default]
    Normal,
    Large,
}

impl UiDensity {
    pub const ALL: [UiDensity; 3] = [Self::Compact, Self::Normal, Self::Large];

    pub fn scale(self) -> f32 {
        match self {
            Self::Compact => 0.95,
            Self::Normal => 1.04,
            Self::Large => 1.15,
        }
    }
}

#[derive(Debug, Clone, Default)]
pub struct LoadedFonts {
    pub files: Vec<Vec<u8>>,
}

static LOADED_FONTS: OnceLock<LoadedFonts> = OnceLock::new();
static ACTIVE_FONT_PREF: AtomicU8 = AtomicU8::new(0);
static ACTIVE_LANG_CODE: AtomicU8 = AtomicU8::new(0);
static ACTIVE_DENSITY: AtomicU8 = AtomicU8::new(1);

pub fn init_loaded_fonts(loaded: LoadedFonts) {
    let _ = LOADED_FONTS.set(loaded);
}

pub fn set_active_font_pref(pref: FontPreference) {
    let code = match pref {
        FontPreference::Inter => 0,
        FontPreference::IbmPlexArabic => 1,
        FontPreference::PlusJakartaSans => 2,
        FontPreference::Outfit => 3,
        FontPreference::Manrope => 4,
        FontPreference::SpaceGrotesk => 5,
        FontPreference::Cairo => 6,
        FontPreference::JetBrainsMono => 7,
        FontPreference::System => 8,
    };
    ACTIVE_FONT_PREF.store(code, Ordering::Relaxed);
}

pub fn set_active_lang(lang: Lang) {
    ACTIVE_LANG_CODE.store(if lang.is_rtl() { 1 } else { 0 }, Ordering::Relaxed);
}

pub fn set_active_density(density: UiDensity) {
    let code = match density {
        UiDensity::Compact => 0,
        UiDensity::Normal => 1,
        UiDensity::Large => 2,
    };
    ACTIVE_DENSITY.store(code, Ordering::Relaxed);
}

pub fn active_density_scale() -> f32 {
    match ACTIVE_DENSITY.load(Ordering::Relaxed) {
        0 => UiDensity::Compact.scale(),
        2 => UiDensity::Large.scale(),
        _ => UiDensity::Normal.scale(),
    }
}

/// Scale a base font size according to the user's active UI Density preference.
pub fn sz(base: f32) -> f32 {
    (base * active_density_scale()).round()
}

pub fn active_ui_font() -> Font {
    let pref = match ACTIVE_FONT_PREF.load(Ordering::Relaxed) {
        1 => FontPreference::IbmPlexArabic,
        2 => FontPreference::PlusJakartaSans,
        3 => FontPreference::Outfit,
        4 => FontPreference::Manrope,
        5 => FontPreference::SpaceGrotesk,
        6 => FontPreference::Cairo,
        7 => FontPreference::JetBrainsMono,
        8 => FontPreference::System,
        _ => FontPreference::Inter,
    };
    let lang = if ACTIVE_LANG_CODE.load(Ordering::Relaxed) == 1 {
        Lang::Ar
    } else {
        Lang::En
    };
    pref.resolve(lang)
}

pub fn active_ui_font_semibold() -> Font {
    let base = active_ui_font();
    Font {
        weight: iced::font::Weight::Semibold,
        ..base
    }
}

pub fn active_mono_font() -> Font {
    Font::with_name("JetBrains Mono")
}

/// Load all bundled OFL static TTFs so Latin, Arabic, and Monospace glyphs render sharply
/// on every Linux distro and Windows installation.
pub fn load_system_fonts() -> LoadedFonts {
    #[allow(unused_mut)]
    let mut out = LoadedFonts {
        files: vec![
            FONT_INTER_REGULAR.to_vec(),
            FONT_INTER_SEMIBOLD.to_vec(),
            FONT_IBM_AR_REGULAR.to_vec(),
            FONT_IBM_AR_SEMIBOLD.to_vec(),
            FONT_JAKARTA_REGULAR.to_vec(),
            FONT_JAKARTA_SEMIBOLD.to_vec(),
            FONT_OUTFIT_REGULAR.to_vec(),
            FONT_OUTFIT_SEMIBOLD.to_vec(),
            FONT_MANROPE_REGULAR.to_vec(),
            FONT_MANROPE_SEMIBOLD.to_vec(),
            FONT_SPACE_REGULAR.to_vec(),
            FONT_SPACE_SEMIBOLD.to_vec(),
            FONT_CAIRO_REGULAR.to_vec(),
            FONT_CAIRO_SEMIBOLD.to_vec(),
            FONT_MONO_REGULAR.to_vec(),
            FONT_NOTO_AR_REGULAR.to_vec(),
        ],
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

pub fn relative_luma(c: Color) -> f32 {
    0.299 * c.r + 0.587 * c.g + 0.114 * c.b
}

pub fn contrasting_ink(c: Color) -> Color {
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
        rgb(112, 158, 255),
        rgb(52, 211, 153),
        rgb(176, 134, 252),
        rgb(248, 174, 68),
        rgb(244, 106, 142),
        rgb(56, 198, 230),
        rgb(134, 206, 98),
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
    pub pro_accent: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    // Per-theme structural personality tokens
    pub card_radius: f32,
    pub input_radius: f32,
    pub border_width: f32,
    pub card_elevation_contrast: f32,
    pub accent_glow: f32,
}

impl ThemeTokens {
    /// Smoothly morph every color and structural token between `from` and `to` (`t` in `0.0..=1.0`).
    pub fn lerp(from: Self, to: Self, t: f32) -> Self {
        let f = t.clamp(0.0, 1.0);
        if f <= 0.0 {
            return from;
        }
        if f >= 1.0 {
            return to;
        }
        let flerp = |a: f32, b: f32| a + (b - a) * f;
        Self {
            is_glassy: if f < 0.5 { from.is_glassy } else { to.is_glassy },
            is_light: if f < 0.5 { from.is_light } else { to.is_light },
            rail: color_lerp(from.rail, to.rail, f),
            list_bg: color_lerp(from.list_bg, to.list_bg, f),
            bg: color_lerp(from.bg, to.bg, f),
            surface: color_lerp(from.surface, to.surface, f),
            surface_elevated: color_lerp(from.surface_elevated, to.surface_elevated, f),
            surface_hover: color_lerp(from.surface_hover, to.surface_hover, f),
            hairline: color_lerp(from.hairline, to.hairline, f),
            border: color_lerp(from.border, to.border, f),
            text: color_lerp(from.text, to.text, f),
            text_muted: color_lerp(from.text_muted, to.text_muted, f),
            accent: color_lerp(from.accent, to.accent, f),
            accent_text: color_lerp(from.accent_text, to.accent_text, f),
            pro_accent: color_lerp(from.pro_accent, to.pro_accent, f),
            success: color_lerp(from.success, to.success, f),
            warning: color_lerp(from.warning, to.warning, f),
            danger: color_lerp(from.danger, to.danger, f),
            card_radius: flerp(from.card_radius, to.card_radius),
            input_radius: flerp(from.input_radius, to.input_radius),
            border_width: flerp(from.border_width, to.border_width),
            card_elevation_contrast: flerp(
                from.card_elevation_contrast,
                to.card_elevation_contrast,
            ),
            accent_glow: flerp(from.accent_glow, to.accent_glow),
        }
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

pub const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color { a, ..c }
}

/// Linearly interpolate between two colors in RGBA space.
pub fn color_lerp(a: Color, b: Color, t: f32) -> Color {
    let f = t.clamp(0.0, 1.0);
    if f <= 0.0 {
        return a;
    }
    if f >= 1.0 {
        return b;
    }
    Color {
        r: a.r + (b.r - a.r) * f,
        g: a.g + (b.g - a.g) * f,
        b: a.b + (b.b - a.b) * f,
        a: a.a + (b.a - a.a) * f,
    }
}

/// Smoothly shifts TOTP progress bar color: accent (>= 8s) -> warning (4..8s) -> danger (<= 4s).
pub fn totp_countdown_color(remaining_secs: f32, tokens: ThemeTokens) -> Color {
    if remaining_secs >= 8.0 {
        tokens.accent
    } else if remaining_secs >= 4.0 {
        let t = (8.0 - remaining_secs) / 4.0;
        color_lerp(tokens.accent, tokens.warning, t)
    } else {
        let t = (4.0 - remaining_secs.max(0.0)) / 4.0;
        color_lerp(tokens.warning, tokens.danger, t)
    }
}

fn frosted_background(base: Color, is_glassy: bool) -> Background {
    if is_glassy {
        let top = lighten(base, 0.06);
        let bottom = darken(base, 0.88);
        Background::Gradient(iced::Gradient::Linear(
            gradient::Linear::new(Radians(2.45))
                .add_stop(0.0, top)
                .add_stop(1.0, bottom),
        ))
    } else {
        Background::Color(base)
    }
}

pub fn workspace_bg_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(if tokens.is_glassy {
            frosted_background(tokens.bg, true)
        } else {
            Background::Color(tokens.bg)
        }),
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

pub fn topbar_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_glassy {
            with_alpha(tokens.rail, tokens.rail.a.clamp(0.72, 0.94))
        } else {
            tokens.bg
        })),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Full-height cohesive docked Inspector side panel (solid/frosted elevated surface, no void).
pub fn docked_inspector_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(
            if tokens.is_glassy {
                tokens.surface_elevated
            } else {
                tokens.surface
            },
            tokens.is_glassy,
        )),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Architectural command bar search container with crisp 1px border and clean rounded geometry.
pub fn pill_search_container_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_glassy {
            tokens.surface_elevated
        } else {
            tokens.surface
        })),
        border: Border {
            color: if tokens.is_glassy {
                tokens.border
            } else {
                tokens.hairline
            },
            width: tokens.border_width,
            radius: tokens.input_radius.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Borderless transparent text input meant to sit inside a pill search container.
pub fn borderless_input_style(
    tokens: ThemeTokens,
) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, _status| text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: tokens.text_muted,
        placeholder: tokens.text_muted,
        value: tokens.text,
        selection: with_alpha(tokens.accent, 0.30),
    }
}

/// Crisp segmented bar backing (for Unlock/New tabs, Grid/List toggle, and Settings 4-tab bar).
pub fn segmented_bar_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_glassy {
            tokens.surface
        } else {
            tokens.list_bg
        })),
        border: Border {
            color: if tokens.is_glassy {
                tokens.border
            } else {
                tokens.hairline
            },
            width: tokens.border_width,
            radius: tokens.input_radius.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Individual tab button inside a segmented bar.
pub fn segmented_tab_btn(tokens: ThemeTokens, active: bool) -> ButtonStyleFn {
    let inner_r = (tokens.input_radius - 3.0).max(2.0);
    Box::new(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border, txt_c) = if active {
            (
                Some(Background::Color(tokens.accent)),
                Color::TRANSPARENT,
                tokens.accent_text,
            )
        } else if hovered {
            (
                Some(Background::Color(tokens.surface_hover)),
                Color::TRANSPARENT,
                tokens.text,
            )
        } else {
            (None, Color::TRANSPARENT, tokens.text_muted)
        };
        button::Style {
            background: bg,
            text_color: txt_c,
            border: Border {
                color: border,
                width: 0.0,
                radius: inner_r.into(),
            },
            ..Default::default()
        }
    })
}

/// Refined neutral account/wallet card button honoring per-theme structural tokens
/// (`card_radius`, `border_width`, `card_elevation_contrast`, `accent_glow`).
pub fn account_card_btn(
    tokens: ThemeTokens,
    _cat_color: Color,
    selected: bool,
) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let base_bw = tokens.border_width;
        let elev = tokens.card_elevation_contrast;
        let (bg, border_color, border_w, shadow) = if selected {
            (
                if tokens.accent_glow <= 0.01 && !tokens.is_glassy {
                    tokens.surface_hover
                } else {
                    with_alpha(
                        color_lerp(
                            tokens.surface_elevated,
                            tokens.accent,
                            if tokens.is_light { 0.04 } else { 0.06 },
                        ),
                        tokens.surface_elevated.a.max(0.90),
                    )
                },
                if tokens.accent_glow <= 0.01 {
                    tokens.accent
                } else if tokens.accent_glow > 0.25 {
                    with_alpha(tokens.accent, 0.88)
                } else if tokens.is_light {
                    with_alpha(tokens.accent, 0.72)
                } else {
                    with_alpha(tokens.accent, 0.68)
                },
                (base_bw + 0.5).min(2.0),
                if tokens.accent_glow > 0.01 {
                    Shadow {
                        color: with_alpha(tokens.accent, tokens.accent_glow),
                        offset: Vector::new(0.0, 3.0),
                        blur_radius: 14.0,
                    }
                } else {
                    Shadow::default()
                },
            )
        } else if hovered {
            (
                if tokens.is_glassy {
                    tokens.surface_elevated
                } else {
                    tokens.surface_hover
                },
                tokens.border,
                base_bw,
                Shadow {
                    color: with_alpha(
                        if tokens.is_light { rgb(15, 23, 42) } else { Color::BLACK },
                        (elev * if tokens.is_light { 0.55 } else { 1.10 }).clamp(0.02, 0.36),
                    ),
                    offset: Vector::new(0.0, 4.0),
                    blur_radius: 12.0,
                },
            )
        } else {
            (
                tokens.surface,
                if tokens.is_glassy {
                    with_alpha(tokens.border, 0.78)
                } else {
                    tokens.hairline
                },
                base_bw,
                Shadow {
                    color: with_alpha(
                        if tokens.is_light { rgb(15, 23, 42) } else { Color::BLACK },
                        (elev * if tokens.is_light { 0.25 } else { 0.65 }).clamp(0.0, 0.24),
                    ),
                    offset: Vector::new(0.0, 1.5),
                    blur_radius: 7.0,
                },
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.text,
            border: Border {
                color: border_color,
                width: border_w,
                radius: tokens.card_radius.into(),
            },
            shadow,
            snap: false,
        }
    })
}

/// Sidebar category button with subtle tinted active background in the category's custom color.
pub fn sidebar_category_btn(
    tokens: ThemeTokens,
    cat_color: Color,
    active: bool,
) -> ButtonStyleFn {
    let ink_c = category_ink_color(cat_color, tokens);
    Box::new(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border, txt_c) = if active {
            (
                Some(Background::Color(with_alpha(
                    cat_color,
                    if tokens.is_light { 0.15 } else { 0.18 },
                ))),
                with_alpha(ink_c, 0.50),
                tokens.text,
            )
        } else if hovered {
            (
                Some(Background::Color(with_alpha(tokens.text, 0.07))),
                Color::TRANSPARENT,
                tokens.text,
            )
        } else {
            (None, Color::TRANSPARENT, tokens.text_muted)
        };
        button::Style {
            background: bg,
            text_color: txt_c,
            border: Border {
                color: border,
                width: 1.0,
                radius: radius::MD.into(),
            },
            ..Default::default()
        }
    })
}

/// Elevated frosted popover card for Import drawer & inline Category editor.
pub fn popover_card_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(
            with_alpha(tokens.surface_elevated, tokens.surface_elevated.a.max(0.90)),
            tokens.is_glassy,
        )),
        border: Border {
            color: tokens.border,
            width: tokens.border_width,
            radius: tokens.card_radius.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, if tokens.is_light { 0.12 } else { 0.36 }),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 20.0,
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Elevated hero sheet for Unlock / Create Vault screens and modal popovers.
pub fn hero_card_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    let hero_r = if tokens.card_radius <= 3.0 {
        tokens.card_radius
    } else {
        (tokens.card_radius + 4.0).min(20.0)
    };
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface_elevated, tokens.is_glassy)),
        border: Border {
            color: tokens.border,
            width: tokens.border_width,
            radius: hero_r.into(),
        },
        shadow: if tokens.is_light {
            Shadow {
                color: with_alpha(rgb(15, 23, 42), 0.10),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 30.0,
            }
        } else {
            Shadow {
                color: with_alpha(
                    if tokens.accent_glow > 0.25 {
                        tokens.accent
                    } else {
                        Color::BLACK
                    },
                    if tokens.accent_glow > 0.25 {
                        tokens.accent_glow * 0.65
                    } else if tokens.is_glassy {
                        0.34
                    } else {
                        0.44
                    },
                ),
                offset: Vector::new(0.0, 12.0),
                blur_radius: 32.0,
            }
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Dimmed backdrop for centered modals (e.g. Keyboard Shortcuts popover).
pub fn modal_backdrop_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_light {
            rgba(15, 23, 42, 0.28)
        } else {
            rgba(0, 0, 0, 0.56)
        })),
        ..Default::default()
    }
}

/// Sleek hairline / frosted card for grouped Detail, Editor, Audit, Backups & Settings sections.
pub fn glass_card_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface, tokens.is_glassy)),
        border: Border {
            color: if tokens.is_glassy || tokens.accent_glow > 0.25 {
                tokens.border
            } else {
                tokens.hairline
            },
            width: tokens.border_width,
            radius: tokens.card_radius.into(),
        },
        shadow: if tokens.is_glassy {
            Shadow {
                color: with_alpha(Color::BLACK, 0.20),
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            }
        } else if tokens.is_light {
            Shadow {
                color: with_alpha(rgb(15, 23, 42), 0.05),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            }
        } else {
            Shadow {
                color: with_alpha(
                    Color::BLACK,
                    (tokens.card_elevation_contrast * 0.80).clamp(0.0, 0.28),
                ),
                offset: Vector::new(0.0, 2.0),
                blur_radius: 7.0,
            }
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Subtle tinted banner for inline errors, attempt warnings, and announcements.
pub fn banner_style(tokens: ThemeTokens, color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            color,
            if tokens.is_light { 0.09 } else { 0.13 },
        ))),
        border: Border {
            color: with_alpha(color, 0.38),
            width: 1.0,
            radius: radius::MD.into(),
        },
        text_color: Some(color),
        ..Default::default()
    }
}

/// Floating toast pill with depth shadow and smooth entrance opacity.
pub fn floating_toast_style(
    tokens: ThemeTokens,
    is_error: bool,
    enter_progress: f32,
) -> impl Fn(&Theme) -> container::Style {
    let accent = if is_error {
        tokens.danger
    } else {
        tokens.success
    };
    let alpha_scale = enter_progress.clamp(0.15, 1.0);
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens.surface_elevated,
            (tokens.surface_elevated.a.max(0.86) * alpha_scale).clamp(0.2, 0.99),
        ))),
        border: Border {
            color: with_alpha(accent, 0.65 * alpha_scale),
            width: 1.0,
            radius: radius::LG.into(),
        },
        shadow: Shadow {
            color: with_alpha(
                Color::BLACK,
                (if tokens.is_light { 0.14 } else { 0.38 }) * alpha_scale,
            ),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Keyboard shortcut keycap badge (`Ctrl+K`, `Ctrl+L`).
pub fn kbd_badge_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_light {
            with_alpha(tokens.text, 0.06)
        } else {
            with_alpha(Color::WHITE, 0.06)
        })),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: radius::SM.into(),
        },
        text_color: Some(tokens.text_muted),
        ..Default::default()
    }
}

/// Architectural 48px rounded-square icon tile for empty states & brand emblem.
pub fn empty_state_badge_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    let tile_border = color_lerp(tokens.hairline, tokens.border, 0.30);
    move |_| container::Style {
        background: Some(Background::Color(tokens.surface_hover)),
        border: Border {
            color: tile_border,
            width: 1.0,
            radius: radius::LG.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Recessed bordered panel framing centered empty states cleanly on the canvas.
pub fn empty_state_panel_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface, tokens.is_glassy)),
        border: Border {
            color: if tokens.is_glassy {
                tokens.border
            } else {
                tokens.hairline
            },
            width: tokens.border_width,
            radius: tokens.card_radius.into(),
        },
        shadow: Shadow::default(),
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Subtle field container inside Detail cards.
pub fn detail_row_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(if tokens.is_light {
            with_alpha(
                if tokens.is_glassy {
                    Color::WHITE
                } else {
                    tokens.bg
                },
                if tokens.is_glassy { 0.42 } else { 0.72 },
            )
        } else {
            with_alpha(Color::WHITE, if tokens.is_glassy { 0.065 } else { 0.03 })
        })),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: radius::MD.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Floating bottom bulk-action bar with elevated frosted depth and smooth spring alpha.
pub fn floating_bulk_bar_style(
    tokens: ThemeTokens,
    progress: f32,
) -> impl Fn(&Theme) -> container::Style {
    let a = progress.clamp(0.05, 1.0);
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens.surface_elevated,
            (tokens.surface_elevated.a.max(0.92) * a).clamp(0.1, 0.98),
        ))),
        border: Border {
            color: with_alpha(tokens.accent, 0.55 * a),
            width: 1.2,
            radius: radius::XL.into(),
        },
        shadow: Shadow {
            color: with_alpha(Color::BLACK, (if tokens.is_light { 0.16 } else { 0.45 }) * a),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

/// Crisp green-tinted feedback button while an item shows "Copied ✓".
pub fn copied_btn(tokens: ThemeTokens) -> ButtonStyleFn {
    Box::new(move |_, _status| button::Style {
        background: Some(Background::Color(with_alpha(tokens.success, 0.16))),
        text_color: tokens.success,
        border: Border {
            color: with_alpha(tokens.success, 0.45),
            width: 1.0,
            radius: radius::MD.into(),
        },
        ..Default::default()
    })
}

/// Interactive mini-preview theme card button for the 12-theme gallery.
pub fn theme_card_btn(
    preview: ThemeTokens,
    active_tokens: ThemeTokens,
    selected: bool,
) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let border_color = if selected {
            active_tokens.accent
        } else if hovered {
            active_tokens.border
        } else {
            active_tokens.hairline
        };
        button::Style {
            background: Some(Background::Color(if preview.is_glassy {
                with_alpha(preview.bg, 0.75)
            } else {
                preview.bg
            })),
            text_color: preview.text,
            border: Border {
                color: border_color,
                width: if selected {
                    (preview.border_width + 0.8).min(2.2)
                } else {
                    preview.border_width
                },
                radius: preview.card_radius.min(13.0).into(),
            },
            shadow: if selected {
                Shadow {
                    color: with_alpha(active_tokens.accent, 0.25),
                    offset: Vector::new(0.0, 2.0),
                    blur_radius: 10.0,
                }
            } else {
                Shadow::default()
            },
            snap: false,
        }
    })
}

/// Interactive font preview card button.
pub fn font_card_btn(tokens: ThemeTokens, selected: bool) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if selected {
                with_alpha(tokens.accent, if tokens.is_light { 0.10 } else { 0.14 })
            } else if hovered {
                tokens.surface_hover
            } else {
                tokens.surface
            })),
            text_color: tokens.text,
            border: Border {
                color: if selected {
                    tokens.accent
                } else if hovered {
                    tokens.border
                } else {
                    tokens.hairline
                },
                width: if selected {
                    (tokens.border_width + 0.5).min(2.0)
                } else {
                    tokens.border_width
                },
                radius: tokens.card_radius.min(12.0).into(),
            },
            ..Default::default()
        }
    })
}

pub fn subtle_tile_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(frosted_background(tokens.surface, tokens.is_glassy)),
        border: Border {
            color: tokens.hairline,
            width: 1.0,
            radius: 10.0.into(),
        },
        text_color: Some(tokens.text),
        ..Default::default()
    }
}

pub fn tooltip_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens.surface_elevated,
            tokens.surface_elevated.a.max(0.94),
        ))),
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
            with_alpha(tokens.accent, 0.72)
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
            color: with_alpha(color, 0.38),
            width: 1.0,
            radius: 11.0.into(),
        },
        text_color: Some(color),
        ..Default::default()
    }
}

/// Hero avatar with subtle ambient outer glow tint for Detail headers.
pub fn hero_avatar_style(color: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(color, 0.20))),
        border: Border {
            color: with_alpha(color, 0.45),
            width: 1.25,
            radius: 15.0.into(),
        },
        shadow: Shadow {
            color: with_alpha(color, 0.26),
            offset: Vector::new(0.0, 4.0),
            blur_radius: 16.0,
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
            radius: 999.0.into(),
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

/// Low-contrast neutral pill (`surface_elevated` fill, subtle neutral 1px border, muted text).
/// Category color lives purely on the small 6px indicator dot inside.
pub fn neutral_pill_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(with_alpha(
            tokens.surface_elevated,
            if tokens.is_light { 0.85 } else { 0.72 },
        ))),
        border: Border {
            color: if tokens.is_glassy {
                with_alpha(tokens.border, 0.75)
            } else {
                tokens.hairline
            },
            width: 1.0,
            radius: 999.0.into(),
        },
        text_color: Some(tokens.text_muted),
        ..Default::default()
    }
}

pub fn pill_btn_adaptive(raw: Color, tokens: ThemeTokens) -> ButtonStyleFn {
    let ink = category_ink_color(raw, tokens);
    Box::new(move |_, status| {
        let bg_alpha = match status {
            button::Status::Hovered => if tokens.is_light { 0.24 } else { 0.28 },
            button::Status::Pressed => if tokens.is_light { 0.30 } else { 0.34 },
            _ => if tokens.is_light { 0.15 } else { 0.18 },
        };
        button::Style {
            background: Some(Background::Color(with_alpha(raw, bg_alpha))),
            text_color: ink,
            border: Border {
                color: with_alpha(ink, 0.48),
                width: 1.0,
                radius: 999.0.into(),
            },
            ..Default::default()
        }
    })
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
                radius: tokens.input_radius.into(),
            },
            ..Default::default()
        }
    })
}

pub fn secondary_btn(tokens: ThemeTokens) -> ButtonStyleFn {
    let active_border = color_lerp(tokens.hairline, tokens.border, 0.65);
    let hover_border = if tokens.accent_glow <= 0.01 {
        tokens.accent
    } else {
        tokens.border
    };
    Box::new(move |_, status| {
        let (bg, border_color) = match status {
            button::Status::Hovered => (tokens.surface_hover, hover_border),
            button::Status::Pressed => (tokens.surface_elevated, tokens.accent),
            button::Status::Disabled => (with_alpha(tokens.surface, 0.5), tokens.hairline),
            button::Status::Active => (tokens.surface, active_border),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: tokens.text,
            border: Border {
                color: border_color,
                width: tokens.border_width,
                radius: tokens.input_radius.into(),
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
                radius: radius::SM.into(),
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
                radius: radius::SM.into(),
            },
            ..Default::default()
        }
    })
}

pub fn nav_rail_btn(tokens: ThemeTokens, active: bool) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let bg = if active {
            Some(Background::Color(with_alpha(
                tokens.accent,
                if tokens.is_light { 0.12 } else { 0.14 },
            )))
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
                color: if active {
                    with_alpha(tokens.accent, 0.24)
                } else {
                    Color::TRANSPARENT
                },
                width: 1.0,
                radius: radius::MD.into(),
            },
            ..Default::default()
        }
    })
}

pub fn flat_row_btn(tokens: ThemeTokens, selected: bool) -> ButtonStyleFn {
    Box::new(move |_, status| {
        let (bg, border_color) = if selected {
            (
                Some(Background::Color(with_alpha(
                    tokens.accent,
                    if tokens.is_light { 0.12 } else { 0.15 },
                ))),
                with_alpha(tokens.accent, 0.34),
            )
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => (
                    Some(Background::Color(tokens.surface_hover)),
                    tokens.hairline,
                ),
                _ => (None, Color::TRANSPARENT),
            }
        };
        button::Style {
            background: bg,
            text_color: tokens.text,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: radius::MD.into(),
            },
            ..Default::default()
        }
    })
}

pub fn input_style(tokens: ThemeTokens) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let (border_color, border_width) = match status {
            text_input::Status::Focused { .. } => {
                (tokens.accent, (tokens.border_width + 0.5).min(2.0))
            }
            text_input::Status::Hovered => (tokens.border, tokens.border_width),
            _ => (tokens.hairline, tokens.border_width),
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
                width: border_width,
                radius: tokens.input_radius.into(),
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
        let (border_color, border_width) = match status {
            text_editor::Status::Focused { .. } => {
                (tokens.accent, (tokens.border_width + 0.5).min(2.0))
            }
            text_editor::Status::Hovered => (tokens.border, tokens.border_width),
            _ => (tokens.hairline, tokens.border_width),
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
                width: border_width,
                radius: tokens.input_radius.into(),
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
                width: tokens.border_width,
                radius: tokens.input_radius.into(),
            },
        }
    }
}

pub fn menu_style(tokens: ThemeTokens) -> impl Fn(&Theme) -> menu::Style {
    move |_| menu::Style {
        background: Background::Color(with_alpha(
            tokens.surface_elevated,
            tokens.surface_elevated.a.max(0.95),
        )),
        border: Border {
            color: tokens.border,
            width: tokens.border_width,
            radius: tokens.card_radius.into(),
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
    fn twelve_crafted_themes_glass_layering_and_font_library() {
        assert_eq!(AppTheme::ALL.len(), 12);
        let default_custom = CustomColors::default();
        assert!((default_custom.glass_opacity - 0.42).abs() < 0.001);

        for theme in AppTheme::ALL {
            assert!(!theme.display_name().is_empty());
            let solid = theme.solid_tokens();
            assert!((solid.bg.a - 1.0).abs() < 0.001);
            let resolved = theme.tokens(&default_custom);
            if theme.is_glassy() {
                // Root canvas stays genuinely translucent while cards/sidebar/inspector have
                // strong frosted backing (`0.72..=0.96`) so text stays 100% readable!
                assert!(resolved.bg.a < 0.55);
                assert!(resolved.rail.a >= 0.72 && resolved.rail.a <= 0.94);
                assert!(resolved.surface.a >= 0.72 && resolved.surface.a <= 0.94);
                assert!(resolved.surface_elevated.a >= 0.78 && resolved.surface_elevated.a <= 0.96);
            }
        }

        // Glass mode works on ANY theme and respects 15%–95% range
        let glass_tokyo = AppTheme::TokyoNight.tokens(&CustomColors {
            glass_mode: true,
            glass_opacity: 0.10,
            ..Default::default()
        });
        assert!(glass_tokyo.is_glassy);
        assert!((glass_tokyo.bg.a - GLASS_OPACITY_MIN).abs() < 0.001);

        // Light themes darken avatar ink for contrast
        let light = AppTheme::AlabasterLight.tokens(&default_custom);
        let dark = AppTheme::Obsidian.tokens(&default_custom);
        assert!(light.is_light);
        assert!(!dark.is_light);
        assert!(
            relative_luma(avatar_color_for_tokens("GitHub", light))
                < relative_luma(avatar_color_for_tokens("GitHub", dark))
        );

        // Flagship default theme is Noir Studio with matte #09090B canvas & crisp #FFFFFF CTAs
        let noir = AppTheme::default();
        assert_eq!(noir.display_name(), "Noir Studio");
        let noir_tokens = noir.solid_tokens();
        assert_eq!(noir_tokens.bg, rgb(9, 9, 11));
        assert_eq!(noir_tokens.surface, rgb(17, 17, 19));
        assert_eq!(noir_tokens.accent, rgb(255, 255, 255));
        assert_eq!(noir_tokens.accent_text, rgb(9, 9, 11));
        assert_eq!(
            serde_json::from_str::<AppTheme>("\"noir_studio\"").unwrap(),
            AppTheme::Obsidian
        );

        // Legacy serde aliases deserialize seamlessly
        assert_eq!(
            serde_json::from_str::<AppTheme>("\"dark\"").unwrap(),
            AppTheme::Obsidian
        );
        assert_eq!(
            serde_json::from_str::<AppTheme>("\"light\"").unwrap(),
            AppTheme::AlabasterLight
        );
        assert_eq!(
            serde_json::from_str::<AppTheme>("\"glassy\"").unwrap(),
            AppTheme::FrostedGlass
        );
        assert_eq!(
            serde_json::from_str::<AppTheme>("\"dracula\"").unwrap(),
            AppTheme::CyberpunkNeon
        );

        // Distinct structural personalities per theme
        let mono = AppTheme::Monochrome.solid_tokens();
        let cyber = AppTheme::CyberpunkNeon.solid_tokens();
        let rose = AppTheme::RosePine.solid_tokens();
        assert!((mono.card_radius - 2.0).abs() < 0.01);
        assert!((mono.border_width - 1.5).abs() < 0.01);
        assert!((cyber.card_radius - 6.0).abs() < 0.01);
        assert!(cyber.accent_glow > 0.30);
        assert!(rose.card_radius > cyber.card_radius);

        // ThemeTokens::lerp interpolates both colors and structural radii
        let morph = ThemeTokens::lerp(mono, rose, 0.5);
        assert!((morph.card_radius - (mono.card_radius + rose.card_radius) * 0.5).abs() < 0.01);

        // Curated OFL font library bundles all 16 static TTFs and pairs Inter with IBM Plex Arabic
        let fonts = load_system_fonts();
        assert_eq!(fonts.files.len(), 16);
        assert_eq!(FontPreference::ALL.len(), 9);
        assert_eq!(
            FontPreference::Inter.resolve(Lang::En),
            Font::with_name("Inter")
        );
        assert_eq!(
            FontPreference::Inter.resolve(Lang::Ar),
            Font::with_name("IBM Plex Sans Arabic")
        );
        assert_eq!(
            FontPreference::Cairo.resolve(Lang::Ar),
            Font::with_name("Cairo")
        );
        assert_eq!(FontPreference::System.resolve(Lang::En), Font::DEFAULT);

        // ThemeTokens::lerp interpolates cleanly between themes
        let mid = ThemeTokens::lerp(dark, light, 0.5);
        assert!((mid.bg.r - (dark.bg.r + light.bg.r) * 0.5).abs() < 0.01);
        assert_eq!(ThemeTokens::lerp(dark, light, 0.0).bg, dark.bg);
        assert_eq!(ThemeTokens::lerp(dark, light, 1.0).bg, light.bg);
    }

    #[test]
    fn totp_countdown_color_transitions_smoothly_across_thresholds() {
        let dark = AppTheme::Obsidian.tokens(&CustomColors::default());
        assert_eq!(totp_countdown_color(20.0, dark), dark.accent);
        assert_eq!(totp_countdown_color(8.0, dark), dark.accent);
        assert_eq!(totp_countdown_color(4.0, dark), dark.warning);
        assert_eq!(totp_countdown_color(0.0, dark), dark.danger);

        let mid_warn = totp_countdown_color(6.0, dark);
        assert!((mid_warn.r - (dark.accent.r + dark.warning.r) * 0.5).abs() < 0.01);
        let mid_danger = totp_countdown_color(2.0, dark);
        assert!((mid_danger.r - (dark.warning.r + dark.danger.r) * 0.5).abs() < 0.01);
    }

    #[test]
    fn category_adaptive_contrast_handles_bright_and_dark_custom_colors() {
        let dark = AppTheme::Obsidian.tokens(&CustomColors::default());
        let light = AppTheme::AlabasterLight.tokens(&CustomColors::default());

        assert_eq!(CATEGORY_COLOR_SWATCHES.len(), 16);

        // Bright colors (white, yellow, cyan) darken cleanly on light themes for readability
        for hex in ["#FFFFFF", "#FFFF00", "#00FFFF", "#EAB308"] {
            let raw = parse_hex_color(hex).unwrap();
            let ink_light = category_ink_color(raw, light);
            assert!(
                relative_luma(ink_light) < 0.55,
                "expected darkened ink on light theme for {hex}, got luma {}",
                relative_luma(ink_light)
            );
        }

        // Dark colors (black, deep navy) lift cleanly on dark themes for readability
        for hex in ["#000000", "#0A0F2C", "#111111"] {
            let raw = parse_hex_color(hex).unwrap();
            let ink_dark = category_ink_color(raw, dark);
            assert!(
                relative_luma(ink_dark) >= 0.35,
                "expected lifted ink on dark theme for {hex}, got luma {}",
                relative_luma(ink_dark)
            );
        }

        // Live preview overrides saved color case-insensitively
        let preview_c = resolved_category_color_with_preview(
            "Chess",
            Some("#10B981"),
            Some(("chess", "#D946EF")),
            dark.accent,
        );
        assert_eq!(preview_c, parse_hex_color("#D946EF").unwrap());
    }
}
