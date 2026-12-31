use std::collections::{HashMap, HashSet};

use iced::widget::{
    button, checkbox, column, container, mouse_area, pick_list, progress_bar, row, scrollable,
    slider, space, text, text_editor, Space,
};
use iced::{mouse, Alignment, Background, Border, Color, Element, Length, Padding};
use masterpasswd_core::passgen::{evaluate_strength, StrengthTier};
use masterpasswd_core::totp;
use masterpasswd_core::vault::{self, VaultEntry, VaultPayload};

use crate::brand_icons::{
    brand_svg, resolve_brand_icon, search_brand_icons, service_avatar, service_avatar_resolved,
};
use crate::color_picker::{color_to_hex, hsv_to_rgb, hue_bar_sized, sv_picker_sized};
use crate::i18n::{input, t, tr, txt, txt_lang, Key, Lang};
use crate::icons::{
    country_by_code, filter_countries, flag_icon, icon, split_phone_dial_opt, Icon,
};
use crate::paths::ViewMode;
use crate::theme::{
    account_card_btn, active_mono_font, active_ui_font_semibold, avatar_color_for_tokens,
    category_dot_border, category_ink_color, contrasting_ink, detail_row_style,
    docked_inspector_style, flat_row_btn, ghost_btn, ghost_danger_btn, glass_card_style,
    input_style, menu_style, parse_hex_color, pick_list_style, pill_btn, pill_btn_adaptive,
    popover_card_style, primary_btn, progress_style, resize_handle_style,
    resolved_category_color_with_preview, secondary_btn, subtle_tile_style, sz, text_editor_style,
    totp_countdown_color, with_alpha, ThemeTokens, CATEGORY_COLOR_SWATCHES,
};
use crate::views::{
    badge, category_pill, copy_btn_ghost, copy_btn_secondary, count_label, empty_state_card,
    format_timestamp_pretty, format_totp_code, full_width_sheet, hairline, kbd_hint,
    totp_subsec_remaining,
};
use crate::widgets::ellipsis_text;
use crate::{
    DerivedVaultCache, EditorState, Message, PasswordField, PasswordGenConfig, PendingCodesImport,
    PendingConfirm, SectionFilter, TotpSubTab,
};

pub struct ImportDrawerView<'a> {
    pub open: bool,
    pub bulk_add_open: bool,
    pub bulk_add_content: &'a text_editor::Content,
    pub popover_slide: f32,
}

pub struct BulkSelectView<'a> {
    pub active: bool,
    pub selected: &'a HashSet<String>,
}

pub struct CategoryColorPickerView<'a> {
    pub custom_open: bool,
    pub hue: f32,
    pub sat: f32,
    pub val: f32,
    pub live_preview: Option<(&'a str, &'a str)>,
}

pub struct WorkspaceCategoryEditorView<'a> {
    pub open: bool,
    pub rename_input: &'a str,
    pub color_picker: CategoryColorPickerView<'a>,
    pub popover_slide: f32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct AccountPickOption {
    id: String,
    label: String,
}

impl std::fmt::Display for AccountPickOption {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.label)
    }
}

fn account_pick_options(payload: &VaultPayload) -> Vec<AccountPickOption> {
    let mut name_counts: HashMap<String, usize> = HashMap::new();
    for (id, entry) in &payload.vault {
        *name_counts
            .entry(entry.display_name(id).to_lowercase())
            .or_default() += 1;
    }

    let mut sorted: Vec<(&String, &VaultEntry)> = payload.vault.iter().collect();
    sorted.sort_by(|a, b| vault::compare_login_entries(a.0, a.1, b.0, b.1));

    sorted
        .into_iter()
        .map(|(id, entry)| {
            let disp = entry.display_name(id);
            let is_dup = name_counts
                .get(&disp.to_lowercase())
                .copied()
                .unwrap_or(0)
                > 1;
            let label = if !is_dup {
                disp.to_string()
            } else {
                let mut meta = Vec::new();
                if !entry.email.is_empty() {
                    meta.push(entry.email.as_str());
                } else if !entry.username.is_empty() {
                    meta.push(entry.username.as_str());
                }
                if !entry.section.trim().is_empty() {
                    meta.push(entry.section.trim());
                }
                if meta.is_empty() {
                    format!("{disp} ({id})")
                } else {
                    format!("{disp} ({})", meta.join(" · "))
                }
            };
            AccountPickOption {
                id: id.clone(),
                label,
            }
        })
        .collect()
}

pub type LoginEntryRef<'a> = (&'a String, &'a VaultEntry);

/// Split entries into `(favorites, non_favorites)`, each sorted naturally/alphanumerically
/// (`0-9`, then `A-Z`, case-insensitive).
pub fn split_favorite_entries<'a>(
    entries: Vec<LoginEntryRef<'a>>,
) -> (Vec<LoginEntryRef<'a>>, Vec<LoginEntryRef<'a>>) {
    let mut favs = Vec::new();
    let mut others = Vec::new();
    for pair in entries {
        if pair.1.starred {
            favs.push(pair);
        } else {
            others.push(pair);
        }
    }
    favs.sort_by(|a, b| vault::compare_login_entries(a.0, a.1, b.0, b.1));
    others.sort_by(|a, b| vault::compare_login_entries(a.0, a.1, b.0, b.1));
    (favs, others)
}

/// Compute responsive card grid column count from available workspace browse width.
pub fn grid_columns_for_width(avail_width: f32) -> usize {
    if avail_width >= 1060.0 {
        4
    } else if avail_width >= 740.0 {
        3
    } else if avail_width >= 460.0 {
        2
    } else {
        1
    }
}

