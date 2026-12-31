use iced::widget::{
    button, column, container, progress_bar, row, scrollable, slider, space, Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding};
use masterpasswd_core::license::{ActiveDeviceSlot, LicensePlan, LicenseStatus};
use masterpasswd_core::passgen::evaluate_strength;
use masterpasswd_core::updater::UpdateInfo;

use crate::color_picker::{
    color_to_hex, hsv_to_rgb, hue_bar, sv_picker, ColorStudioTarget, GRADIENT_PRESETS,
};
use crate::i18n::{input, t, tr, txt, txt_block, Key, Lang};
use crate::icons::{icon, Icon};
use crate::theme::{
    active_mono_font, active_ui_font_semibold, banner_style, detail_row_style, font_card_btn,
    ghost_btn, ghost_danger_btn, glass_card_style, input_style, parse_hex_color, primary_btn,
    progress_style, secondary_btn, segmented_bar_style, segmented_tab_btn, sz, theme_card_btn,
    with_alpha, AppTheme, CustomColors, FontPreference, ThemeTokens, UiDensity, GLASS_OPACITY_MAX,
    GLASS_OPACITY_MIN,
};
use crate::views::logins::{password_generator_panel, strength_tier_label, strength_visual};
use crate::views::{
    badge, copy_btn_ghost, copy_btn_secondary, format_timestamp_pretty, full_width_sheet, hairline,
};
use crate::widgets::animated_toggle;
use crate::{
    mask_license_key, Message, PasswordField, PasswordGenConfig, PasswordVisibility,
    PendingConfirm, SettingsTab,
};

const HYPRLAND_BLUR_RULE: &str =
    "windowrulev2 = opacity 0.96, class:^(norythmpasswd)$\nlayerrule = blur, norythmpasswd";

pub struct LicenseSlotsFullView<'a> {
    pub active_devices: &'a [ActiveDeviceSlot],
    pub max_devices: u32,
    pub swaps_remaining: u32,
    pub cooldown_days: u32,
}

pub struct LicenseViewData<'a> {
    pub status: &'a LicenseStatus,
    pub input: &'a str,
    pub active_key_ref: Option<&'a str>,
    pub active_key_revealed: bool,
    pub busy: bool,
    pub error: Option<&'a str>,
    pub device_name: &'a str,
    pub slots_full: Option<LicenseSlotsFullView<'a>>,
    pub pending_confirm: Option<&'a PendingConfirm>,
}

pub struct UpdatesViewData<'a> {
    pub current_version: &'a str,
    pub auto_check: bool,
    pub checking: bool,
    pub installing: bool,
    pub checked_once: bool,
    pub no_releases: bool,
    pub available: Option<&'a UpdateInfo>,
    pub installed_version: Option<&'a str>,
    pub error: Option<&'a str>,
}

const AUTO_LOCK_PRESETS: [(u64, &str, &str); 6] = [
    (60, "1m", "1 د"),
    (300, "5m", "5 د"),
    (900, "15m", "15 د"),
    (1800, "30m", "30 د"),
    (3600, "60m", "60 د"),
    (0, "Never", "أبداً"),
];