fn entry_accent_color(
    service: &str,
    entry: &VaultEntry,
    payload: &VaultPayload,
    preview: Option<(&str, &str)>,
    tokens: ThemeTokens,
) -> Color {
    let sec = entry.section.trim();
    if !sec.is_empty() {
        resolved_category_color_with_preview(sec, payload.category_color(sec), preview, tokens.accent)
    } else {
        avatar_color_for_tokens(service, tokens)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn logins_view<'a>(
    payload: &'a VaultPayload,
    vault_cache: &'a DerivedVaultCache,
    selected_section: &'a SectionFilter,
    selected_service: Option<&'a str>,
    view_mode: ViewMode,
    reveal_password: bool,
    reveal_editor_password: bool,
    editor: Option<&'a EditorState>,
    passgen: &'a PasswordGenConfig,
    import_drawer: ImportDrawerView<'a>,
    cat_editor: WorkspaceCategoryEditorView<'a>,
    bulk: BulkSelectView<'a>,
    favorites_collapsed: bool,
    backup_codes_input: &'a str,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    now_unix: u64,
    now_subsec: f64,
    strength_fill: f32,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    inspector_slide: f32,
    inspector_progress: f32,
    inspector_width: f32,
    resizing_inspector: bool,
    workspace_width: f32,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let inspector_active = editor.is_some()
        || selected_service
            .map(|svc| payload.vault.contains_key(svc))
            .unwrap_or(false);
    let show_inspector = inspector_active || inspector_progress > 0.02;
    let narrow_single_pane = workspace_width < 760.0;

    // On very narrow windows when Inspector/Editor is open, display full-width docked Inspector
    let cat_preview = cat_editor.color_picker.live_preview;
    if narrow_single_pane && inspector_active {
        let content = build_inspector_content(
            payload,
            selected_service,
            editor,
            passgen,
            reveal_password,
            reveal_editor_password,
            backup_codes_input,
            pending_import,
            pending_confirm,
            cat_preview,
            now_unix,
            now_subsec,
            strength_fill,
            active_copied_id,
            inspector_slide,
            saving,
            lang,
            tokens,
        );
        return container(scrollable(content).width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(docked_inspector_style(tokens))
            .into();
    }

    // Use memoized filtered/sorted keys from `DerivedVaultCache` (zero per-keystroke filtering/sorting!)
    let total_visible = vault_cache.filtered_keys.len();

    let effective_inspector_w = if show_inspector {
        (inspector_width * inspector_progress.clamp(0.0, 1.0)).max(0.0)
    } else {
        0.0
    };
    let browse_avail_w = (workspace_width - effective_inspector_w - 48.0).max(320.0);

    // Subtle filter context header row (clickable for Named categories + direct ★ Star button)
    let bold = active_ui_font_semibold();
    let mut context_row = row![].spacing(8).align_y(Alignment::Center);

    match selected_section {
        SectionFilter::All => {
            context_row = context_row
                .push(icon(Icon::Key, 15.0, tokens.accent))
                .push(t(lang, Key::AllLogins).size(sz(15.0)).font(bold))
                .push(count_label(total_visible.to_string(), tokens));
        }
        SectionFilter::Favorites => {
            context_row = context_row
                .push(icon(Icon::StarFilled, 15.0, tokens.warning))
                .push(t(lang, Key::FavoritesFilter).size(sz(15.0)).font(bold))
                .push(count_label(total_visible.to_string(), tokens));
        }
        SectionFilter::Uncategorized => {
            context_row = context_row
                .push(icon(Icon::Folder, 15.0, tokens.text_muted))
                .push(t(lang, Key::Uncategorized).size(sz(15.0)).font(bold))
                .push(count_label(total_visible.to_string(), tokens));
        }
        SectionFilter::Named(cat) => {
            let cat_color = resolved_category_color_with_preview(
                cat,
                payload.category_color(cat),
                cat_preview,
                tokens.accent,
            );
            let cat_ink = category_ink_color(cat_color, tokens);
            let dot_border = category_dot_border(cat_color, tokens);
            let pinned = payload.is_category_pinned(cat);
            let dot = container(Space::new())
                .width(Length::Fixed(9.0))
                .height(Length::Fixed(9.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(cat_color)),
                    border: Border {
                        color: dot_border,
                        width: 1.0,
                        radius: 999.0.into(),
                    },
                    ..Default::default()
                });

            let header_pill_btn = button(
                row![
                    dot,
                    txt_lang(cat.clone(), lang)
                        .size(sz(13.5))
                        .font(bold)
                        .color(cat_ink),
                    txt(total_visible.to_string())
                        .size(sz(11.5))
                        .font(active_mono_font())
                        .color(with_alpha(cat_ink, 0.85)),
                    icon(Icon::Edit, 12.0, with_alpha(cat_ink, 0.90)),
                ]
                .spacing(7)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ToggleWorkspaceCategoryEditor(cat.clone()))
            .padding(Padding::from([5, 12]))
            .style(pill_btn_adaptive(cat_color, tokens));

            let quick_star_btn = button(icon(
                if pinned { Icon::StarFilled } else { Icon::Star },
                15.0,
                if pinned {
                    tokens.warning
                } else {
                    tokens.text_muted
                },
            ))
            .on_press(Message::ToggleCategoryPinned(cat.clone()))
            .padding(Padding::from([6, 8]))
            .style(if pinned {
                pill_btn(tokens.warning)
            } else {
                ghost_btn(tokens)
            });

            context_row = context_row.push(header_pill_btn).push(quick_star_btn);
        }
    }

    context_row = context_row.push(space::horizontal());

    if bulk.active {
        context_row = context_row
            .push(
                button(t(lang, Key::SelectAll).size(sz(11.5)))
                    .on_press(Message::BulkSelectAll)
                    .padding(Padding::from([5, 10]))
                    .style(secondary_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Clear).size(sz(11.5)))
                    .on_press(Message::BulkClearSelection)
                    .padding(Padding::from([5, 10]))
                    .style(ghost_btn(tokens)),
            );
    }

    let mut browse_col = column![context_row].spacing(14).width(Length::Fill);

    if let SectionFilter::Named(cat) = selected_section {
        if cat_editor.open {
            let cat_c = resolved_category_color_with_preview(
                cat,
                payload.category_color(cat),
                cat_preview,
                tokens.accent,
            );
            let pinned = payload.is_category_pinned(cat);
            browse_col = browse_col.push(workspace_category_editor_card(
                cat,
                pinned,
                cat_c,
                &cat_editor,
                pending_confirm,
                active_copied_id,
                lang,
                tokens,
            ));
        }
    }

    if import_drawer.open {
        let popover = container(import_drawer_card(import_drawer, saving, lang, tokens))
            .max_width(540.0)
            .width(Length::Fill);
        let aligned = if lang.is_rtl() {
            row![popover, space::horizontal()].width(Length::Fill)
        } else {
            row![space::horizontal(), popover].width(Length::Fill)
        };
        browse_col = browse_col.push(aligned);
    }

    if let Some(imp) = pending_import {
        browse_col = browse_col.push(import_preview_bar(imp, payload, lang, tokens));
    }

    if total_visible == 0 {
        let cta: Option<Element<'a, Message>> = if payload.vault.is_empty() {
            Some(
                button(
                    row![
                        icon(Icon::Plus, 13.5, tokens.accent_text),
                        t(lang, Key::AddLogin).size(12.5).font(bold),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::StartAddEntry)
                .padding(Padding::from([10, 18]))
                .style(primary_btn(tokens))
                .into(),
            )
        } else {
            None
        };
        let subtitle = if payload.vault.is_empty() {
            tr(lang, Key::EmptyLoginsHint)
        } else {
            tr(lang, Key::NoMatches)
        };
        browse_col = browse_col.push(empty_state_card(
            Icon::Key,
            tr(lang, Key::NoMatches),
            subtitle,
            cta,
            tokens,
        ));
    } else if *selected_section == SectionFilter::All {
        let mut has_prior_section = false;
        if !vault_cache.favorite_keys.is_empty() {
            has_prior_section = true;
            let fav_header = button(
                row![
                    icon(Icon::StarFilled, 14.0, tokens.warning),
                    t(lang, Key::FavoritesFilter)
                        .size(sz(13.0))
                        .font(bold)
                        .color(tokens.text),
                    count_label(vault_cache.favorite_keys.len().to_string(), tokens),
                    space::horizontal(),
                    icon(
                        if favorites_collapsed {
                            Icon::ChevronRight
                        } else {
                            Icon::ChevronDown
                        },
                        14.0,
                        tokens.text_muted,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .on_press(Message::ToggleFavoritesSectionCollapsed)
            .width(Length::Fill)
            .padding(Padding::from([4, 6]))
            .style(ghost_btn(tokens));

            browse_col = browse_col.push(fav_header);
            if !favorites_collapsed {
                browse_col = browse_col.push(render_entries_collection(
                    &vault_cache.favorite_keys,
                    view_mode,
                    browse_avail_w,
                    payload,
                    vault_cache,
                    selected_service,
                    editor.is_some(),
                    &bulk,
                    cat_preview,
                    active_copied_id,
                    lang,
                    tokens,
                ));
            }
        }

        // Pre-grouped category sections from `DerivedVaultCache` (zero O(C*N) work per frame!)
        for (cat_opt, group) in &vault_cache.category_groups {
            if has_prior_section {
                browse_col = browse_col.push(hairline(tokens));
            }
            has_prior_section = true;

            let section_header: Element<'a, Message> = match cat_opt {
                Some(cat) => {
                    let cat_color = resolved_category_color_with_preview(
                        cat,
                        payload.category_color(cat),
                        cat_preview,
                        tokens.accent,
                    );
                    let dot_border = category_dot_border(cat_color, tokens);
                    let dot = container(Space::new())
                        .width(Length::Fixed(8.0))
                        .height(Length::Fixed(8.0))
                        .style(move |_| container::Style {
                            background: Some(Background::Color(cat_color)),
                            border: Border {
                                color: dot_border,
                                width: 1.0,
                                radius: 999.0.into(),
                            },
                            ..Default::default()
                        });
                    let mut hdr = row![
                        dot,
                        txt_lang(cat.clone(), lang)
                            .size(sz(13.0))
                            .font(bold)
                            .color(tokens.text),
                        count_label(group.len().to_string(), tokens),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center);
                    if payload.is_category_pinned(cat) {
                        hdr = hdr.push(icon(Icon::StarFilled, 11.0, tokens.warning));
                    }
                    button(hdr)
                        .on_press(Message::SelectSection(SectionFilter::Named(cat.clone())))
                        .padding(Padding::from([4, 6]))
                        .style(ghost_btn(tokens))
                        .into()
                }
                None => button(
                    row![
                        icon(Icon::Folder, 13.5, tokens.text_muted),
                        t(lang, Key::Uncategorized)
                            .size(sz(13.0))
                            .font(bold)
                            .color(tokens.text_muted),
                        count_label(group.len().to_string(), tokens),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::SelectSection(SectionFilter::Uncategorized))
                .padding(Padding::from([4, 6]))
                .style(ghost_btn(tokens))
                .into(),
            };

            browse_col = browse_col.push(section_header).push(
                render_entries_collection(
                    group,
                    view_mode,
                    browse_avail_w,
                    payload,
                    vault_cache,
                    selected_service,
                    editor.is_some(),
                    &bulk,
                    cat_preview,
                    active_copied_id,
                    lang,
                    tokens,
                ),
            );
        }
    } else {
        browse_col = browse_col.push(render_entries_collection(
            &vault_cache.filtered_keys,
            view_mode,
            browse_avail_w,
            payload,
            vault_cache,
            selected_service,
            editor.is_some(),
            &bulk,
            cat_preview,
            active_copied_id,
            lang,
            tokens,
        ));
    }

    let browse_pane = scrollable(full_width_sheet(browse_col, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill);

    if !show_inspector || effective_inspector_w < 24.0 {
        return browse_pane.into();
    }

    let inspector_body = build_inspector_content(
        payload,
        selected_service,
        editor,
        passgen,
        reveal_password,
        reveal_editor_password,
        backup_codes_input,
        None,
        pending_confirm,
        cat_preview,
        now_unix,
        now_subsec,
        strength_fill,
        active_copied_id,
        inspector_slide,
        saving,
        lang,
        tokens,
    );

    let inspector_panel = container(
        scrollable(inspector_body)
            .width(Length::Fill)
            .height(Length::Fill),
    )
    .width(Length::Fixed(effective_inspector_w))
    .height(Length::Fill)
    .style(docked_inspector_style(tokens));

    let splitter = mouse_area(
        container(
            container(Space::new())
                .width(Length::Fixed(if resizing_inspector { 2.5 } else { 1.0 }))
                .height(Length::Fill)
                .style(resize_handle_style(tokens, resizing_inspector)),
        )
        .width(Length::Fixed(6.0))
        .height(Length::Fill)
        .center_x(Length::Fixed(6.0)),
    )
    .on_press(Message::StartInspectorResize)
    .interaction(mouse::Interaction::ResizingHorizontally);

    // Mirrored Arabic RTL: Docked Inspector on Left | Splitter | Browse Grid on Right
    if lang.is_rtl() {
        row![inspector_panel, splitter, browse_pane]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    } else {
        row![browse_pane, splitter, inspector_panel]
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}

#[allow(clippy::too_many_arguments)]
fn render_entries_collection<'a>(
    keys: &'a [String],
    view_mode: ViewMode,
    browse_avail_w: f32,
    payload: &'a VaultPayload,
    vault_cache: &'a DerivedVaultCache,
    selected_service: Option<&'a str>,
    editor_open: bool,
    bulk: &BulkSelectView<'a>,
    cat_preview: Option<(&'a str, &'a str)>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    match view_mode {
        ViewMode::Grid => {
            let cols = grid_columns_for_width(browse_avail_w);
            let mut grid = column![].spacing(12).width(Length::Fill);
            for chunk in keys.chunks(cols) {
                let mut grid_row = row![].spacing(12).width(Length::Fill);
                for name in chunk {
                    if let Some(entry) = payload.vault.get(name.as_str()) {
                        let brand_idx = vault_cache
                            .resolved_brands
                            .get(name.as_str())
                            .copied()
                            .flatten();
                        grid_row = grid_row.push(account_grid_card(
                            name,
                            entry,
                            brand_idx,
                            payload,
                            selected_service,
                            editor_open,
                            bulk,
                            cat_preview,
                            active_copied_id,
                            lang,
                            tokens,
                        ));
                    }
                }
                for _ in chunk.len()..cols {
                    grid_row = grid_row.push(Space::new().width(Length::Fill));
                }
                grid = grid.push(grid_row);
            }
            grid.into()
        }
        ViewMode::List => {
            let mut list = column![].spacing(6).width(Length::Fill);
            for name in keys {
                if let Some(entry) = payload.vault.get(name.as_str()) {
                    let brand_idx = vault_cache
                        .resolved_brands
                        .get(name.as_str())
                        .copied()
                        .flatten();
                    list = list.push(account_list_row(
                        name,
                        entry,
                        brand_idx,
                        payload,
                        selected_service,
                        editor_open,
                        bulk,
                        cat_preview,
                        active_copied_id,
                        lang,
                        tokens,
                    ));
                }
            }
            list.into()
        }
    }
}

/// Reusable 16-swatch instant palette grid + expandable GPU Canvas 2D SV/Hue Custom Color picker
/// + Auto Color reset, shared by BOTH the Category Header popover and Sidebar Category Editor.
#[allow(clippy::too_many_arguments)]
pub fn category_color_picker_block<'a>(
    cat: &str,
    active_color: Color,
    picker: &CategoryColorPickerView<'a>,
    compact: bool,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let cat_owned = cat.to_string();
    let tile_size = if compact { 20.0 } else { 28.0 };
    let tile_gap = if compact { 4u32 } else { 6u32 };
    let tile_radius = if compact { 6.0 } else { 8.0 };

    // 1. Curated 2-row × 8-column instant-pick palette (16 distinct high-contrast colors)
    let mut swatch_rows = column![].spacing(tile_gap);
    for chunk in CATEGORY_COLOR_SWATCHES.chunks(8) {
        let mut r = row![].spacing(tile_gap).align_y(Alignment::Center);
        for &hex_str in chunk {
            let sw_c = parse_hex_color(hex_str).unwrap_or(tokens.accent);
            let is_selected = (sw_c.r - active_color.r).abs() < 0.025
                && (sw_c.g - active_color.g).abs() < 0.025
                && (sw_c.b - active_color.b).abs() < 0.025;
            let check_ink = contrasting_ink(sw_c);
            let ring_color = if is_selected {
                if tokens.is_light {
                    tokens.text
                } else {
                    Color::WHITE
                }
            } else {
                category_dot_border(sw_c, tokens)
            };

            let inner: Element<'a, Message> = if is_selected {
                icon(Icon::Check, if compact { 11.0 } else { 14.0 }, check_ink)
            } else {
                Space::new().into()
            };

            let tile = container(inner)
                .width(Length::Fixed(tile_size))
                .height(Length::Fixed(tile_size))
                .center_x(Length::Fixed(tile_size))
                .center_y(Length::Fixed(tile_size))
                .style(move |_| container::Style {
                    background: Some(Background::Color(sw_c)),
                    border: Border {
                        color: ring_color,
                        width: if is_selected { 2.0 } else { 1.0 },
                        radius: tile_radius.into(),
                    },
                    ..Default::default()
                });

            r = r.push(
                button(tile)
                    .on_press(Message::SetCategoryColor(
                        cat_owned.clone(),
                        hex_str.to_string(),
                    ))
                    .padding(0)
                    .style(ghost_btn(tokens)),
            );
        }
        swatch_rows = swatch_rows.push(r);
    }

    // 2. Toggle row: "Custom Color" expandable GPU picker + "Auto Color" reset
    let custom_btn = button(
        row![
            icon(
                Icon::Sparkles,
                if compact { 11.5 } else { 12.5 },
                if picker.custom_open {
                    tokens.accent_text
                } else {
                    tokens.accent
                },
            ),
            t(lang, Key::CustomColorBtn).size(if compact { 10.5 } else { 11.5 }),
            icon(
                if picker.custom_open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                if compact { 10.5 } else { 11.5 },
                if picker.custom_open {
                    tokens.accent_text
                } else {
                    tokens.text_muted
                },
            ),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ToggleCategoryCustomPicker)
    .padding(if compact {
        Padding::from([5, 8])
    } else {
        Padding::from([6, 11])
    })
    .style(if picker.custom_open {
        primary_btn(tokens)
    } else {
        secondary_btn(tokens)
    });

    let reset_btn = button(
        row![
            icon(Icon::Refresh, if compact { 11.0 } else { 12.0 }, tokens.text_muted),
            t(lang, Key::AutoColorReset).size(if compact { 10.5 } else { 11.5 }),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ResetCategoryColor(cat_owned))
    .padding(if compact {
        Padding::from([5, 7])
    } else {
        Padding::from([6, 10])
    })
    .style(ghost_btn(tokens));

    let mut col = column![
        swatch_rows,
        row![custom_btn, space::horizontal(), reset_btn]
            .spacing(6)
            .align_y(Alignment::Center),
    ]
    .spacing(if compact { 7 } else { 9 });

    // 3. Expandable GPU Canvas 2D Saturation × Brightness pad + Hue rainbow bar + live hex copy
    if picker.custom_open {
        let live_c = hsv_to_rgb(picker.hue, picker.sat, picker.val);
        let live_hex = color_to_hex(live_c);
        let dot_b = category_dot_border(live_c, tokens);
        let copy_id = format!("cathex:{cat}");

        let sv_h = if compact { 104.0 } else { 128.0 };
        let hue_h = if compact { 18.0 } else { 22.0 };

        let readout_row = container(
            row![
                container(Space::new())
                    .width(Length::Fixed(16.0))
                    .height(Length::Fixed(16.0))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(live_c)),
                        border: Border {
                            color: dot_b,
                            width: 1.0,
                            radius: 999.0.into(),
                        },
                        ..Default::default()
                    }),
                txt(live_hex.clone())
                    .size(if compact { 11.0 } else { 12.0 })
                    .font(active_mono_font())
                    .color(tokens.text),
                space::horizontal(),
                copy_btn_ghost(
                    &copy_id,
                    active_copied_id,
                    !compact,
                    Message::CopySecret {
                        label: format!("{cat} color"),
                        value: live_hex,
                        copy_id: Some(copy_id.clone()),
                    },
                    lang,
                    tokens,
                ),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([5, 9]))
        .width(Length::Fill)
        .style(detail_row_style(tokens));

        col = col.push(
            column![
                sv_picker_sized(
                    picker.hue,
                    picker.sat,
                    picker.val,
                    sv_h,
                    tokens,
                    Message::CategoryColorSvChanged,
                    Message::CommitCategoryColorPreview,
                ),
                hue_bar_sized(
                    picker.hue,
                    hue_h,
                    tokens,
                    Message::CategoryColorHueChanged,
                    Message::CommitCategoryColorPreview,
                ),
                readout_row,
            ]
            .spacing(if compact { 6 } else { 8 }),
        );
    }

    col.into()
}

/// Interactive inline Category Editor popover anchored directly under the workspace Category header.
/// Works identically whether the left sidebar is expanded or collapsed.
#[allow(clippy::too_many_arguments)]
fn workspace_category_editor_card<'a>(
    cat: &str,
    pinned: bool,
    active_color: Color,
    editor: &WorkspaceCategoryEditorView<'a>,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let cat_owned = cat.to_string();
    let is_confirming_del = matches!(
        pending_confirm,
        Some(PendingConfirm::DeleteCategory(c)) if c.eq_ignore_ascii_case(cat)
    );
    let icon_ink = category_ink_color(active_color, tokens);

    let star_btn = button(
        row![
            icon(
                if pinned { Icon::StarFilled } else { Icon::Star },
                13.0,
                if pinned {
                    tokens.warning
                } else {
                    tokens.text_muted
                },
            ),
            t(
                lang,
                if pinned {
                    Key::UnstarCategory
                } else {
                    Key::StarCategory
                },
            )
            .size(11.5),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ToggleCategoryPinned(cat_owned.clone()))
    .padding(Padding::from([6, 10]))
    .style(if pinned {
        pill_btn(tokens.warning)
    } else {
        secondary_btn(tokens)
    });

    let header = row![
        icon(Icon::Tag, 14.0, icon_ink),
        t(lang, Key::EditCategoryTitle).size(sz(13.0)).font(bold),
        space::horizontal(),
        star_btn,
        button(icon(Icon::Close, 13.0, tokens.text_muted))
            .on_press(Message::ToggleWorkspaceCategoryEditor(cat_owned.clone()))
            .padding(Padding::from([5, 6]))
            .style(ghost_btn(tokens)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let rename_row = row![
        input(tr(lang, Key::RenameCategory), editor.rename_input, lang)
            .on_input(Message::CategoryRenameInputChanged)
            .on_submit(Message::CommitRenameCategory)
            .size(sz(12.5))
            .padding(Padding::from([7, 10]))
            .style(input_style(tokens))
            .width(Length::Fill),
        button(t(lang, Key::Save).size(12))
            .on_press(Message::CommitRenameCategory)
            .padding(Padding::from([7, 14]))
            .style(primary_btn(tokens)),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let color_block = category_color_picker_block(
        cat,
        active_color,
        &editor.color_picker,
        false,
        active_copied_id,
        lang,
        tokens,
    );

    let delete_row: Element<'a, Message> = if is_confirming_del {
        row![
            space::horizontal(),
            button(t(lang, Key::ConfirmDelete).size(11.5))
                .on_press(Message::DeleteCategory(cat_owned.clone()))
                .padding(Padding::from([6, 12]))
                .style(ghost_danger_btn(tokens)),
            button(t(lang, Key::Cancel).size(11.5))
                .on_press(Message::CancelConfirm)
                .padding(Padding::from([6, 10]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            space::horizontal(),
            button(
                row![
                    icon(Icon::Trash, 13.0, tokens.danger),
                    t(lang, Key::DeleteSelected).size(11.5),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::RequestConfirm(PendingConfirm::DeleteCategory(
                cat_owned,
            )))
            .padding(Padding::from([6, 10]))
            .style(ghost_danger_btn(tokens)),
        ]
        .align_y(Alignment::Center)
        .into()
    };

    container(
        column![
            header,
            rename_row,
            color_block,
            hairline(tokens),
            delete_row,
        ]
        .spacing(10),
    )
    .max_width(480.0)
    .width(Length::Fill)
    .padding(Padding {
        top: 12.0 + editor.popover_slide,
        right: 16.0,
        bottom: 12.0,
        left: 16.0,
    })
    .style(popover_card_style(tokens))
    .into()
}

#[allow(clippy::too_many_arguments)]
fn account_grid_card<'a>(
    id: &'a String,
    entry: &'a VaultEntry,
    brand_idx: Option<usize>,
    payload: &'a VaultPayload,
    selected_service: Option<&'a str>,
    editor_open: bool,
    bulk: &BulkSelectView<'a>,
    cat_preview: Option<(&'a str, &'a str)>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let display_name = entry.display_name(id);
    let is_checked = bulk.selected.contains(id.as_str());
    let is_selected = is_checked || (!editor_open && selected_service == Some(id.as_str()));
    let card_accent = entry_accent_color(display_name, entry, payload, cat_preview, tokens);
    let avatar = service_avatar_resolved(
        display_name,
        entry.icon.as_deref(),
        brand_idx,
        38.0,
        false,
        tokens,
    );

    let subtitle = if !entry.email.is_empty() {
        entry.email.as_str()
    } else if !entry.username.is_empty() {
        entry.username.as_str()
    } else {
        "—"
    };

    let copy_key = format!("card:{id}");
    let star_btn = button(icon(
        if entry.starred {
            Icon::StarFilled
        } else {
            Icon::Star
        },
        14.0,
        if entry.starred {
            tokens.warning
        } else {
            tokens.text_muted
        },
    ))
    .on_press(Message::ToggleEntryStarred(id.clone()))
    .padding(Padding::from([6, 6]))
    .style(ghost_btn(tokens));

    let quick_copy_btn = copy_btn_ghost(
        &copy_key,
        active_copied_id,
        false,
        Message::CopySecret {
            label: format!("{display_name} {}", tr(lang, Key::Password)),
            value: entry.password.clone(),
            copy_id: Some(copy_key.clone()),
        },
        lang,
        tokens,
    );

    let mut card_row = row![].spacing(12).align_y(Alignment::Center);
    if bulk.active {
        card_row = card_row.push(icon(
            if is_checked {
                Icon::CheckSquare
            } else {
                Icon::Square
            },
            16.0,
            if is_checked {
                tokens.accent
            } else {
                tokens.text_muted
            },
        ));
    }
    card_row = card_row
        .push(avatar)
        .push(
            column![
                ellipsis_text(display_name).size(sz(14.0)).font(bold),
                ellipsis_text(subtitle)
                    .size(sz(11.5))
                    .color(tokens.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
        )
        .push(
            row![star_btn, quick_copy_btn]
                .spacing(2)
                .align_y(Alignment::Center),
        );

    let on_click = if bulk.active {
        Message::BulkToggleSelect(id.clone())
    } else {
        Message::ClickLoginRow(id.clone())
    };

    button(card_row)
        .on_press(on_click)
        .width(Length::Fill)
        .padding(Padding::from([14, 16]))
        .style(account_card_btn(tokens, card_accent, is_selected))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn account_list_row<'a>(
    id: &'a String,
    entry: &'a VaultEntry,
    brand_idx: Option<usize>,
    payload: &'a VaultPayload,
    selected_service: Option<&'a str>,
    editor_open: bool,
    bulk: &BulkSelectView<'a>,
    cat_preview: Option<(&'a str, &'a str)>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let display_name = entry.display_name(id);
    let is_checked = bulk.selected.contains(id.as_str());
    let is_selected = is_checked || (!editor_open && selected_service == Some(id.as_str()));
    let row_accent = entry_accent_color(display_name, entry, payload, cat_preview, tokens);
    let avatar = service_avatar_resolved(
        display_name,
        entry.icon.as_deref(),
        brand_idx,
        34.0,
        false,
        tokens,
    );

    let subtitle = if !entry.email.is_empty() {
        entry.email.as_str()
    } else if !entry.username.is_empty() {
        entry.username.as_str()
    } else {
        "—"
    };

    let mut inner = row![].spacing(10).align_y(Alignment::Center);
    if bulk.active {
        inner = inner.push(icon(
            if is_checked {
                Icon::CheckSquare
            } else {
                Icon::Square
            },
            15.0,
            if is_checked {
                tokens.accent
            } else {
                tokens.text_muted
            },
        ));
    }
    inner = inner
        .push(avatar)
        .push(
            column![
                ellipsis_text(display_name).size(sz(13.5)).font(bold),
                ellipsis_text(subtitle)
                    .size(sz(11.5))
                    .color(tokens.text_muted),
            ]
            .spacing(1)
            .width(Length::Fill),
        );

    inner = inner.push(
        button(icon(
            if entry.starred {
                Icon::StarFilled
            } else {
                Icon::Star
            },
            13.5,
            if entry.starred {
                tokens.warning
            } else {
                tokens.text_muted
            },
        ))
        .on_press(Message::ToggleEntryStarred(id.clone()))
        .padding(Padding::from([5, 5]))
        .style(ghost_btn(tokens)),
    );

    let copy_key = format!("row:{id}");
    inner = inner.push(copy_btn_ghost(
        &copy_key,
        active_copied_id,
        false,
        Message::CopySecret {
            label: format!("{display_name} {}", tr(lang, Key::Password)),
            value: entry.password.clone(),
            copy_id: Some(copy_key.clone()),
        },
        lang,
        tokens,
    ));

    let on_click = if bulk.active {
        Message::BulkToggleSelect(id.clone())
    } else {
        Message::ClickLoginRow(id.clone())
    };

    button(inner)
        .on_press(on_click)
        .width(Length::Fill)
        .padding(Padding::from([9, 12]))
        .style(account_card_btn(tokens, row_accent, is_selected))
        .into()
}

#[allow(clippy::too_many_arguments)]
fn build_inspector_content<'a>(
    payload: &'a VaultPayload,
    selected_service: Option<&'a str>,
    editor: Option<&'a EditorState>,
    passgen: &'a PasswordGenConfig,
    reveal_password: bool,
    reveal_editor_password: bool,
    backup_codes_input: &'a str,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    cat_preview: Option<(&'a str, &'a str)>,
    now_unix: u64,
    now_subsec: f64,
    strength_fill: f32,
    active_copied_id: Option<&'a str>,
    inspector_slide: f32,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = if let Some(ed) = editor {
        editor_inspector(
            ed,
            payload,
            passgen,
            reveal_editor_password,
            cat_preview,
            now_unix,
            strength_fill,
            active_copied_id,
            saving,
            lang,
            tokens,
        )
    } else if let Some(svc) = selected_service {
        if let Some(entry) = payload.vault.get(svc) {
            let resolved_codes = payload.get_backup_codes_for(svc);
            let canonical_codes_key = payload.resolve_backup_codes_key(svc);
            detail_inspector(
                svc,
                entry,
                canonical_codes_key,
                resolved_codes,
                backup_codes_input,
                pending_import,
                pending_confirm,
                payload,
                cat_preview,
                reveal_password,
                now_unix,
                now_subsec,
                active_copied_id,
                lang,
                tokens,
            )
        } else {
            Space::new().into()
        }
    } else {
        Space::new().into()
    };

    container(body)
        .width(Length::Fill)
        .padding(Padding {
            top: 18.0 + inspector_slide,
            right: 20.0,
            bottom: 24.0,
            left: 20.0,
        })
        .into()
}

/// Sleek unified Import Popover/Drawer for CSV Passwords, `.txt` Recovery Codes & Bulk Quick-Add.
fn import_drawer_card<'a>(
    drawer: ImportDrawerView<'a>,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let bold = active_ui_font_semibold();
    let mut col = column![
        row![
            icon(Icon::Upload, 14.0, tokens.accent),
            t(lang, Key::Import).size(sz(13.5)).font(bold),
            space::horizontal(),
            button(icon(Icon::Close, 13.0, tokens.text_muted))
                .on_press(Message::ToggleImportDrawer)
                .padding(Padding::from([4, 6]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
        button(
            row![
                icon(Icon::File, 15.0, tokens.accent),
                column![
                    t(lang, Key::ImportCsvTitle).size(sz(12.5)).font(bold),
                    t(lang, Key::ImportCsvDesc)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                icon(Icon::ChevronRight, 13.0, tokens.text_muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickCsvImport)
        .width(Length::Fill)
        .padding(Padding::from([9, 11]))
        .style(secondary_btn(tokens)),
        button(
            row![
                icon(Icon::ClockOtp, 15.0, tokens.success),
                column![
                    t(lang, Key::ImportTxtTitle).size(sz(12.5)).font(bold),
                    t(lang, Key::ImportTxtDesc)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                icon(Icon::ChevronRight, 13.0, tokens.text_muted),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickBackupCodesTxt)
        .width(Length::Fill)
        .padding(Padding::from([9, 11]))
        .style(secondary_btn(tokens)),
        button(
            row![
                icon(Icon::Sparkles, 15.0, tokens.pro_accent),
                column![
                    t(lang, Key::BulkQuickAddTitle).size(sz(12.5)).font(bold),
                    t(lang, Key::BulkQuickAddDesc)
                        .size(sz(11.0))
                        .color(tokens.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                icon(
                    if drawer.bulk_add_open {
                        Icon::ChevronDown
                    } else {
                        Icon::ChevronRight
                    },
                    13.0,
                    tokens.text_muted,
                ),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ToggleBulkQuickAdd)
        .width(Length::Fill)
        .padding(Padding::from([9, 11]))
        .style(secondary_btn(tokens)),
    ]
    .spacing(8);

    if drawer.bulk_add_open {
        let parsed_count = vault::parse_bulk_quick_add(&drawer.bulk_add_content.text()).len();
        let submit_btn = if saving || parsed_count == 0 {
            button(
                txt(format!(
                    "{} ({parsed_count})",
                    tr(lang, Key::AddAccountsBtn)
                ))
                .size(sz(11.5)),
            )
            .padding(Padding::from([7, 13]))
            .style(primary_btn(tokens))
        } else {
            button(
                txt(format!(
                    "{} ({parsed_count})",
                    tr(lang, Key::AddAccountsBtn)
                ))
                .size(sz(11.5)),
            )
            .on_press(Message::SubmitBulkQuickAdd)
            .padding(Padding::from([7, 13]))
            .style(primary_btn(tokens))
        };

        col = col.push(
            column![
                text_editor(drawer.bulk_add_content)
                    .placeholder(tr(lang, Key::BulkQuickAddPlaceholder))
                    .on_action(Message::BulkQuickAddAction)
                    .font(active_mono_font())
                    .height(Length::Fixed(104.0))
                    .padding(8)
                    .style(text_editor_style(tokens)),
                row![space::horizontal(), submit_btn].align_y(Alignment::Center),
            ]
            .spacing(8),
        );
    }

    container(col)
        .padding(Padding {
            top: 12.0 + drawer.popover_slide,
            right: 14.0,
            bottom: 12.0,
            left: 14.0,
        })
        .width(Length::Fill)
        .style(popover_card_style(tokens))
        .into()
}

/// Reusable expandable Password Generator panel for both Login Editor and Change Master Password.
pub fn password_generator_panel<'a>(
    cfg: &'a PasswordGenConfig,
    for_master: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    container(
        column![
            row![
                icon(Icon::Key, 13.0, tokens.accent),
                t(lang, Key::PasswordGenerator).size(12),
                space::horizontal(),
                txt(format!("{}: {}", tr(lang, Key::LengthLabel), cfg.length))
                    .size(11)
                    .color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            slider(12..=64, cfg.length, Message::PassgenLengthChanged),
            row![
                checkbox(cfg.uppercase)
                    .label(tr(lang, Key::UppercaseLabel))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(Message::PassgenUppercaseToggled),
                checkbox(cfg.numbers)
                    .label(tr(lang, Key::NumbersLabel))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(Message::PassgenNumbersToggled),
                checkbox(cfg.symbols)
                    .label(tr(lang, Key::SymbolsLabel))
                    .text_shaping(text::Shaping::Advanced)
                    .on_toggle(Message::PassgenSymbolsToggled),
                space::horizontal(),
                button(
                    row![
                        icon(Icon::Refresh, 12.0, tokens.accent_text),
                        t(lang, Key::Regenerate).size(11),
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::PassgenApply { for_master })
                .padding(Padding::from([6, 12]))
                .style(primary_btn(tokens)),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(8),
    )
    .padding(Padding::from([10, 12]))
    .width(Length::Fill)
    .style(detail_row_style(tokens))
    .into()
}

pub fn import_preview_bar<'a>(
    imp: &'a PendingCodesImport,
    payload: &'a VaultPayload,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mut account_options = account_pick_options(payload);
    let selected_option = if imp.target_account.trim().is_empty() {
        None
    } else if let Some(existing) = account_options.iter().find(|o| o.id == imp.target_account) {
        Some(existing.clone())
    } else {
        let custom = AccountPickOption {
            id: imp.target_account.clone(),
            label: payload.login_display_name(&imp.target_account).to_string(),
        };
        account_options.insert(0, custom.clone());
        Some(custom)
    };

    let target_picker = pick_list(account_options, selected_option, |opt| {
        Message::PendingImportTargetChanged(opt.id)
    })
    .placeholder(tr(lang, Key::TargetAccount))
    .text_size(12)
    .text_shaping(text::Shaping::Advanced)
    .padding(Padding::from([6, 10]))
    .width(Length::Fixed(180.0))
    .style(pick_list_style(tokens))
    .menu_style(menu_style(tokens));

    let mut chips = row![].spacing(6);
    for code in imp.extracted.codes.iter().take(5) {
        chips = chips.push(badge(code.clone(), tokens.accent));
    }
    if imp.extracted.codes.len() > 5 {
        chips = chips.push(
            txt(format!("+{}", imp.extracted.codes.len() - 5))
                .size(11)
                .color(tokens.text_muted),
        );
    }

    let detected = imp
        .extracted
        .detected_service
        .as_deref()
        .unwrap_or("—");

    container(
        column![
            row![
                icon(Icon::Upload, 14.0, tokens.accent),
                txt(&imp.filename).size(13),
                badge(
                    format!("{}: {detected}", tr(lang, Key::DetectedApp)),
                    tokens.accent
                ),
                badge(
                    format!(
                        "{} {}",
                        imp.extracted.codes.len(),
                        tr(lang, Key::CodesFound)
                    ),
                    tokens.success
                ),
                space::horizontal(),
                target_picker,
                button(t(lang, Key::Import).size(12))
                    .on_press(Message::ConfirmImportBackupCodes)
                    .padding(Padding::from([6, 12]))
                    .style(primary_btn(tokens)),
                button(t(lang, Key::Cancel).size(12))
                    .on_press(Message::CancelImportBackupCodes)
                    .padding(Padding::from([6, 10]))
                    .style(ghost_btn(tokens)),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
            chips,
        ]
        .spacing(8),
    )
    .padding(Padding::from([12, 14]))
    .width(Length::Fill)
    .style(popover_card_style(tokens))
    .into()
}

/// Cohesive Full-Height Docked Inspector (hairline-separated internal sections, zero nested boxes).
#[allow(clippy::too_many_arguments)]
fn detail_inspector<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    backup_codes_key: String,
    backup_codes: Vec<String>,
    backup_codes_input: &'a str,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    payload: &'a VaultPayload,
    cat_preview: Option<(&'a str, &'a str)>,
    reveal_password: bool,
    now_unix: u64,
    now_subsec: f64,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let bold = active_ui_font_semibold();
    let display_name = entry.display_name(service);
    let sec_trimmed = entry.section.trim();
    let av_color = category_ink_color(
        entry_accent_color(display_name, entry, payload, cat_preview, tokens),
        tokens,
    );
    let avatar = service_avatar(
        display_name,
        entry.icon.as_deref(),
        52.0,
        av_color,
        true,
        tokens,
    );

    let is_confirming_login_delete = matches!(
        pending_confirm,
        Some(PendingConfirm::DeleteLogin(s)) if s == service
    );

    let mut top_actions = row![
        button(
            row![
                icon(Icon::Edit, 13.0, tokens.text_muted),
                t(lang, Key::Edit).size(sz(11.5)),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::StartEditEntry(service.to_string()))
        .padding(Padding::from([6, 11]))
        .style(secondary_btn(tokens)),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    if is_confirming_login_delete {
        top_actions = top_actions
            .push(
                button(t(lang, Key::ConfirmDelete).size(sz(11.5)))
                    .on_press(Message::DeleteEntry(service.to_string()))
                    .padding(Padding::from([6, 10]))
                    .style(ghost_danger_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Cancel).size(sz(11.5)))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([6, 9]))
                    .style(ghost_btn(tokens)),
            );
    } else {
        top_actions = top_actions.push(
            button(icon(Icon::Trash, 14.0, tokens.danger))
                .on_press(Message::RequestConfirm(PendingConfirm::DeleteLogin(
                    service.to_string(),
                )))
                .padding(Padding::from([6, 8]))
                .style(ghost_danger_btn(tokens)),
        );
    }

    top_actions = top_actions.push(
        button(icon(Icon::Close, 15.0, tokens.text_muted))
            .on_press(Message::CloseInspector)
            .padding(Padding::from([6, 7]))
            .style(ghost_btn(tokens)),
    );

    // 1. Inspector Header (no nested box)
    let title_row = row![
        txt_lang(display_name, lang).size(sz(20.0)).font(bold),
        button(icon(
            if entry.starred {
                Icon::StarFilled
            } else {
                Icon::Star
            },
            15.0,
            if entry.starred {
                tokens.warning
            } else {
                tokens.text_muted
            },
        ))
        .on_press(Message::ToggleEntryStarred(service.to_string()))
        .padding(Padding::from([3, 5]))
        .style(ghost_btn(tokens)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let cat_badge: Element<'a, Message> = if !sec_trimmed.is_empty() {
        let cat_c = resolved_category_color_with_preview(
            sec_trimmed,
            payload.category_color(sec_trimmed),
            cat_preview,
            tokens.accent,
        );
        category_pill(
            sec_trimmed.to_string(),
            cat_c,
            payload.is_category_pinned(sec_trimmed),
            tokens,
        )
    } else {
        badge(tr(lang, Key::Uncategorized), tokens.text_muted)
    };

    let header_section = column![
        row![space::horizontal(), top_actions].align_y(Alignment::Center),
        row![
            avatar,
            column![title_row, cat_badge].spacing(6).width(Length::Fill),
        ]
        .spacing(14)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    // 2. Credentials Section (clean stacked rows)
    let pw_strength = evaluate_strength(&entry.password);
    let (strength_color, strength_ratio) = strength_visual(pw_strength.tier, tokens);
    let displayed_pw: String = if reveal_password {
        entry.password.clone()
    } else if entry.password.is_empty() {
        "—".to_string()
    } else {
        "•".repeat(entry.password.chars().count().clamp(8, 22))
    };

    let pw_text = if reveal_password && entry.password.is_ascii() {
        txt(displayed_pw).size(sz(13.5)).font(mono)
    } else {
        txt(displayed_pw).size(sz(13.5))
    };

    let mut creds_section = column![
        row![
            icon(Icon::Key, 13.0, tokens.accent),
            t(lang, Key::CredentialsSection)
                .size(sz(11.5))
                .font(bold)
                .color(tokens.text_muted),
            space::horizontal(),
            kbd_hint("Ctrl+C", tokens),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if !entry.email.is_empty() {
        let copy_id = format!("detail:email:{service}");
        creds_section = creds_section.push(
            container(
                row![
                    icon(Icon::Mail, 14.0, tokens.text_muted),
                    column![
                        t(lang, Key::EmailLabel).size(11).color(tokens.text_muted),
                        txt_lang(&entry.email, lang).size(sz(13.5)),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    copy_btn_ghost(
                        &copy_id,
                        active_copied_id,
                        true,
                        Message::CopySecret {
                            label: format!("{display_name} email"),
                            value: entry.email.clone(),
                            copy_id: Some(copy_id.clone()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([9, 12]))
            .width(Length::Fill)
            .style(detail_row_style(tokens)),
        );
    }

    if !entry.username.is_empty() {
        let copy_id = format!("detail:user:{service}");
        creds_section = creds_section.push(
            container(
                row![
                    icon(Icon::User, 14.0, tokens.text_muted),
                    column![
                        t(lang, Key::UsernameLabel)
                            .size(11)
                            .color(tokens.text_muted),
                        txt_lang(&entry.username, lang).size(sz(13.5)),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    copy_btn_ghost(
                        &copy_id,
                        active_copied_id,
                        true,
                        Message::CopySecret {
                            label: format!("{display_name} username"),
                            value: entry.username.clone(),
                            copy_id: Some(copy_id.clone()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([9, 12]))
            .width(Length::Fill)
            .style(detail_row_style(tokens)),
        );
    }

    let pw_copy_id = format!("detail:pw:{service}");
    let pw_copied = active_copied_id == Some(pw_copy_id.as_str());
    creds_section = creds_section.push(
        container(
            column![
                row![
                    icon(Icon::Lock, 14.0, tokens.text_muted),
                    column![
                        t(lang, Key::Password).size(11).color(tokens.text_muted),
                        pw_text,
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    button(
                        row![
                            icon(
                                if reveal_password {
                                    Icon::EyeOff
                                } else {
                                    Icon::Eye
                                },
                                13.5,
                                tokens.text_muted,
                            ),
                            t(
                                lang,
                                if reveal_password {
                                    Key::Hide
                                } else {
                                    Key::Reveal
                                },
                            )
                            .size(11),
                        ]
                        .spacing(4)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::ToggleRevealPassword)
                    .padding(Padding::from([6, 8]))
                    .style(ghost_btn(tokens)),
                    button(
                        row![
                            icon(
                                if pw_copied { Icon::Check } else { Icon::Copy },
                                13.0,
                                if pw_copied {
                                    tokens.success
                                } else {
                                    tokens.accent_text
                                },
                            ),
                            t(
                                lang,
                                if pw_copied {
                                    Key::CopiedShort
                                } else {
                                    Key::Copy
                                },
                            )
                            .size(11)
                            .color(if pw_copied {
                                tokens.success
                            } else {
                                tokens.accent_text
                            }),
                        ]
                        .spacing(5)
                        .align_y(Alignment::Center),
                    )
                    .on_press(Message::CopySecret {
                        label: format!("{display_name} password"),
                        value: entry.password.clone(),
                        copy_id: Some(pw_copy_id),
                    })
                    .padding(Padding::from([6, 11]))
                    .style(if pw_copied {
                        crate::theme::copied_btn(tokens)
                    } else {
                        primary_btn(tokens)
                    }),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                row![
                    progress_bar(0.0..=1.0, strength_ratio)
                        .girth(3.0)
                        .style(progress_style(tokens, strength_color)),
                    txt(format!(
                        "{} · {:.0}b",
                        strength_tier_label(pw_strength.tier, lang),
                        pw_strength.entropy_bits
                    ))
                    .size(11)
                    .color(strength_color),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(Padding::from([10, 12]))
        .width(Length::Fill)
        .style(detail_row_style(tokens)),
    );

    // 3. 2FA & Recovery Section
    let mut sec_section = column![
        row![
            icon(Icon::ClockOtp, 13.0, tokens.accent),
            t(lang, Key::Security2faSection)
                .size(sz(11.5))
                .font(bold)
                .color(tokens.text_muted),
            space::horizontal(),
            kbd_hint("Ctrl+T", tokens),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(10);

    if !entry.totp_secret.trim().is_empty() {
        let totp_block: Element<'a, Message> =
            match totp::generate_totp_at(&entry.totp_secret, now_unix) {
                Ok(code) => {
                    let rem_f32 = totp_subsec_remaining(code.period, now_subsec);
                    let ratio = (rem_f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
                    let bar_color = totp_countdown_color(rem_f32, tokens);
                    let formatted = format_totp_code(&code.code);
                    let copy_id = format!("detail:totp:{service}");
                    container(
                        column![
                            row![
                                txt(formatted).size(26).font(mono).color(tokens.text),
                                badge(
                                    format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                                    bar_color,
                                ),
                                space::horizontal(),
                                copy_btn_secondary(
                                    &copy_id,
                                    active_copied_id,
                                    true,
                                    Message::CopySecret {
                                        label: format!("{display_name} 2FA"),
                                        value: code.code,
                                        copy_id: Some(copy_id.clone()),
                                    },
                                    lang,
                                    tokens,
                                ),
                            ]
                            .spacing(8)
                            .align_y(Alignment::Center),
                            progress_bar(0.0..=1.0, ratio)
                                .girth(3.5)
                                .style(progress_style(tokens, bar_color)),
                        ]
                        .spacing(8),
                    )
                    .padding(Padding::from([12, 14]))
                    .width(Length::Fill)
                    .style(detail_row_style(tokens))
                    .into()
                }
                Err(_) => t(lang, Key::InvalidSecret)
                    .size(12)
                    .color(tokens.danger)
                    .into(),
            };
        sec_section = sec_section.push(totp_block);
    }

    sec_section = sec_section.push(backup_codes_panel(
        &backup_codes_key,
        backup_codes,
        backup_codes_input,
        pending_confirm,
        active_copied_id,
        lang,
        tokens,
    ));

    let mut body = column![].spacing(16);
    if let Some(imp) = pending_import {
        body = body.push(import_preview_bar(imp, payload, lang, tokens));
    }
    body = body
        .push(header_section)
        .push(hairline(tokens))
        .push(creds_section)
        .push(hairline(tokens))
        .push(sec_section);

    // 4. Contact & Notes Section
    if !entry.phone.is_empty() || !entry.notes.is_empty() {
        let mut contact_section = column![
            row![
                icon(Icon::Notes, 13.0, tokens.accent),
                t(lang, Key::ContactNotesSection)
                    .size(sz(11.5))
                    .font(bold)
                    .color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        ]
        .spacing(8);

        if !entry.phone.is_empty() {
            let (country_opt, digits) = split_phone_dial_opt(&entry.phone);
            let (leading_icon, display_phone): (Element<'a, Message>, String) =
                match country_opt {
                    Some(country) if !digits.is_empty() => (
                        flag_icon(country.code, 22.0),
                        format!("{} {digits}", country.dial),
                    ),
                    _ => (
                        icon(Icon::Phone, 16.0, tokens.text_muted),
                        entry.phone.clone(),
                    ),
                };
            let copy_id = format!("detail:phone:{service}");
            contact_section = contact_section.push(
                container(
                    row![
                        leading_icon,
                        column![
                            t(lang, Key::Phone).size(11).color(tokens.text_muted),
                            txt(display_phone).size(sz(13.5)).font(mono),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        copy_btn_ghost(
                            &copy_id,
                            active_copied_id,
                            true,
                            Message::CopySecret {
                                label: format!("{display_name} phone"),
                                value: entry.phone.clone(),
                                copy_id: Some(copy_id.clone()),
                            },
                            lang,
                            tokens,
                        ),
                    ]
                    .spacing(10)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([9, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
        }

        if !entry.notes.is_empty() {
            contact_section = contact_section.push(
                container(
                    column![
                        t(lang, Key::Notes).size(11).color(tokens.text_muted),
                        txt_lang(entry.notes.as_str(), lang).size(sz(13.0)),
                    ]
                    .spacing(4),
                )
                .padding(Padding::from([10, 12]))
                .width(Length::Fill)
                .style(detail_row_style(tokens)),
            );
        }

        body = body.push(hairline(tokens)).push(contact_section);
    }

    // Subtle metadata footer
    let pretty_updated = format_timestamp_pretty(&entry.last_modified);
    if !pretty_updated.is_empty() {
        body = body.push(hairline(tokens)).push(
            txt(format!("{}: {pretty_updated}", tr(lang, Key::LastModified)))
                .size(sz(11.0))
                .color(tokens.text_muted),
        );
    }

    body.into()
}

fn backup_code_row<'a>(
    service: &str,
    idx: usize,
    code: String,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let code_txt = if code.is_ascii() {
        txt(code.clone())
            .size(12.5)
            .font(active_mono_font())
            .width(Length::Fill)
    } else {
        txt(code.clone()).size(12.5).width(Length::Fill)
    };
    let is_confirming = matches!(
        pending_confirm,
        Some(PendingConfirm::DeleteBackupCode(s, i)) if s == service && *i == idx
    );
    let copy_id = format!("bcode:{service}:{idx}");
    let mut r = row![
        code_txt,
        copy_btn_ghost(
            &copy_id,
            active_copied_id,
            false,
            Message::CopySecret {
                label: format!("{service} code"),
                value: code,
                copy_id: Some(copy_id.clone()),
            },
            lang,
            tokens,
        ),
        button(t(lang, Key::MarkUsed).size(10.5))
            .on_press(Message::UseBackupCode {
                service: service.to_string(),
                index: idx,
            })
            .padding(Padding::from([5, 8]))
            .style(secondary_btn(tokens)),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    if is_confirming {
        r = r
            .push(
                button(t(lang, Key::ConfirmDelete).size(10.5))
                    .on_press(Message::RemoveBackupCode {
                        service: service.to_string(),
                        index: idx,
                    })
                    .padding(Padding::from([4, 7]))
                    .style(ghost_danger_btn(tokens)),
            )
            .push(
                button(t(lang, Key::Cancel).size(10.5))
                    .on_press(Message::CancelConfirm)
                    .padding(Padding::from([4, 7]))
                    .style(ghost_btn(tokens)),
            );
    } else {
        r = r.push(
            button(icon(Icon::Trash, 12.0, tokens.danger))
                .on_press(Message::RequestConfirm(PendingConfirm::DeleteBackupCode(
                    service.to_string(),
                    idx,
                )))
                .padding(Padding::from([4, 5]))
                .style(ghost_danger_btn(tokens)),
        );
    }

    r.into()
}

fn backup_codes_panel<'a>(
    service: &str,
    codes: Vec<String>,
    codes_input: &'a str,
    pending_confirm: Option<&'a PendingConfirm>,
    active_copied_id: Option<&'a str>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let count = codes.len();
    let mut col = column![row![
        t(lang, Key::BackupCodes).size(12).color(tokens.text_muted),
        space::horizontal(),
        button(
            row![
                icon(Icon::Upload, 12.0, tokens.text_muted),
                t(lang, Key::ImportTxt).size(11),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .on_press(Message::PickBackupCodesTxt)
        .padding(Padding::from([3, 8]))
        .style(ghost_btn(tokens)),
        count_label(count.to_string(), tokens),
    ]
    .spacing(8)
    .align_y(Alignment::Center)]
    .spacing(8);

    if codes.is_empty() {
        col = col.push(t(lang, Key::NoBackupCodes).size(12).color(tokens.text_muted));
    } else {
        for (idx, code) in codes.into_iter().enumerate() {
            col = col.push(backup_code_row(
                service,
                idx,
                code,
                pending_confirm,
                active_copied_id,
                lang,
                tokens,
            ));
        }
    }

    col = col.push(
        row![
            input(tr(lang, Key::PasteCodesPlaceholder), codes_input, lang)
                .on_input(Message::BackupCodesInputChanged)
                .on_submit(Message::AddBackupCodes(service.to_string()))
                .padding(Padding::from([7, 10]))
                .style(input_style(tokens))
                .width(Length::Fill),
            button(t(lang, Key::AddCodes).size(11))
                .on_press(Message::AddBackupCodes(service.to_string()))
                .padding(Padding::from([7, 11]))
                .style(secondary_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    );

    col.into()
}

/// Clean Full-Height Inspector Editor (zero cramped nested cards — hairline-separated sections).
#[allow(clippy::too_many_arguments)]
fn editor_inspector<'a>(
    ed: &'a EditorState,
    payload: &'a VaultPayload,
    passgen: &'a PasswordGenConfig,
    reveal_editor_password: bool,
    cat_preview: Option<(&'a str, &'a str)>,
    now_unix: u64,
    strength_fill: f32,
    active_copied_id: Option<&'a str>,
    saving: bool,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let bold = active_ui_font_semibold();
    let title_key = if ed.original_service.is_some() {
        Key::EditLogin
    } else {
        Key::AddLogin
    };

    let email_invalid = !ed.email.trim().is_empty() && !vault::is_valid_email(&ed.email);
    let totp_invalid = !ed.totp_secret.trim().is_empty()
        && totp::generate_totp_at(&ed.totp_secret, now_unix).is_err();
    let strength = evaluate_strength(&ed.password);
    let (strength_color, strength_ratio) = strength_visual(strength.tier, tokens);

    let save_btn = if saving || email_invalid || totp_invalid || ed.service.trim().is_empty() {
        button(
            t(lang, if saving { Key::Saving } else { Key::Save })
                .size(13)
                .font(bold),
        )
        .padding(Padding::from([10, 20]))
        .style(primary_btn(tokens))
    } else {
        button(t(lang, Key::Save).size(13).font(bold))
            .on_press(Message::SaveEntry)
            .padding(Padding::from([10, 20]))
            .style(primary_btn(tokens))
    };

    let preview_name = if ed.service.trim().is_empty() {
        "N"
    } else {
        ed.service.trim()
    };
    let av_color = category_ink_color(
        if !ed.section.trim().is_empty() {
            resolved_category_color_with_preview(
                ed.section.trim(),
                payload.category_color(ed.section.trim()),
                cat_preview,
                tokens.accent,
            )
        } else {
            avatar_color_for_tokens(preview_name, tokens)
        },
        tokens,
    );
    let preview_avatar = service_avatar(
        preview_name,
        ed.icon.as_deref(),
        40.0,
        av_color,
        false,
        tokens,
    );

    let uncat_label = tr(lang, Key::Uncategorized).to_string();
    let mut cat_options: Vec<String> = Vec::new();
    for c in payload.all_categories() {
        if !cat_options.iter().any(|x| x.eq_ignore_ascii_case(&c)) {
            cat_options.push(c);
        }
    }
    if !ed.section.trim().is_empty()
        && !cat_options
            .iter()
            .any(|x| x.eq_ignore_ascii_case(ed.section.trim()))
    {
        cat_options.push(ed.section.trim().to_string());
    }
    // Keep Uncategorized at the very bottom, matching Sidebar & Bulk Move ordering
    cat_options.push(uncat_label.clone());
    let selected_cat = if ed.section.trim().is_empty() {
        uncat_label.clone()
    } else {
        ed.section.trim().to_string()
    };
    let uncat_for_cb = uncat_label;
    let cat_picker = pick_list(cat_options, Some(selected_cat), move |picked| {
        if picked == uncat_for_cb {
            Message::EditorSectionChanged(String::new())
        } else {
            Message::EditorSectionChanged(picked)
        }
    })
    .text_size(12.5)
    .text_shaping(text::Shaping::Advanced)
    .padding(Padding::from([10, 12]))
    .width(Length::Fill)
    .style(pick_list_style(tokens))
    .menu_style(menu_style(tokens));

    let fetch_btn_label = if ed.logo_fetching {
        Key::FetchingLogo
    } else {
        Key::FetchLogo
    };
    let can_fetch_logo =
        !ed.logo_fetching && (!ed.icon_input.trim().is_empty() || !ed.service.trim().is_empty());
    let mut fetch_logo_btn = button(
        row![
            icon(
                if ed.logo_fetching {
                    Icon::Refresh
                } else {
                    Icon::Globe
                },
                13.0,
                tokens.text_muted,
            ),
            t(lang, fetch_btn_label).size(11.5).font(bold),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 10]))
    .style(secondary_btn(tokens));
    if can_fetch_logo {
        fetch_logo_btn = fetch_logo_btn.on_press(Message::FetchEditorLogo);
    }

    let browse_icons_btn = button(
        row![
            icon(
                Icon::LayoutGrid,
                12.5,
                if ed.icon_picker_open {
                    tokens.accent
                } else {
                    tokens.text_muted
                },
            ),
            t(lang, Key::BrowseIcons).size(11.5).font(bold),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ToggleEditorIconPicker)
    .padding(Padding::from([8, 10]))
    .style(if ed.icon_picker_open {
        pill_btn_adaptive(tokens.accent, tokens)
    } else {
        secondary_btn(tokens)
    });

    let has_custom_icon = ed.icon.is_some() || !ed.icon_input.trim().is_empty();
    let mut clear_icon_btn = button(
        row![
            icon(
                if has_custom_icon {
                    Icon::Close
                } else {
                    Icon::Sparkles
                },
                11.5,
                if has_custom_icon {
                    tokens.text_muted
                } else {
                    tokens.accent
                },
            ),
            t(lang, Key::ClearAutoIcon).size(11.5),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([8, 9]))
    .style(if has_custom_icon {
        ghost_btn(tokens)
    } else {
        pill_btn_adaptive(tokens.accent, tokens)
    });
    if has_custom_icon {
        clear_icon_btn = clear_icon_btn.on_press(Message::EditorIconSelected(None));
    }

    let account_name_row = row![
        column![
            t(lang, Key::ServiceName).size(11).color(tokens.text_muted),
            input("Main, Work, Personal...", &ed.service, lang)
                .on_input(Message::EditorServiceChanged)
                .padding(Padding::from([10, 12]))
                .size(14)
                .style(input_style(tokens))
                .width(Length::Fill),
        ]
        .spacing(4)
        .width(Length::Fill),
        button(icon(
            if ed.starred {
                Icon::StarFilled
            } else {
                Icon::Star
            },
            17.0,
            if ed.starred {
                tokens.warning
            } else {
                tokens.text_muted
            },
        ))
        .on_press(Message::EditorStarredChanged(!ed.starred))
        .padding(Padding::from([8, 8]))
        .style(ghost_btn(tokens)),
    ]
    .spacing(8)
    .align_y(Alignment::End);

    let icon_platform_section = column![
        t(lang, Key::IconPlatformLabel)
            .size(11)
            .color(tokens.text_muted),
        row![
            preview_avatar,
            input(
                tr(lang, Key::IconPlatformPlaceholder),
                &ed.icon_input,
                lang,
            )
            .on_input(Message::EditorIconInputChanged)
            .padding(Padding::from([9, 12]))
            .size(13)
            .style(input_style(tokens))
            .width(Length::Fill),
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        row![fetch_logo_btn, browse_icons_btn, clear_icon_btn]
            .spacing(6)
            .align_y(Alignment::Center),
    ]
    .spacing(6);

    let mut service_section = column![account_name_row, icon_platform_section].spacing(10);

    if let Some(ref err) = ed.logo_fetch_error {
        service_section = service_section.push(txt(err).size(11).color(tokens.danger));
    }

    if ed.icon_picker_open {
        let is_auto = ed.icon.is_none();
        let auto_match = resolve_brand_icon(preview_name, None);
        let auto_label = if let Some(b) = auto_match {
            format!("{} ({})", tr(lang, Key::AutoIcon), b.label)
        } else {
            tr(lang, Key::AutoIcon).to_string()
        };

        let picker_header = row![
            t(lang, Key::PickIcon).size(12).font(bold),
            space::horizontal(),
            button(
                row![
                    icon(
                        if is_auto {
                            Icon::Check
                        } else {
                            Icon::Sparkles
                        },
                        11.0,
                        if is_auto {
                            tokens.accent
                        } else {
                            tokens.text_muted
                        },
                    ),
                    txt(auto_label).size(11),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .on_press(Message::EditorIconSelected(None))
            .padding(Padding::from([4, 9]))
            .style(if is_auto {
                pill_btn_adaptive(tokens.accent, tokens)
            } else {
                secondary_btn(tokens)
            }),
            button(icon(Icon::Close, 13.0, tokens.text_muted))
                .on_press(Message::ToggleEditorIconPicker)
                .padding(Padding::from([4, 6]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let search_row = row![
            icon(Icon::Search, 12.0, tokens.text_muted),
            input(
                tr(lang, Key::SearchIconsPlaceholder),
                &ed.icon_picker_query,
                lang
            )
            .on_input(Message::EditorIconQueryChanged)
            .padding(Padding::from([6, 8]))
            .size(12)
            .style(input_style(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center);

        let matches = search_brand_icons(&ed.icon_picker_query);
        let mut grid_col = column![].spacing(6);
        if matches.is_empty() {
            grid_col = grid_col.push(
                container(t(lang, Key::NoIconsMatch).size(11.5).color(tokens.text_muted))
                    .padding(Padding::from([10, 4])),
            );
        } else {
            for chunk in matches.chunks(4) {
                let mut r = row![].spacing(6);
                for &brand in chunk {
                    let selected_this = ed
                        .icon
                        .as_deref()
                        .map(|id| id.eq_ignore_ascii_case(brand.id))
                        .unwrap_or(false);
                    let tile = button(
                        column![
                            container(brand_svg(brand, 22.0, tokens))
                                .width(Length::Fixed(28.0))
                                .height(Length::Fixed(28.0))
                                .center_x(Length::Fixed(28.0))
                                .center_y(Length::Fixed(28.0))
                                .style(|_| container::Style {
                                    background: Some(Background::Color(Color::TRANSPARENT)),
                                    border: Border::default(),
                                    ..Default::default()
                                }),
                            txt(brand.label)
                                .size(9.5)
                                .color(if selected_this {
                                    tokens.text
                                } else {
                                    tokens.text_muted
                                }),
                        ]
                        .spacing(3)
                        .align_x(Alignment::Center),
                    )
                    .on_press(Message::EditorIconSelected(Some(brand.id.to_string())))
                    .width(Length::Fill)
                    .padding(Padding::from([6, 4]))
                    .style(move |_, status| {
                        let hovered =
                            matches!(status, button::Status::Hovered | button::Status::Pressed);
                        button::Style {
                            background: Some(Background::Color(if selected_this {
                                with_alpha(tokens.accent, 0.18)
                            } else if hovered {
                                with_alpha(tokens.text, 0.06)
                            } else {
                                with_alpha(tokens.surface, 0.55)
                            })),
                            border: Border {
                                color: if selected_this {
                                    tokens.accent
                                } else if hovered {
                                    with_alpha(tokens.accent, 0.55)
                                } else {
                                    tokens.border
                                },
                                width: if selected_this { 1.4 } else { 1.0 },
                                radius: 9.0.into(),
                            },
                            text_color: tokens.text,
                            ..Default::default()
                        }
                    });
                    r = r.push(tile);
                }
                for _ in chunk.len()..4 {
                    r = r.push(Space::new().width(Length::Fill));
                }
                grid_col = grid_col.push(r);
            }
        }

        let picker_box = container(
            column![
                picker_header,
                search_row,
                scrollable(grid_col)
                    .width(Length::Fill)
                    .height(Length::Fixed(196.0)),
            ]
            .spacing(8),
        )
        .padding(Padding::from([10, 12]))
        .width(Length::Fill)
        .style(popover_card_style(tokens));

        service_section = service_section.push(picker_box);
    }

    service_section = service_section
        .push(
            row![
                icon(Icon::Tag, 13.0, tokens.text_muted),
                t(lang, Key::CategoryLabel).size(11).color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .push(cat_picker)
        .push(
            row![
                input(
                    tr(lang, Key::NewCategoryPlaceholder),
                    &ed.new_category_input,
                    lang
                )
                .on_input(Message::EditorNewCategoryChanged)
                .on_submit(Message::EditorAddNewCategory)
                .padding(Padding::from([10, 12]))
                .style(input_style(tokens))
                .width(Length::Fill),
                button(
                    row![
                        icon(Icon::Plus, 12.0, tokens.text),
                        t(lang, Key::AddCategory).size(11.5).font(bold),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::EditorAddNewCategory)
                .padding(Padding::from([10, 13]))
                .style(secondary_btn(tokens)),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        );

    // Credentials
    let mut email_col = column![
        row![
            icon(Icon::Mail, 13.0, tokens.text_muted),
            t(lang, Key::EmailLabel).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        input("name@domain.tld", &ed.email, lang)
            .on_input(Message::EditorEmailChanged)
            .padding(Padding::from([10, 12]))
            .style(input_style(tokens)),
    ]
    .spacing(4)
    .align_x(lang.col_align());
    if email_invalid {
        email_col = email_col.push(t(lang, Key::ErrInvalidEmail).size(11).color(tokens.danger));
    }

    let username_col = column![
        row![
            icon(Icon::User, 13.0, tokens.text_muted),
            t(lang, Key::UsernameLabel)
                .size(11)
                .color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        input("@handle", &ed.username, lang)
            .on_input(Message::EditorUsernameChanged)
            .padding(Padding::from([10, 12]))
            .style(input_style(tokens)),
    ]
    .spacing(4)
    .align_x(lang.col_align());

    let mut creds_section = column![
        email_col,
        username_col,
        row![
            icon(Icon::Lock, 13.0, tokens.text_muted),
            t(lang, Key::Password).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            input("••••••••", &ed.password, lang)
                .on_input(Message::EditorPasswordChanged)
                .secure(!reveal_editor_password)
                .font(mono)
                .padding(Padding::from([10, 12]))
                .style(input_style(tokens))
                .width(Length::Fill),
            button(icon(
                if reveal_editor_password {
                    Icon::EyeOff
                } else {
                    Icon::Eye
                },
                14.0,
                tokens.text_muted,
            ))
            .on_press(Message::TogglePasswordVisibility(
                PasswordField::LoginEditor
            ))
            .padding(Padding::from([10, 11]))
            .style(ghost_btn(tokens)),
            button(icon(
                Icon::Key,
                14.0,
                if passgen.expanded_login {
                    tokens.accent_text
                } else {
                    tokens.text
                },
            ))
            .on_press(Message::TogglePassgenPanel { for_master: false })
            .padding(Padding::from([10, 12]))
            .style(if passgen.expanded_login {
                primary_btn(tokens)
            } else {
                secondary_btn(tokens)
            }),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .align_x(lang.col_align());

    if !ed.password.is_empty() {
        let smooth_ratio = if strength_fill > 0.01 {
            strength_fill
        } else {
            strength_ratio
        };
        creds_section = creds_section.push(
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

    if passgen.expanded_login {
        creds_section = creds_section.push(password_generator_panel(passgen, false, lang, tokens));
    }

    // 2FA / TOTP
    let mut totp_section = column![
        row![
            icon(Icon::ClockOtp, 13.0, tokens.text_muted),
            t(lang, Key::TotpSecret).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        input("JBSWY3DPEHPK3PXP", &ed.totp_secret, lang)
            .on_input(Message::EditorTotpChanged)
            .font(mono)
            .padding(Padding::from([10, 12]))
            .style(input_style(tokens)),
    ]
    .spacing(6)
    .align_x(lang.col_align());

    if !ed.totp_secret.trim().is_empty() {
        match totp::generate_totp_at(&ed.totp_secret, now_unix) {
            Ok(code) => {
                let bar_color = if code.remaining_secs <= 5 {
                    tokens.danger
                } else {
                    tokens.success
                };
                let copy_id = "editor:totp".to_string();
                let copy_label = if ed.service.trim().is_empty() {
                    "2FA".to_string()
                } else {
                    format!("{} 2FA", ed.service.trim())
                };
                let copy_msg = Message::CopySecret {
                    label: copy_label,
                    value: code.code.clone(),
                    copy_id: Some(copy_id.clone()),
                };
                let live_preview_btn = button(
                    row![
                        icon(Icon::Check, 13.0, tokens.success),
                        t(lang, Key::LivePreview).size(11).color(tokens.text_muted),
                        txt(format_totp_code(&code.code))
                            .size(16)
                            .font(mono)
                            .color(tokens.success),
                        badge(
                            format!("{}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)),
                            bar_color
                        ),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(copy_msg.clone())
                .padding(Padding::from([5, 8]))
                .style(ghost_btn(tokens));

                totp_section = totp_section.push(
                    row![
                        live_preview_btn,
                        space::horizontal(),
                        copy_btn_ghost(&copy_id, active_copied_id, true, copy_msg, lang, tokens),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                );
            }
            Err(_) => {
                totp_section =
                    totp_section.push(t(lang, Key::InvalidSecret).size(11).color(tokens.danger));
            }
        }
    }

    // Phone & Notes
    let trigger_content: Element<'a, Message> = if ed.phone_country.trim().is_empty() {
        row![
            icon(Icon::Globe, 15.0, tokens.text_muted),
            txt("—").size(12),
            icon(Icon::ChevronDown, 12.0, tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    } else {
        let active_country = *country_by_code(&ed.phone_country);
        row![
            flag_icon(active_country.code, 22.0),
            txt(format!("{} {}", active_country.code, active_country.dial)).size(12),
            icon(Icon::ChevronDown, 12.0, tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .into()
    };
    let country_trigger = button(trigger_content)
        .on_press(Message::TogglePhoneCountryPicker)
        .padding(Padding::from([10, 12]))
        .style(secondary_btn(tokens));

    let notes_editor = text_editor(&ed.notes_content)
        .placeholder(tr(lang, Key::Notes))
        .on_action(Message::EditorNotesAction)
        .height(Length::Fixed(104.0))
        .padding(12)
        .style(text_editor_style(tokens));

    let mut contact_section = column![
        row![
            icon(Icon::Phone, 13.0, tokens.text_muted),
            t(lang, Key::Phone).size(11).color(tokens.text_muted),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        row![
            country_trigger,
            input("123 456 7890", &ed.phone_digits, lang)
                .on_input(Message::EditorPhoneDigitsChanged)
                .font(mono)
                .padding(Padding::from([10, 12]))
                .style(input_style(tokens))
                .width(Length::Fill),
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8)
    .align_x(lang.col_align());

    if ed.phone_picker_open {
        let filtered = filter_countries(&ed.phone_country_query);
        let mut country_rows = column![].spacing(2);
        if ed.phone_country_query.trim().is_empty() {
            let no_cc_selected = ed.phone_country.trim().is_empty();
            let no_cc_label = match lang {
                Lang::En => "No country code",
                Lang::Ar => "بدون رمز دولة",
            };
            country_rows = country_rows.push(
                button(
                    row![
                        icon(Icon::Globe, 15.0, tokens.text_muted),
                        txt_lang(no_cc_label, lang).size(12).width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::EditorPhoneCountryChanged(String::new()))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(flat_row_btn(tokens, no_cc_selected)),
            );
        }
        for c in filtered {
            let selected = c.code.eq_ignore_ascii_case(&ed.phone_country);
            country_rows = country_rows.push(
                button(
                    row![
                        flag_icon(c.code, 20.0),
                        txt(c.to_string()).size(12).width(Length::Fill),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .on_press(Message::EditorPhoneCountryChanged(c.code.to_string()))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(flat_row_btn(tokens, selected)),
            );
        }

        let picker_popup = container(
            column![
                row![
                    icon(Icon::Search, 13.0, tokens.text_muted),
                    input(
                        tr(lang, Key::SearchCountryPlaceholder),
                        &ed.phone_country_query,
                        lang
                    )
                    .on_input(Message::EditorPhoneCountryQueryChanged)
                    .padding(Padding::from([6, 8]))
                    .style(input_style(tokens))
                    .width(Length::Fill),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
                scrollable(country_rows)
                    .width(Length::Fill)
                    .height(Length::Fixed(185.0)),
            ]
            .spacing(6),
        )
        .padding(Padding::from([8, 10]))
        .width(Length::Fill)
        .style(subtle_tile_style(tokens));

        contact_section = contact_section.push(picker_popup);
    }

    contact_section = contact_section
        .push(
            row![
                icon(Icon::Notes, 13.0, tokens.text_muted),
                t(lang, Key::Notes).size(11).color(tokens.text_muted),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .push(notes_editor);

    column![
        row![
            t(lang, title_key).size(sz(17.0)).font(bold),
            space::horizontal(),
            button(t(lang, Key::Cancel).size(12))
                .on_press(Message::CancelEdit)
                .padding(Padding::from([6, 10]))
                .style(ghost_btn(tokens)),
            button(icon(Icon::Close, 14.0, tokens.text_muted))
                .on_press(Message::CancelEdit)
                .padding(Padding::from([6, 7]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
        hairline(tokens),
        service_section,
        hairline(tokens),
        creds_section,
        hairline(tokens),
        totp_section,
        hairline(tokens),
        contact_section,
        hairline(tokens),
        row![space::horizontal(), save_btn].align_y(Alignment::Center),
    ]
    .spacing(12)
    .into()
}

/// Full-Width Responsive Multi-Column 2FA / TOTP & Backup Codes Workspace.
#[allow(clippy::too_many_arguments)]
pub fn totp_view<'a>(
    payload: &'a VaultPayload,
    sub_tab: TotpSubTab,
    search_query: &'a str,
    cat_preview: Option<(&'a str, &'a str)>,
    now_unix: u64,
    now_subsec: f64,
    active_copied_id: Option<&'a str>,
    slide_offset: f32,
    workspace_width: f32,
    backup_codes_service: &'a str,
    backup_codes_input: &'a str,
    attach_targets: &'a HashMap<String, String>,
    pending_import: Option<&'a PendingCodesImport>,
    pending_confirm: Option<&'a PendingConfirm>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let q = search_query.trim().to_lowercase();
    let mut totp_entries: Vec<(&String, &VaultEntry)> = payload
        .vault
        .iter()
        .filter(|(id, e)| {
            let disp = e.display_name(id);
            !e.totp_secret.trim().is_empty()
                && (q.is_empty()
                    || disp.to_lowercase().contains(&q)
                    || e.email.to_lowercase().contains(&q)
                    || e.username.to_lowercase().contains(&q))
        })
        .collect();
    totp_entries.sort_by(|a, b| vault::compare_login_entries(a.0, a.1, b.0, b.1));

    let all_groups: Vec<(String, Vec<String>, Option<String>)> = payload
        .all_backup_code_groups()
        .into_iter()
        .filter(|(group_key, _, matched)| {
            let disp = matched
                .as_deref()
                .map(|m| payload.login_display_name(m))
                .unwrap_or(group_key.as_str());
            q.is_empty()
                || group_key.to_lowercase().contains(&q)
                || disp.to_lowercase().contains(&q)
        })
        .collect();

    let mut content = column![].spacing(14).width(Length::Fill);

    if let Some(imp) = pending_import {
        content = content.push(import_preview_bar(imp, payload, lang, tokens));
    }

    match sub_tab {
        TotpSubTab::Live2fa => {
            if totp_entries.is_empty() {
                content = content.push(empty_state_card(
                    Icon::ClockOtp,
                    tr(lang, Key::NoTotpEntries),
                    tr(lang, Key::EmptyTotpHint),
                    None,
                    tokens,
                ));
            } else {
                let cols = grid_columns_for_width((workspace_width - 48.0).max(320.0));
                for chunk in totp_entries.chunks(cols) {
                    let mut grid_row = row![].spacing(12).width(Length::Fill);
                    for (svc, entry) in chunk {
                        grid_row = grid_row.push(totp_tile(
                            svc,
                            entry,
                            payload,
                            cat_preview,
                            now_unix,
                            now_subsec,
                            active_copied_id,
                            pending_confirm,
                            lang,
                            tokens,
                        ));
                    }
                    for _ in chunk.len()..cols {
                        grid_row = grid_row.push(Space::new().width(Length::Fill));
                    }
                    content = content.push(grid_row);
                }
            }
        }
        TotpSubTab::BackupCodes => {
            let mut codes_section = column![
                container(
                    row![
                        input(tr(lang, Key::ServiceName), backup_codes_service, lang)
                            .on_input(Message::TotpCodesServiceChanged)
                            .on_submit(Message::AddBackupCodesFromTotpTab)
                            .padding(Padding::from([8, 10]))
                            .style(input_style(tokens))
                            .width(Length::Fixed(200.0)),
                        input(tr(lang, Key::PasteCodesPlaceholder), backup_codes_input, lang)
                            .on_input(Message::BackupCodesInputChanged)
                            .on_submit(Message::AddBackupCodesFromTotpTab)
                            .padding(Padding::from([8, 10]))
                            .style(input_style(tokens))
                            .width(Length::Fill),
                        button(t(lang, Key::AddCodes).size(12))
                            .on_press(Message::AddBackupCodesFromTotpTab)
                            .padding(Padding::from([8, 14]))
                            .style(primary_btn(tokens)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                )
                .padding(Padding::from([12, 14]))
                .width(Length::Fill)
                .style(glass_card_style(tokens)),
            ]
            .spacing(12);

            if all_groups.is_empty() {
                codes_section = codes_section.push(empty_state_card(
                    Icon::ClockOtp,
                    tr(lang, Key::NoBackupCodes),
                    tr(lang, Key::EmptyTotpHint),
                    None,
                    tokens,
                ));
            } else {
                let all_logins = account_pick_options(payload);

                let cols = if workspace_width >= 960.0 { 2 } else { 1 };
                for chunk in all_groups.chunks(cols) {
                    let mut group_row = row![].spacing(12).width(Length::Fill);
                    for (group_key, codes, matched_login) in chunk {
                        let count_str = codes.len().to_string();
                        let group_title = matched_login
                            .as_deref()
                            .map(|id| payload.login_display_name(id).to_string())
                            .unwrap_or_else(|| group_key.clone());
                        let mut hdr = row![txt_lang(group_title.clone(), lang)
                            .size(sz(14.5))
                            .font(active_ui_font_semibold())]
                        .spacing(8)
                        .align_y(Alignment::Center);

                        match matched_login {
                            Some(login_id) => {
                                let linked_disp = payload.login_display_name(login_id);
                                if !linked_disp.eq_ignore_ascii_case(group_key)
                                    && !group_key.starts_with("LOGIN_")
                                {
                                    hdr = hdr.push(
                                        container(
                                            row![
                                                icon(Icon::LinkArrow, 11.0, tokens.accent),
                                                txt(group_key.clone())
                                                    .size(11)
                                                    .color(tokens.accent),
                                            ]
                                            .spacing(4)
                                            .align_y(Alignment::Center),
                                        )
                                        .padding(Padding::from([2, 8]))
                                        .style(crate::theme::pill_style(tokens.accent)),
                                    );
                                }
                            }
                            None => {
                                hdr = hdr.push(badge(tr(lang, Key::Unmatched), tokens.warning));
                            }
                        }

                        hdr = hdr.push(space::horizontal());

                        if matched_login.is_none() && !all_logins.is_empty() {
                            let picked_id = attach_targets.get(group_key).cloned();
                            let picked_opt = picked_id
                                .as_deref()
                                .and_then(|pid| all_logins.iter().find(|o| o.id == pid).cloned());
                            let g_for_pick = group_key.clone();
                            let picker = pick_list(
                                all_logins.clone(),
                                picked_opt,
                                move |target_opt| Message::BackupGroupAttachTargetChanged {
                                    group: g_for_pick.clone(),
                                    target: target_opt.id,
                                },
                            )
                            .placeholder(tr(lang, Key::AttachToLogin))
                            .text_size(11)
                            .text_shaping(text::Shaping::Advanced)
                            .padding(Padding::from([5, 8]))
                            .width(Length::Fixed(155.0))
                            .style(pick_list_style(tokens))
                            .menu_style(menu_style(tokens));

                            let mut attach_btn = button(t(lang, Key::Attach).size(11))
                                .padding(Padding::from([5, 10]))
                                .style(secondary_btn(tokens));
                            if let Some(target_login) = picked_id {
                                attach_btn = attach_btn.on_press(Message::AttachBackupGroup {
                                    from_key: group_key.clone(),
                                    to_login: target_login,
                                });
                            }
                            hdr = hdr.push(picker).push(attach_btn);
                        }

                        hdr = hdr.push(count_label(count_str, tokens));

                        let mut svc_col = column![hdr, hairline(tokens)].spacing(8);
                        for (idx, code) in codes.iter().enumerate() {
                            svc_col = svc_col.push(backup_code_row(
                                group_key,
                                idx,
                                code.clone(),
                                pending_confirm,
                                active_copied_id,
                                lang,
                                tokens,
                            ));
                        }
                        group_row = group_row.push(
                            container(svc_col)
                                .padding(Padding::from([14, 16]))
                                .width(Length::Fill)
                                .style(glass_card_style(tokens)),
                        );
                    }
                    for _ in chunk.len()..cols {
                        group_row = group_row.push(Space::new().width(Length::Fill));
                    }
                    codes_section = codes_section.push(group_row);
                }
            }
            content = content.push(codes_section);
        }
    }

    scrollable(full_width_sheet(content, slide_offset))
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

#[allow(clippy::too_many_arguments)]
fn totp_tile<'a>(
    service: &'a str,
    entry: &'a VaultEntry,
    payload: &'a VaultPayload,
    cat_preview: Option<(&'a str, &'a str)>,
    now_unix: u64,
    now_subsec: f64,
    active_copied_id: Option<&'a str>,
    pending_confirm: Option<&'a PendingConfirm>,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let mono = active_mono_font();
    let bold = active_ui_font_semibold();
    let display_name = entry.display_name(service);
    let av_color = category_ink_color(
        entry_accent_color(display_name, entry, payload, cat_preview, tokens),
        tokens,
    );
    let avatar = service_avatar(
        display_name,
        entry.icon.as_deref(),
        34.0,
        av_color,
        false,
        tokens,
    );

    let is_confirming_remove = matches!(
        pending_confirm,
        Some(PendingConfirm::RemoveTotp(s)) if s == service
    );

    let action_cluster: Element<'a, Message> = if is_confirming_remove {
        row![
            button(t(lang, Key::Remove).size(11).font(bold))
                .on_press(Message::RemoveTotpFromEntry(service.to_string()))
                .padding(Padding::from([4, 9]))
                .style(ghost_danger_btn(tokens)),
            button(t(lang, Key::Cancel).size(11))
                .on_press(Message::CancelConfirm)
                .padding(Padding::from([4, 8]))
                .style(ghost_btn(tokens)),
        ]
        .spacing(4)
        .align_y(Alignment::Center)
        .into()
    } else {
        row![
            button(icon(Icon::Edit, 13.0, tokens.text_muted))
                .on_press(Message::EditEntryFromTotp(service.to_string()))
                .padding(Padding::from([5, 6]))
                .style(ghost_btn(tokens)),
            button(icon(Icon::Trash, 13.0, tokens.text_muted))
                .on_press(Message::RequestConfirm(PendingConfirm::RemoveTotp(
                    service.to_string(),
                )))
                .padding(Padding::from([5, 6]))
                .style(ghost_danger_btn(tokens)),
        ]
        .spacing(3)
        .align_y(Alignment::Center)
        .into()
    };

    match totp::generate_totp_at(&entry.totp_secret, now_unix) {
        Ok(code) => {
            let rem_f32 = totp_subsec_remaining(code.period, now_subsec);
            let ratio = (rem_f32 / code.period.max(1) as f32).clamp(0.0, 1.0);
            let bar_color = totp_countdown_color(rem_f32, tokens);
            let formatted = format_totp_code(&code.code);
            let email = if !entry.email.is_empty() {
                entry.email.as_str()
            } else if !entry.username.is_empty() {
                entry.username.as_str()
            } else {
                "—"
            };
            let copy_id = format!("totp:{service}");

            let mut footer = row![].spacing(6).align_y(Alignment::Center);
            let sec = entry.section.trim();
            if !sec.is_empty() {
                let cat_c = resolved_category_color_with_preview(
                    sec,
                    payload.category_color(sec),
                    cat_preview,
                    tokens.accent,
                );
                footer = footer.push(category_pill(
                    sec.to_string(),
                    cat_c,
                    payload.is_category_pinned(sec),
                    tokens,
                ));
            }
            footer = footer.push(space::horizontal()).push(action_cluster);

            let card_col = column![
                row![
                    avatar,
                    column![
                        ellipsis_text(display_name).size(sz(14.0)).font(bold),
                        ellipsis_text(email)
                            .size(sz(11.0))
                            .color(tokens.text_muted),
                    ]
                    .spacing(2)
                    .width(Length::Fill),
                    txt(format!("{:02}{}", code.remaining_secs, tr(lang, Key::SecondsLeft)))
                        .size(12)
                        .font(mono)
                        .color(bar_color),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                row![
                    txt(formatted).size(26).font(mono).color(tokens.text),
                    space::horizontal(),
                    copy_btn_secondary(
                        &copy_id,
                        active_copied_id,
                        true,
                        Message::CopySecret {
                            label: format!("{display_name} 2FA"),
                            value: code.code,
                            copy_id: Some(copy_id.clone()),
                        },
                        lang,
                        tokens,
                    ),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
                progress_bar(0.0..=1.0, ratio)
                    .girth(3.5)
                    .style(progress_style(tokens, bar_color)),
                footer,
            ]
            .spacing(10);

            container(card_col)
                .padding(Padding::from([14, 16]))
                .width(Length::Fill)
                .style(glass_card_style(tokens))
                .into()
        }
        Err(_) => container(
            column![
                row![
                    avatar,
                    ellipsis_text(display_name)
                        .size(14.0)
                        .font(bold)
                        .width(Length::Fill),
                    t(lang, Key::InvalidSecret).size(11).color(tokens.danger),
                ]
                .spacing(10)
                .align_y(Alignment::Center),
                row![space::horizontal(), action_cluster].align_y(Alignment::Center),
            ]
            .spacing(8),
        )
        .padding(Padding::from([12, 14]))
        .width(Length::Fill)
        .style(glass_card_style(tokens))
        .into(),
    }
}

pub fn strength_tier_label(tier: StrengthTier, lang: Lang) -> &'static str {
    let key = match tier {
        StrengthTier::VeryWeak => Key::StrengthVeryWeak,
        StrengthTier::Weak => Key::StrengthWeak,
        StrengthTier::Fair => Key::StrengthFair,
        StrengthTier::Strong => Key::StrengthStrong,
        StrengthTier::VeryStrong => Key::StrengthVeryStrong,
    };
    tr(lang, key)
}

pub fn strength_visual(tier: StrengthTier, tokens: ThemeTokens) -> (Color, f32) {
    match tier {
        StrengthTier::VeryWeak => (tokens.danger, 0.18),
        StrengthTier::Weak => (tokens.danger, 0.36),
        StrengthTier::Fair => (tokens.warning, 0.58),
        StrengthTier::Strong => (tokens.success, 0.80),
        StrengthTier::VeryStrong => (tokens.success, 1.0),
    }
}