pub struct ColorStudioViewData {
    pub target: ColorStudioTarget,
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
    pub sw_glass_mode: f32,
    pub sw_auto_harmonize: f32,
    pub sw_gradient_accent: f32,
    pub sw_auto_updates: f32,
    pub auto_fetch_logos: bool,
    pub sw_auto_fetch_logos: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn settings_view<'a>(
    active_tab: SettingsTab,
    lang: Lang,
    current_theme: AppTheme,
    custom_colors: &'a CustomColors,
    font_pref: FontPreference,
    ui_density: UiDensity,
    studio: ColorStudioViewData,
    auto_lock_secs: u64,
    license: LicenseViewData<'a>,
    pw_current: &'a str,
    pw_new: &'a str,
    pw_confirm: &'a str,
    pw_vis: &'a PasswordVisibility,
    pw_change_busy: bool,
    pw_change_error: Option<&'a str>,
    passgen: &'a PasswordGenConfig,
    strength_fill: f32,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    is_wide: bool,
    updates: UpdatesViewData<'a>,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let tabs: [(SettingsTab, Icon, Key); 4] = [
        (SettingsTab::Appearance, Icon::Sliders, Key::TabAppearance),
        (SettingsTab::Security, Icon::Shield, Key::TabSecurity),
        (SettingsTab::ProLicense, Icon::ShieldCheck, Key::TabLicense),
        (SettingsTab::Updates, Icon::Refresh, Key::SettingsUpdatesTab),
    ];

    let mut seg_row = row![].spacing(4).align_y(Alignment::Center);
    for (tab, ic, key) in tabs {
        let selected = active_tab == tab;
        let ic_c = if selected {
            tokens.accent_text
        } else {
            tokens.text_muted
        };
        seg_row = seg_row.push(
            button(
                container(
                    row![icon(ic, 14.0, ic_c), t(lang, key).size(sz(12.5))]
                        .spacing(7)
                        .align_y(Alignment::Center),
                )
                .width(Length::Fill)
                .center_x(Length::Fill),
            )
            .on_press(Message::SelectSettingsTab(tab))
            .width(Length::Fill)
            .padding(Padding::from([9, 14]))
            .style(segmented_tab_btn(tokens, selected)),
        );
    }

    let segmented_bar = container(seg_row)
        .padding(Padding::from([4, 4]))
        .width(Length::Fill)
        .max_width(720.0)
        .style(segmented_bar_style(tokens));

    let active_body: Element<'a, Message> = match active_tab {
        SettingsTab::Appearance => appearance_card(
            lang,
            current_theme,
            custom_colors,
            font_pref,
            ui_density,
            &studio,
            active_copied_id,
            is_wide,
            tokens,
        ),
        SettingsTab::Security => container(security_card(
            lang,
            auto_lock_secs,
            studio.auto_fetch_logos,
            studio.sw_auto_fetch_logos,
            pw_current,
            pw_new,
            pw_confirm,
            pw_vis,
            pw_change_busy,
            pw_change_error,
            passgen,
            strength_fill,
            active_copied_id,
            tokens,
        ))
        .max_width(780.0)
        .width(Length::Fill)
        .into(),
        SettingsTab::ProLicense => container(license_card(lang, license, active_copied_id, tokens))
            .max_width(780.0)
            .width(Length::Fill)
            .into(),
        SettingsTab::Updates => {
            container(updates_card(lang, updates, studio.sw_auto_updates, tokens))
                .max_width(780.0)
                .width(Length::Fill)
                .into()
        }
    };

    let content = column![segmented_bar, active_body]
        .spacing(18)
        .width(Length::Fill);

    scrollable(full_width_sheet(content, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn appearance_card<'a>(
    lang: Lang,
    current_theme: AppTheme,
    custom: &'a CustomColors,
    font_pref: FontPreference,
    ui_density: UiDensity,
    studio: &ColorStudioViewData,
    active_copied_id: Option<&'a str>,
    is_wide: bool,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();

    // 1. Language + UI Density row
    let lang_row = row![
        icon(Icon::Globe, 15.0, tokens.text_muted),
        t(lang, Key::Language).size(sz(14.0)),
        space::horizontal(),
        button(txt("EN").size(sz(12.0)))
            .on_press(Message::SetLang(Lang::En))
            .padding(Padding::from([6, 13]))
            .style(if lang == Lang::En {
                primary_btn(tokens)
            } else {
                secondary_btn(tokens)
            }),
        button(txt("عربي").size(sz(12.0)))
            .on_press(Message::SetLang(Lang::Ar))
            .padding(Padding::from([6, 13]))
            .style(if lang == Lang::Ar {
                primary_btn(tokens)
            } else {
                secondary_btn(tokens)
            }),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let mut density_btns = row![].spacing(6);
    for (dens, key) in [
        (UiDensity::Compact, Key::DensityCompact),
        (UiDensity::Normal, Key::DensityNormal),
        (UiDensity::Large, Key::DensityLarge),
    ] {
        density_btns = density_btns.push(
            button(t(lang, key).size(sz(12.0)))
                .on_press(Message::SetUiDensity(dens))
                .padding(Padding::from([6, 12]))
                .style(if ui_density == dens {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        );
    }
    let density_row = row![
        t(lang, Key::UiDensityLabel).size(sz(14.0)),
        space::horizontal(),
        density_btns,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // 2. 4 Curated Studio Themes (4 across on wide / 2x2 on narrow)
    let theme_cols = if is_wide { 4 } else { 2 };
    let mut theme_grid = column![].spacing(8);
    for chunk in AppTheme::ALL.chunks(theme_cols) {
        let mut r = row![].spacing(8).width(Length::Fill);
        for &theme in chunk {
            let selected = theme == current_theme;
            let preview = theme.solid_tokens();

            // Miniature visual preview showing rail, surface card, accent dot, and text bar
            let mini_preview = container(
                row![
                    container(Space::new())
                        .width(Length::Fixed(10.0))
                        .height(Length::Fixed(28.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(preview.rail)),
                            border: Border {
                                color: preview.hairline,
                                width: 0.5,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        }),
                    container(
                        column![
                            row![
                                container(Space::new())
                                    .width(Length::Fixed(18.0))
                                    .height(Length::Fixed(4.0))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(preview.text)),
                                        border: Border {
                                            color: Color::TRANSPARENT,
                                            width: 0.0,
                                            radius: 999.0.into(),
                                        },
                                        ..Default::default()
                                    }),
                                space::horizontal(),
                                container(Space::new())
                                    .width(Length::Fixed(8.0))
                                    .height(Length::Fixed(8.0))
                                    .style(move |_| container::Style {
                                        background: Some(Background::Color(preview.accent)),
                                        border: Border {
                                            color: Color::TRANSPARENT,
                                            width: 0.0,
                                            radius: 999.0.into(),
                                        },
                                        ..Default::default()
                                    }),
                            ]
                            .align_y(Alignment::Center),
                            container(Space::new())
                                .width(Length::Fixed(28.0))
                                .height(Length::Fixed(3.0))
                                .style(move |_| container::Style {
                                    background: Some(Background::Color(with_alpha(
                                        preview.text_muted,
                                        0.75,
                                    ))),
                                    border: Border {
                                        color: Color::TRANSPARENT,
                                        width: 0.0,
                                        radius: 999.0.into(),
                                    },
                                    ..Default::default()
                                }),
                        ]
                        .spacing(5),
                    )
                    .padding(Padding::from([5, 6]))
                    .width(Length::Fill)
                    .height(Length::Fixed(28.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(preview.surface)),
                        border: Border {
                            color: if preview.accent_glow > 0.25 {
                                preview.border
                            } else {
                                preview.hairline
                            },
                            width: (preview.border_width * 0.75).max(0.75),
                            radius: (preview.card_radius * 0.45).clamp(1.0, 7.0).into(),
                        },
                        ..Default::default()
                    }),
                ]
                .spacing(4),
            )
            .width(Length::Fill);

            let mut name_row = row![txt(theme.display_name())
                .size(sz(11.5))
                .font(bold)
                .color(preview.text)]
                .spacing(4)
                .align_y(Alignment::Center);
            if selected {
                name_row = name_row
                    .push(space::horizontal())
                    .push(icon(Icon::Check, 12.0, preview.accent));
            }

            r = r.push(
                button(column![mini_preview, name_row].spacing(6))
                    .on_press(Message::SetTheme(theme))
                    .width(Length::Fill)
                    .padding(Padding::from([8, 9]))
                    .style(theme_card_btn(preview, tokens, selected)),
            );
        }
        theme_grid = theme_grid.push(r);
    }

    let glass_active = current_theme.is_glassy() || custom.glass_mode;
    let mut theme_section = column![
        row![
            t(lang, Key::Theme).size(sz(14.0)).font(bold),
            space::horizontal(),
            badge(current_theme.display_name(), tokens.accent),
        ]
        .align_y(Alignment::Center),
        theme_grid,
    ]
    .spacing(10);

    // ONE unified Window Glass & Blur toggle + Opacity slider + 1-line status note
    let mut glass_col = column![animated_toggle(
        tr(lang, Key::WindowGlassAndBlur),
        glass_active,
        if current_theme.is_glassy() {
            1.0
        } else {
            studio.sw_glass_mode
        },
        Message::ToggleGlassMode(!glass_active),
        lang,
        tokens,
    )]
    .spacing(8);

    if glass_active {
        let clamped = custom
            .glass_opacity
            .clamp(GLASS_OPACITY_MIN, GLASS_OPACITY_MAX);
        let opacity_pct = (clamped * 100.0).round() as u32;
        glass_col = glass_col
            .push(
                column![
                    row![
                        t(lang, Key::GlassOpacity)
                            .size(sz(12.0))
                            .color(tokens.text_muted),
                        space::horizontal(),
                        badge(format!("{opacity_pct}%"), tokens.accent),
                    ]
                    .align_y(Alignment::Center),
                    slider(
                        GLASS_OPACITY_MIN..=GLASS_OPACITY_MAX,
                        clamped,
                        Message::GlassOpacityChanged,
                    )
                    .on_release(Message::FlushConfigSave)
                    .step(0.01_f32),
                ]
                .spacing(6),
            )
            .push(
                t(lang, Key::GlassStatusNote)
                    .size(sz(11.0))
                    .color(tokens.text_muted),
            )
            .push(
                container(
                    column![
                        row![
                            t(lang, Key::HyprlandBlurTitle)
                                .size(sz(11.0))
                                .font(bold)
                                .color(tokens.accent),
                            space::horizontal(),
                            copy_btn_ghost(
                                "settings:hyprland",
                                active_copied_id,
                                true,
                                Message::CopySecret {
                                    label: "Hyprland Rule".to_string(),
                                    value: HYPRLAND_BLUR_RULE.to_string(),
                                    copy_id: Some("settings:hyprland".to_string()),
                                },
                                lang,
                                tokens,
                            ),
                        ]
                        .spacing(6)
                        .align_y(Alignment::Center),
                        t(lang, Key::HyprlandBlurHint)
                            .size(sz(10.5))
                            .color(tokens.text_muted),
                        txt(HYPRLAND_BLUR_RULE)
                            .size(sz(10.5))
                            .font(active_mono_font())
                            .color(tokens.text),
                    ]
                    .spacing(4),
                )
                .padding(Padding::from([8, 10]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
    }

    theme_section = theme_section.push(
        container(glass_col)
            .padding(Padding::from([10, 12]))
            .width(Length::Fill)
            .style(detail_row_style(tokens)),
    );

    // 3. Real Interactive GPU-Rendered Canvas Color Studio + Randomize + Gradients
    let targets: &[ColorStudioTarget] = if custom.gradient_enabled {
        &ColorStudioTarget::GRADIENT_TARGETS
    } else {
        &ColorStudioTarget::BASE_TARGETS
    };
    let mut target_tabs = row![].spacing(6).width(Length::Fill);
    for &target in targets {
        let active = studio.target == target;
        let (lbl_key, swatch_c) = match target {
            ColorStudioTarget::Accent => (Key::ColorAccent, tokens.accent),
            ColorStudioTarget::AccentEnd => (Key::ColorAccentEnd, tokens.accent_end),
            ColorStudioTarget::Background => (Key::ColorBg, tokens.bg),
            ColorStudioTarget::Surface => (Key::ColorSurface, tokens.surface),
            ColorStudioTarget::Text => (Key::ColorText, tokens.text),
        };
        target_tabs = target_tabs.push(
            button(
                row![
                    container(Space::new())
                        .width(Length::Fixed(11.0))
                        .height(Length::Fixed(11.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(with_alpha(swatch_c, 1.0))),
                            border: Border {
                                color: tokens.border,
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..Default::default()
                        }),
                    t(lang, lbl_key).size(sz(11.5)),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::SelectColorTarget(target))
            .width(Length::Fill)
            .padding(Padding::from([7, 8]))
            .style(if active {
                primary_btn(tokens)
            } else {
                secondary_btn(tokens)
            }),
        );
    }

    let current_picked_color = hsv_to_rgb(studio.hue, studio.sat, studio.val);
    let current_hex = color_to_hex(current_picked_color);
    let sat_pct = (studio.sat * 100.0).round() as u32;
    let val_pct = (studio.val * 100.0).round() as u32;

    let mut color_studio = column![
        row![
            icon(Icon::Sparkles, 15.0, tokens.accent),
            t(lang, Key::ColorStudioTitle).size(sz(14.0)).font(bold),
            space::horizontal(),
            button(
                row![
                    icon(Icon::Sparkles, 12.0, tokens.text),
                    t(lang, Key::RandomizeColors).size(sz(11.5)).font(bold),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::RandomizeStudioColors)
            .padding(Padding::from([6, 12]))
            .style(secondary_btn(tokens)),
            button(t(lang, Key::ResetColors).size(sz(11.5)))
                .on_press(Message::ResetCustomColors)
                .padding(Padding::from([6, 11]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        target_tabs,
        sv_picker(
            studio.hue,
            studio.sat,
            studio.val,
            tokens,
            Message::ColorStudioSvChanged,
            Message::FlushConfigSave,
        ),
        hue_bar(
            studio.hue,
            tokens,
            Message::ColorStudioHueChanged,
            Message::FlushConfigSave,
        ),
        row![
            column![
                row![
                    t(lang, Key::SaturationLabel)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                    space::horizontal(),
                    txt(format!("{sat_pct}%"))
                        .size(sz(11.0))
                        .font(active_mono_font())
                        .color(tokens.text_muted),
                ],
                slider(0.0..=1.0, studio.sat, Message::ColorStudioSatChanged)
                    .on_release(Message::FlushConfigSave)
                    .step(0.01_f32),
            ]
            .spacing(4)
            .width(Length::Fill),
            column![
                row![
                    t(lang, Key::BrightnessLabel)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                    space::horizontal(),
                    txt(format!("{val_pct}%"))
                        .size(sz(11.0))
                        .font(active_mono_font())
                        .color(tokens.text_muted),
                ],
                slider(0.0..=1.0, studio.val, Message::ColorStudioValChanged)
                    .on_release(Message::FlushConfigSave)
                    .step(0.01_f32),
            ]
            .spacing(4)
            .width(Length::Fill),
        ]
        .spacing(14),
        row![
            animated_toggle(
                tr(lang, Key::AutoHarmonize),
                custom.auto_harmonize,
                studio.sw_auto_harmonize,
                Message::ToggleAutoHarmonize(!custom.auto_harmonize),
                lang,
                tokens,
            ),
            space::horizontal(),
            container(
                row![
                    container(Space::new())
                        .width(Length::Fixed(14.0))
                        .height(Length::Fixed(14.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(current_picked_color)),
                            border: Border {
                                color: tokens.border,
                                width: 1.0,
                                radius: 4.0.into(),
                            },
                            ..Default::default()
                        }),
                    txt(current_hex.clone())
                        .size(sz(12.0))
                        .font(active_mono_font())
                        .color(tokens.text_muted),
                    copy_btn_ghost(
                        "settings:hex",
                        active_copied_id,
                        false,
                        Message::CopySecret {
                            label: "Color".to_string(),
                            value: current_hex,
                            copy_id: Some("settings:hex".to_string()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([3, 8]))
            .style(detail_row_style(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        animated_toggle(
            tr(lang, Key::GradientAccent),
            custom.gradient_enabled,
            studio.sw_gradient_accent,
            Message::ToggleGradientAccent(!custom.gradient_enabled),
            lang,
            tokens,
        ),
    ]
    .spacing(10);

    if custom.gradient_enabled {
        let mut presets_row = row![].spacing(6).width(Length::Fill);
        for &(label, start_hex, end_hex) in GRADIENT_PRESETS {
            let c1 = parse_hex_color(start_hex).unwrap_or(tokens.accent);
            let c2 = parse_hex_color(end_hex).unwrap_or(tokens.accent_end);
            let swatch = container(Space::new())
                .width(Length::Fixed(16.0))
                .height(Length::Fixed(12.0))
                .style(move |_| container::Style {
                    background: Some(Background::Gradient(
                        iced::gradient::Linear::new(iced::Radians(
                            std::f32::consts::FRAC_PI_4 * 3.0,
                        ))
                        .add_stop(0.0, c1)
                        .add_stop(1.0, c2)
                        .into(),
                    )),
                    border: Border {
                        color: tokens.border,
                        width: 0.75,
                        radius: 4.0.into(),
                    },
                    ..Default::default()
                });
            presets_row = presets_row.push(
                button(
                    row![swatch, txt(label).size(sz(11.0))]
                        .spacing(5)
                        .align_y(Alignment::Center),
                )
                .on_press(Message::ApplyGradientPreset(start_hex, end_hex))
                .padding(Padding::from([6, 9]))
                .style(secondary_btn(tokens)),
            );
        }
        color_studio = color_studio.push(
            column![
                t(lang, Key::GradientPresets)
                    .size(sz(11.0))
                    .color(tokens.text_muted),
                presets_row,
            ]
            .spacing(6),
        );
    }

    // 4. Curated Font Library (3×3 preview cards showcasing each font's real weight & character)
    let mut font_grid = column![].spacing(8);
    for chunk in FontPreference::ALL.chunks(3) {
        let mut r = row![].spacing(8).width(Length::Fill);
        for &pref in chunk {
            let selected = pref == font_pref;
            let preview_reg = pref.preview_font();
            let preview_bold = pref.preview_font_semibold();
            let glyph_preview = match pref {
                FontPreference::IbmPlexArabic | FontPreference::Cairo => "أب",
                FontPreference::JetBrainsMono => "0x",
                _ => "Aa",
            };
            let mut hdr = row![
                txt(glyph_preview)
                    .size(sz(16.0))
                    .font(preview_bold)
                    .color(if selected {
                        tokens.accent
                    } else {
                        tokens.text
                    }),
                txt(pref.display_name())
                    .size(sz(13.0))
                    .font(preview_bold)
                    .color(tokens.text),
            ]
            .spacing(7)
            .align_y(Alignment::Center);
            if selected {
                hdr = hdr
                    .push(space::horizontal())
                    .push(icon(Icon::Check, 13.0, tokens.accent));
            }
            let sample = txt(pref.sample_text(lang))
                .size(sz(12.5))
                .font(preview_reg)
                .color(tokens.text_muted);

            r = r.push(
                button(column![hdr, sample].spacing(5))
                    .on_press(Message::SetFont(pref))
                    .width(Length::Fill)
                    .padding(Padding::from([10, 12]))
                    .style(font_card_btn(tokens, selected)),
            );
        }
        font_grid = font_grid.push(r);
    }

    let font_section = column![
        row![
            t(lang, Key::FontLabel).size(sz(14.0)).font(bold),
            space::horizontal(),
            badge(font_pref.display_name(), tokens.accent),
        ]
        .align_y(Alignment::Center),
        font_grid,
    ]
    .spacing(10);

    let header = row![
        icon(Icon::Sliders, 16.0, tokens.accent),
        t(lang, Key::TabAppearance).size(sz(16.0)).font(bold),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let top_controls: Element<'a, Message> = if is_wide {
        row![
            container(lang_row).width(Length::Fill),
            Space::new().width(16),
            container(density_row).width(Length::Fill),
        ]
        .align_y(Alignment::Center)
        .into()
    } else {
        column![lang_row, hairline(tokens), density_row]
            .spacing(12)
            .into()
    };

    let studio_body: Element<'a, Message> = if is_wide {
        row![
            column![theme_section].spacing(14).width(Length::Fill),
            column![color_studio].spacing(14).width(Length::Fill),
        ]
        .spacing(20)
        .into()
    } else {
        column![theme_section, hairline(tokens), color_studio]
            .spacing(14)
            .into()
    };

    let card = column![
        header,
        hairline(tokens),
        top_controls,
        hairline(tokens),
        studio_body,
        hairline(tokens),
        font_section,
    ]
    .spacing(14);

    container(card)
        .padding(Padding::from([18, 22]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn security_card<'a>(
    lang: Lang,
    auto_lock_secs: u64,
    auto_fetch_logos: bool,
    sw_auto_fetch_logos: f32,
    pw_current: &'a str,
    pw_new: &'a str,
    pw_confirm: &'a str,
    pw_vis: &'a PasswordVisibility,
    pw_change_busy: bool,
    pw_change_error: Option<&'a str>,
    passgen: &'a PasswordGenConfig,
    strength_fill: f32,
    active_copied_id: Option<&'a str>,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut lock_row = row![].spacing(6);
    for (secs, en_label, ar_label) in AUTO_LOCK_PRESETS {
        let active = auto_lock_secs == secs;
        let text_label = if secs == 0 {
            tr(lang, Key::Never)
        } else {
            match lang {
                Lang::En => en_label,
                Lang::Ar => ar_label,
            }
        };
        lock_row = lock_row.push(
            button(txt(text_label).size(12))
                .on_press(Message::SetAutoLock(secs))
                .padding(Padding::from([6, 12]))
                .style(if active {
                    primary_btn(tokens)
                } else {
                    secondary_btn(tokens)
                }),
        );
    }

    let autolock_section = column![
        row![
            icon(Icon::Lock, 15.0, tokens.text_muted),
            t(lang, Key::AutoLock).size(14),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        lock_row,
    ]
    .spacing(8);

    let new_too_short = !pw_new.is_empty() && pw_new.chars().count() < 8;
    let confirm_mismatch = !pw_confirm.is_empty() && pw_new != pw_confirm;
    let can_submit_pw =
        !pw_change_busy && !pw_current.is_empty() && pw_new.chars().count() >= 8 && pw_new == pw_confirm;

    let pw_btn = if pw_change_busy {
        button(t(lang, Key::UpdatingPassword).size(12))
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
    } else if !can_submit_pw {
        button(
            row![
                icon(Icon::Key, 13.0, tokens.accent_text),
                t(lang, Key::UpdatePassword).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
    } else {
        button(
            row![
                icon(Icon::Key, 13.0, tokens.accent_text),
                t(lang, Key::UpdatePassword).size(12),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::SubmitChangePassword)
        .padding(Padding::from([8, 14]))
        .style(primary_btn(tokens))
    };

    let strength = evaluate_strength(pw_new);
    let (strength_color, strength_ratio) = strength_visual(strength.tier, tokens);

    let mut new_pw_row = row![
        input(tr(lang, Key::NewPassword), pw_new, lang)
            .on_input(Message::PwNewChanged)
            .secure(!pw_vis.master_new)
            .padding(8)
            .style(input_style(tokens))
            .width(Length::Fill),
        button(icon(
            if pw_vis.master_new { Icon::EyeOff } else { Icon::Eye },
            14.0,
            tokens.text_muted,
        ))
        .on_press(Message::TogglePasswordVisibility(PasswordField::MasterNew))
        .padding(Padding::from([8, 10]))
        .style(secondary_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if !pw_new.is_empty() {
        new_pw_row = new_pw_row.push(copy_btn_secondary(
            "settings:pw_new",
            active_copied_id,
            false,
            Message::CopySecret {
                label: "Master Password".to_string(),
                value: pw_new.to_string(),
                copy_id: Some("settings:pw_new".to_string()),
            },
            lang,
            tokens,
        ));
    }

    new_pw_row = new_pw_row.push(
        button(
            row![
                icon(
                    Icon::Key,
                    12.0,
                    if passgen.expanded_change_pw {
                        tokens.accent_text
                    } else {
                        tokens.text
                    },
                ),
                t(lang, Key::PasswordGenerator).size(11),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::TogglePassgenPanel { for_master: true })
        .padding(Padding::from([8, 10]))
        .style(if passgen.expanded_change_pw {
            primary_btn(tokens)
        } else {
            secondary_btn(tokens)
        }),
    );

    let mut change_pw_section = column![
        row![
            icon(Icon::Key, 15.0, tokens.text_muted),
            t(lang, Key::ChangePassword).size(14),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        row![
            input(tr(lang, Key::CurrentPassword), pw_current, lang)
                .on_input(Message::PwCurrentChanged)
                .secure(!pw_vis.master_current)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(icon(
                if pw_vis.master_current { Icon::EyeOff } else { Icon::Eye },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(
                PasswordField::MasterCurrent,
            ))
            .padding(Padding::from([8, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        new_pw_row,
    ]
    .spacing(9)
    .align_x(lang.col_align());

    if !pw_new.is_empty() {
        let smooth_ratio = if strength_fill > 0.01 {
            strength_fill
        } else {
            strength_ratio
        };
        change_pw_section = change_pw_section.push(
            row![
                progress_bar(0.0..=1.0, smooth_ratio)
                    .girth(3.5)
                    .style(progress_style(tokens, strength_color)),
                txt(format!(
                    "{} · {:.0}b",
                    strength_tier_label(strength.tier, lang),
                    strength.entropy_bits
                ))
                .size(11)
                .color(strength_color),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    if new_too_short {
        change_pw_section = change_pw_section.push(
            t(lang, Key::ErrWeakNewPassword)
                .size(11)
                .color(tokens.danger),
        );
    }

    if passgen.expanded_change_pw {
        change_pw_section =
            change_pw_section.push(password_generator_panel(passgen, true, lang, tokens));
    }

    change_pw_section = change_pw_section.push(
        row![
            input(tr(lang, Key::ConfirmNewPassword), pw_confirm, lang)
                .on_input(Message::PwConfirmChanged)
                .on_submit(Message::SubmitChangePassword)
                .secure(!pw_vis.master_confirm)
                .padding(8)
                .style(input_style(tokens))
                .width(Length::Fill),
            button(icon(
                if pw_vis.master_confirm { Icon::EyeOff } else { Icon::Eye },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(
                PasswordField::MasterConfirm,
            ))
            .padding(Padding::from([8, 10]))
            .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );

    if confirm_mismatch {
        change_pw_section = change_pw_section.push(
            t(lang, Key::ErrPasswordMismatch)
                .size(11)
                .color(tokens.danger),
        );
    }

    if let Some(err) = pw_change_error {
        change_pw_section = change_pw_section.push(
            container(
                row![
                    icon(Icon::AlertCircle, 14.0, tokens.danger),
                    txt_block(err, lang).size(12).color(tokens.danger),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([9, 12]))
            .width(Length::Fill)
            .style(banner_style(tokens, tokens.danger)),
        );
    }

    change_pw_section = change_pw_section.push(row![space::horizontal(), pw_btn]);

    let header = row![
        icon(Icon::Shield, 15.0, tokens.accent),
        t(lang, Key::TabSecurity).size(15),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let logo_privacy_section = column![
        animated_toggle(
            tr(lang, Key::AutoFetchLogos),
            auto_fetch_logos,
            sw_auto_fetch_logos,
            Message::ToggleAutoFetchLogos(!auto_fetch_logos),
            lang,
            tokens,
        ),
        t(lang, Key::AutoFetchLogosHint)
            .size(sz(11.5))
            .color(tokens.text_muted),
    ]
    .spacing(5);

    let card = column![
        header,
        hairline(tokens),
        autolock_section,
        hairline(tokens),
        logo_privacy_section,
        hairline(tokens),
        change_pw_section,
    ]
    .spacing(12);

    container(card)
        .padding(Padding::from([16, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into()
}

fn license_card<'a>(
    lang: Lang,
    lic: LicenseViewData<'a>,
    active_copied_id: Option<&'a str>,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let (status_badge_text, status_color) = match lic.status {
        LicenseStatus::Active(_) => (tr(lang, Key::StatusActive), tokens.success),
        LicenseStatus::Expired(_) => (tr(lang, Key::StatusExpired), tokens.warning),
        LicenseStatus::Unlicensed => (tr(lang, Key::StatusUnlicensed), tokens.text_muted),
        LicenseStatus::Invalid(_) => (tr(lang, Key::StatusInvalid), tokens.danger),
    };

    let header = row![
        icon(Icon::ShieldCheck, 16.0, status_color),
        t(lang, Key::TabLicense).size(15),
        space::horizontal(),
        badge(status_badge_text, status_color),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // 1. Active Licensed State
    if let LicenseStatus::Active(claims) = lic.status {
        let plan_str = match claims.plan {
            LicensePlan::Lifetime => tr(lang, Key::Lifetime).to_string(),
            LicensePlan::Yearly => tr(lang, Key::PlanYearly).to_string(),
            LicensePlan::Monthly => tr(lang, Key::PlanMonthly).to_string(),
        };
        let shown_device = claims
            .device_name
            .as_deref()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or(lic.device_name);

        let mut details = column![
            header,
            hairline(tokens),
            row![
                t(lang, Key::LicensedTo)
                    .size(12)
                    .color(tokens.text_muted),
                space::horizontal(),
                txt(&claims.sub).size(13),
            ],
            row![
                t(lang, Key::PlanLabel)
                    .size(12)
                    .color(tokens.text_muted),
                space::horizontal(),
                txt(plan_str).size(13),
            ],
            row![
                t(lang, Key::CurrentDevice)
                    .size(12)
                    .color(tokens.text_muted),
                space::horizontal(),
                txt(shown_device).size(13),
            ],
        ]
        .spacing(8);

        if let Some(exp) = claims.expires_at {
            details = details.push(row![
                t(lang, Key::ExpiresLabel)
                    .size(12)
                    .color(tokens.text_muted),
                space::horizontal(),
                txt(exp.format("%Y-%m-%d").to_string()).size(13),
            ]);
        }

        if let Some(key_ref) = lic.active_key_ref {
            let shown_key = if lic.active_key_revealed {
                key_ref.to_string()
            } else {
                mask_license_key(key_ref)
            };
            details = details.push(
                row![
                    t(lang, Key::LicenseKeyLabel)
                        .size(12)
                        .color(tokens.text_muted),
                    space::horizontal(),
                    txt(shown_key)
                        .size(12)
                        .font(crate::theme::active_mono_font()),
                    button(icon(
                        if lic.active_key_revealed {
                            Icon::EyeOff
                        } else {
                            Icon::Eye
                        },
                        13.0,
                        tokens.text_muted,
                    ))
                    .on_press(Message::ToggleRevealLicenseKey)
                    .padding(Padding::from([4, 7]))
                    .style(ghost_btn(tokens)),
                    copy_btn_ghost(
                        "settings:license",
                        active_copied_id,
                        false,
                        Message::CopySecret {
                            label: "License Key".to_string(),
                            value: key_ref.to_string(),
                            copy_id: Some("settings:license".to_string()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            );
        }

        if let Some(err) = lic.error {
            details = details.push(txt_block(err, lang).size(12).color(tokens.danger));
        }

        let action_row: Element<'a, Message> = if lic.busy {
            row![
                space::horizontal(),
                button(t(lang, Key::Deactivating).size(12))
                    .padding(Padding::from([8, 14]))
                    .style(ghost_danger_btn(tokens)),
            ]
            .into()
        } else if matches!(lic.pending_confirm, Some(PendingConfirm::DeactivateLicense)) {
            row![
                space::horizontal(),
                button(t(lang, Key::ConfirmDelete).size(12))
                    .on_press(Message::RemoveLicense)
                    .padding(Padding::from([8, 14]))
                    .style(ghost_danger_btn(tokens)),
                button(t(lang, Key::Cancel).size(12))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([8, 14]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
            .into()
        } else {
            row![
                space::horizontal(),
                button(t(lang, Key::Remove).size(12))
                    .on_press(Message::RequestConfirm(PendingConfirm::DeactivateLicense))
                    .padding(Padding::from([8, 14]))
                    .style(ghost_danger_btn(tokens)),
            ]
            .into()
        };

        details = details.push(hairline(tokens)).push(action_row);

        return container(details)
            .padding(Padding::from([16, 18]))
            .width(Length::Fill)
            .style(glass_card_style(tokens))
            .into();
    }

    // 2. Slots-Full Replacement Picker State
    if let Some(slots) = lic.slots_full {
        let mut slots_col = column![
            row![
                icon(Icon::Shield, 16.0, tokens.warning),
                txt(format!(
                    "{} ({}/{})",
                    tr(lang, Key::SlotsFullTitle),
                    slots.active_devices.len(),
                    slots.max_devices
                ))
                .size(15),
                space::horizontal(),
                button(t(lang, Key::Cancel).size(12))
                    .on_press(Message::CancelLicenseSlotsFull)
                    .padding(Padding::from([5, 10]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            row![
                t(lang, Key::SlotsFullHint)
                    .size(12)
                    .color(tokens.text_muted),
                space::horizontal(),
                badge(
                    format!("{}: {}", tr(lang, Key::SwapsRemaining), slots.swaps_remaining),
                    if slots.swaps_remaining > 0 {
                        tokens.accent
                    } else {
                        tokens.danger
                    },
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            hairline(tokens),
        ]
        .spacing(10);

        if slots.swaps_remaining == 0 && slots.cooldown_days > 0 {
            slots_col = slots_col.push(
                txt_block(
                    format!(
                        "{} {} {}.",
                        tr(lang, Key::SwapLimitCooldown),
                        slots.cooldown_days,
                        tr(lang, Key::DaysLabel)
                    ),
                    lang,
                )
                .size(12)
                .color(tokens.danger),
            );
        }

        for dev in slots.active_devices {
            let pretty_date = format_timestamp_pretty(&dev.activated_at);
            let mut replace_btn = button(t(lang, Key::ReplaceAndActivate).size(11))
                .padding(Padding::from([6, 12]))
                .style(primary_btn(tokens));
            if !lic.busy && slots.swaps_remaining > 0 {
                replace_btn = replace_btn
                    .on_press(Message::ReplaceDeviceAndActivate(dev.device_hash.clone()));
            }
            slots_col = slots_col.push(
                row![
                    column![
                        txt(&dev.device_name).size(13),
                        txt(pretty_date).size(11).color(tokens.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    replace_btn,
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            );
        }

        if let Some(err) = lic.error {
            slots_col = slots_col.push(txt_block(err, lang).size(12).color(tokens.danger));
        }

        return container(slots_col)
            .padding(Padding::from([16, 18]))
            .width(Length::Fill)
            .style(glass_card_style(tokens))
            .into();
    }

    // 3. Unlicensed / Expired / Invalid State
    let activate_btn = if lic.busy {
        button(t(lang, Key::Activating).size(12))
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Activate).size(12))
            .on_press(Message::ActivateLicense)
            .padding(Padding::from([8, 16]))
            .style(primary_btn(tokens))
    };

    let mut card_col = column![
        header,
        hairline(tokens),
        row![
            input(tr(lang, Key::LicenseKeyPlaceholder), lic.input, lang)
                .on_input(Message::LicenseInputChanged)
                .on_submit(Message::ActivateLicense)
                .padding(9)
                .style(input_style(tokens))
                .width(Length::Fill),
            activate_btn,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if let Some(err) = lic.error {
        card_col = card_col.push(txt_block(err, lang).size(12).color(tokens.danger));
    } else if let LicenseStatus::Invalid(reason) = lic.status {
        card_col = card_col.push(txt_block(reason, lang).size(12).color(tokens.danger));
    }

    let features: [Key; 5] = [
        Key::ProFeatHibp,
        Key::ProFeatBackups,
        Key::ProFeatWallets,
        Key::ProFeatSafe,
        Key::ProFeatDevices,
    ];
    let mut feat_col = column![t(lang, Key::ProFeaturesHeading)
        .size(12)
        .color(tokens.text_muted)]
    .spacing(6);
    for fk in features {
        feat_col = feat_col.push(
            row![
                icon(Icon::Check, 13.0, tokens.success),
                t(lang, fk).size(13),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    }

    card_col = card_col.push(hairline(tokens)).push(feat_col);

    container(card_col)
        .padding(Padding::from([16, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into()
}

fn updates_card<'a>(
    lang: Lang,
    u: UpdatesViewData<'a>,
    sw_auto_updates: f32,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let check_btn = if u.checking || u.installing {
        button(t(lang, Key::CheckingUpdates).size(12))
            .padding(Padding::from([7, 14]))
            .style(secondary_btn(tokens))
    } else {
        button(t(lang, Key::CheckForUpdates).size(12))
            .on_press(Message::CheckForUpdates { silent: false })
            .padding(Padding::from([7, 14]))
            .style(secondary_btn(tokens))
    };

    let status_pill: Option<Element<'a, Message>> = if let Some(ver) = u.installed_version {
        Some(badge(
            format!("{} v{ver}", tr(lang, Key::UpdateInstalled)),
            tokens.success,
        ))
    } else if let Some(info) = u.available {
        Some(badge(
            format!("{} v{}", tr(lang, Key::UpdateAvailable), info.version),
            tokens.accent,
        ))
    } else if u.checked_once && !u.checking && u.error.is_none() {
        Some(badge(tr(lang, Key::UpToDate), tokens.success))
    } else {
        None
    };

    let mut hdr = row![
        icon(Icon::Refresh, 15.0, tokens.accent),
        t(lang, Key::TabUpdates).size(15),
        space::horizontal(),
        t(lang, Key::CurrentVersion)
            .size(11)
            .color(tokens.text_muted),
        badge(format!("v{}", u.current_version), tokens.accent),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    if let Some(pill) = status_pill {
        hdr = hdr.push(pill);
    }

    let controls_row = row![
        animated_toggle(
            tr(lang, Key::AutoCheckUpdates),
            u.auto_check,
            sw_auto_updates,
            Message::ToggleAutoCheckUpdates(!u.auto_check),
            lang,
            tokens,
        ),
        space::horizontal(),
        check_btn,
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut col = column![hdr, hairline(tokens), controls_row].spacing(12);

    if u.no_releases
        && u.checked_once
        && !u.checking
        && u.error.is_none()
        && u.available.is_none()
        && u.installed_version.is_none()
    {
        col = col.push(
            t(lang, Key::UpToDateNoReleases)
                .size(12)
                .color(tokens.text_muted),
        );
    }

    if let Some(err) = u.error {
        col = col.push(txt_block(err, lang).size(12).color(tokens.danger));
    }

    if let Some(ver) = u.installed_version {
        col = col.push(hairline(tokens)).push(
            row![
                txt(format!("{} v{ver}", tr(lang, Key::UpdateInstalled)))
                    .size(13)
                    .color(tokens.success),
                space::horizontal(),
                button(t(lang, Key::RestartNow).size(12))
                    .on_press(Message::RestartApp)
                    .padding(Padding::from([8, 14]))
                    .style(primary_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        );
    } else if let Some(info) = u.available {
        let install_btn = if u.installing {
            button(t(lang, Key::InstallingUpdate).size(12))
                .padding(Padding::from([8, 14]))
                .style(primary_btn(tokens))
        } else {
            button(
                row![
                    icon(Icon::Download, 13.0, tokens.accent_text),
                    t(lang, Key::DownloadAndInstall).size(12),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::DownloadAndInstallUpdate)
            .padding(Padding::from([8, 14]))
            .style(primary_btn(tokens))
        };

        let mut avail_col = column![
            row![
                txt(format!("v{} · {}", info.version, info.asset_name)).size(14),
                space::horizontal(),
                install_btn,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if !info.notes.trim().is_empty() {
            avail_col = avail_col
                .push(t(lang, Key::ReleaseNotes).size(11).color(tokens.text_muted))
                .push(
                    txt_block(&info.notes, lang)
                        .size(12)
                        .color(tokens.text_muted),
                );
        }

        col = col.push(hairline(tokens)).push(avail_col);
    }

    container(col)
        .padding(Padding::from([16, 18]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into()
}
