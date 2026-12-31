use std::cell::RefCell;

use iced::widget::canvas::{self, gradient, Canvas, Geometry, Path, Stroke};
use iced::{mouse, Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

use crate::theme::{color_lerp, relative_luma, ThemeTokens};

/// Which palette slot the interactive Color Studio is currently editing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ColorStudioTarget {
    #[default]
    Accent,
    AccentEnd,
    Background,
    Surface,
    Text,
}

impl ColorStudioTarget {
    pub const BASE_TARGETS: [ColorStudioTarget; 4] = [
        Self::Accent,
        Self::Background,
        Self::Surface,
        Self::Text,
    ];

    pub const GRADIENT_TARGETS: [ColorStudioTarget; 5] = [
        Self::Accent,
        Self::AccentEnd,
        Self::Background,
        Self::Surface,
        Self::Text,
    ];
}

/// Curated 1-click tasteful gradient presets `(label, start_hex, end_hex)`.
pub const GRADIENT_PRESETS: &[(&str, &str, &str)] = &[
    ("Indigo", "#6366F1", "#06B6D4"),
    ("Aurora", "#8B5CF6", "#EC4899"),
    ("Emerald", "#10B981", "#06B6D4"),
    ("Solar", "#F59E0B", "#EF4444"),
    ("Silver", "#FFFFFF", "#94A3B8"),
];

/// Generate a cohesive, contrast-safe `(primary_accent, secondary_gradient_stop)` pair from `seed`.
pub fn random_harmonious_accent(is_light: bool, seed: u64) -> (Color, Color) {
    let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;

    let h1 = ((z & 0xFFFF) as f32 / 65535.0) * 360.0;
    let delta = 28.0 + (((z >> 16) & 0xFF) as f32 / 255.0) * 36.0;
    let h2 = (h1 + delta).rem_euclid(360.0);
    let sat_jitter = (((z >> 24) & 0xFF) as f32 / 255.0) * 0.22;

    if is_light {
        let s1 = (0.64 + sat_jitter).clamp(0.58, 0.88);
        let v1 = 0.62;
        let s2 = (s1 * 0.94).clamp(0.52, 0.86);
        let v2 = 0.56;
        (hsv_to_rgb(h1, s1, v1), hsv_to_rgb(h2, s2, v2))
    } else {
        let s1 = (0.58 + sat_jitter).clamp(0.54, 0.84);
        let v1 = 0.94;
        let s2 = (s1 * 0.96).clamp(0.50, 0.84);
        let v2 = 0.88;
        (hsv_to_rgb(h1, s1, v1), hsv_to_rgb(h2, s2, v2))
    }
}

/// Convert HSV (`h`: `0..360`, `s`: `0..=1`, `v`: `0..=1`) to RGB `Color`.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> Color {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);
    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;
    let (r1, g1, b1) = if h < 60.0 {
        (c, x, 0.0)
    } else if h < 120.0 {
        (x, c, 0.0)
    } else if h < 180.0 {
        (0.0, c, x)
    } else if h < 240.0 {
        (0.0, x, c)
    } else if h < 300.0 {
        (x, 0.0, c)
    } else {
        (c, 0.0, x)
    };
    Color::from_rgb(
        (r1 + m).clamp(0.0, 1.0),
        (g1 + m).clamp(0.0, 1.0),
        (b1 + m).clamp(0.0, 1.0),
    )
}

/// Convert RGB `Color` to HSV (`h`: `0..360`, `s`: `0..=1`, `v`: `0..=1`).
pub fn rgb_to_hsv(c: Color) -> (f32, f32, f32) {
    let r = c.r.clamp(0.0, 1.0);
    let g = c.g.clamp(0.0, 1.0);
    let b = c.b.clamp(0.0, 1.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;

    let h = if delta < 1e-6 {
        0.0
    } else if (max - r).abs() < 1e-6 {
        60.0 * (((g - b) / delta).rem_euclid(6.0))
    } else if (max - g).abs() < 1e-6 {
        60.0 * (((b - r) / delta) + 2.0)
    } else {
        60.0 * (((r - g) / delta) + 4.0)
    };
    let s = if max < 1e-6 { 0.0 } else { delta / max };
    (h.rem_euclid(360.0), s.clamp(0.0, 1.0), max.clamp(0.0, 1.0))
}

/// Format an RGB `Color` as uppercase `#RRGGBB`.
pub fn color_to_hex(c: Color) -> String {
    let r = (c.r.clamp(0.0, 1.0) * 255.0).round() as u8;
    let g = (c.g.clamp(0.0, 1.0) * 255.0).round() as u8;
    let b = (c.b.clamp(0.0, 1.0) * 255.0).round() as u8;
    format!("#{r:02X}{g:02X}{b:02X}")
}

/// Generate a cohesive, high-contrast `(bg_hex, surface_hex, text_hex)` palette harmonized
/// directly from an accent color in either dark or light mode.
pub fn harmonize_palette_from_accent(accent: Color, is_light: bool) -> (String, String, String) {
    let (h, s, _v) = rgb_to_hsv(accent);
    if is_light {
        let bg = hsv_to_rgb(h, (s * 0.10).clamp(0.02, 0.10), 0.97);
        let surface = hsv_to_rgb(h, (s * 0.04).clamp(0.0, 0.04), 1.0);
        let text = hsv_to_rgb(h, (s * 0.28).clamp(0.08, 0.26), 0.12);
        (color_to_hex(bg), color_to_hex(surface), color_to_hex(text))
    } else {
        let bg = hsv_to_rgb(h, (s * 0.36).clamp(0.10, 0.34), 0.11);
        let surface = hsv_to_rgb(h, (s * 0.32).clamp(0.10, 0.30), 0.17);
        let text = hsv_to_rgb(h, (s * 0.08).clamp(0.02, 0.08), 0.96);
        (color_to_hex(bg), color_to_hex(surface), color_to_hex(text))
    }
}

/// Interactive 2D Saturation × Brightness GPU-rendered Canvas widget (default height `168px`).
pub fn sv_picker<'a, Message: Clone + 'a>(
    hue: f32,
    sat: f32,
    val: f32,
    tokens: ThemeTokens,
    on_change: impl Fn(f32, f32) -> Message + 'a,
    on_release: Message,
) -> Element<'a, Message> {
    sv_picker_sized(hue, sat, val, 168.0, tokens, on_change, on_release)
}

/// Interactive 2D Saturation × Brightness GPU-rendered Canvas widget with custom height.
pub fn sv_picker_sized<'a, Message: Clone + 'a>(
    hue: f32,
    sat: f32,
    val: f32,
    height: f32,
    tokens: ThemeTokens,
    on_change: impl Fn(f32, f32) -> Message + 'a,
    on_release: Message,
) -> Element<'a, Message> {
    Canvas::new(SvProgram {
        hue,
        sat,
        val,
        border_color: tokens.border,
        on_change: Box::new(on_change),
        on_release,
    })
    .width(Length::Fill)
    .height(Length::Fixed(height))
    .into()
}

struct SvProgram<'a, Message> {
    hue: f32,
    sat: f32,
    val: f32,
    border_color: Color,
    on_change: Box<dyn Fn(f32, f32) -> Message + 'a>,
    on_release: Message,
}

#[derive(PartialEq, Eq)]
struct SvCacheKey {
    w: u32,
    h: u32,
    hue: u32,
    sat: u32,
    val: u32,
    border: [u8; 4],
}

#[derive(PartialEq, Eq)]
struct HueCacheKey {
    w: u32,
    h: u32,
    hue: u32,
    border: [u8; 4],
}

#[derive(Default)]
struct SvCanvasState {
    dragging: bool,
    cache_state: RefCell<SvCacheInner>,
}

#[derive(Default)]
struct SvCacheInner {
    key: Option<SvCacheKey>,
    cache: canvas::Cache,
}

#[derive(Default)]
struct HueCanvasState {
    dragging: bool,
    cache_state: RefCell<HueCacheInner>,
}

#[derive(Default)]
struct HueCacheInner {
    key: Option<HueCacheKey>,
    cache: canvas::Cache,
}

fn c_key(c: Color) -> [u8; 4] {
    [
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8,
        (c.a * 255.0).round() as u8,
    ]
}

impl<'a, Message: Clone + 'a> canvas::Program<Message> for SvProgram<'a, Message> {
    type State = SvCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.dragging = true;
                    let s = (pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0);
                    let v = 1.0 - (pos.y / bounds.height.max(1.0)).clamp(0.0, 1.0);
                    return Some(canvas::Action::publish((self.on_change)(s, v)).and_capture());
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                if let Some(abs) = cursor.position() {
                    let s = ((abs.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0);
                    let v = 1.0 - ((abs.y - bounds.y) / bounds.height.max(1.0)).clamp(0.0, 1.0);
                    return Some(canvas::Action::publish((self.on_change)(s, v)).and_capture());
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging =>
            {
                state.dragging = false;
                return Some(canvas::Action::publish(self.on_release.clone()).and_capture());
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let key = SvCacheKey {
            w: bounds.width.to_bits(),
            h: bounds.height.to_bits(),
            hue: self.hue.to_bits(),
            sat: self.sat.to_bits(),
            val: self.val.to_bits(),
            border: c_key(self.border_color),
        };
        let mut inner = state.cache_state.borrow_mut();
        if inner.key.as_ref() != Some(&key) {
            inner.cache.clear();
            inner.key = Some(key);
        }
        let geom = inner.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;
            let pure_hue = hsv_to_rgb(self.hue, 1.0, 1.0);

            const ROWS: usize = 32;
            let row_h = h / ROWS as f32;
            for i in 0..ROWS {
                let v = 1.0 - (i as f32 + 0.5) / ROWS as f32;
                let left = color_lerp(Color::BLACK, Color::WHITE, v);
                let right = color_lerp(Color::BLACK, pure_hue, v);
                let y = i as f32 * row_h;
                let grad = gradient::Linear::new(Point::new(0.0, y), Point::new(w, y))
                    .add_stop(0.0, left)
                    .add_stop(1.0, right);
                frame.fill_rectangle(Point::new(0.0, y), Size::new(w, row_h + 0.8), grad);
            }

            frame.stroke(
                &Path::rectangle(
                    Point::new(0.5, 0.5),
                    Size::new((w - 1.0).max(1.0), (h - 1.0).max(1.0)),
                ),
                Stroke::default().with_color(self.border_color).with_width(1.2),
            );

            let cx = (self.sat.clamp(0.0, 1.0) * w).clamp(6.0, (w - 6.0).max(6.0));
            let cy = ((1.0 - self.val.clamp(0.0, 1.0)) * h).clamp(6.0, (h - 6.0).max(6.0));
            let current = hsv_to_rgb(self.hue, self.sat, self.val);
            let center = Point::new(cx, cy);

            frame.fill(&Path::circle(center, 7.5), current);
            frame.stroke(
                &Path::circle(center, 8.0),
                Stroke::default().with_color(Color::WHITE).with_width(2.2),
            );
            frame.stroke(
                &Path::circle(center, 9.6),
                Stroke::default()
                    .with_color(Color::from_rgba(0.0, 0.0, 0.0, 0.55))
                    .with_width(1.2),
            );
        });
        vec![geom]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging || cursor.is_over(bounds) {
            mouse::Interaction::Crosshair
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Interactive GPU-rendered Hue rainbow strip (`0°..360°`, default height `24px`).
pub fn hue_bar<'a, Message: Clone + 'a>(
    hue: f32,
    tokens: ThemeTokens,
    on_change: impl Fn(f32) -> Message + 'a,
    on_release: Message,
) -> Element<'a, Message> {
    hue_bar_sized(hue, 24.0, tokens, on_change, on_release)
}

/// Interactive GPU-rendered Hue rainbow strip (`0°..360°`) with custom height.
pub fn hue_bar_sized<'a, Message: Clone + 'a>(
    hue: f32,
    height: f32,
    tokens: ThemeTokens,
    on_change: impl Fn(f32) -> Message + 'a,
    on_release: Message,
) -> Element<'a, Message> {
    Canvas::new(HueProgram {
        hue,
        border_color: tokens.border,
        on_change: Box::new(on_change),
        on_release,
    })
    .width(Length::Fill)
    .height(Length::Fixed(height))
    .into()
}

struct HueProgram<'a, Message> {
    hue: f32,
    border_color: Color,
    on_change: Box<dyn Fn(f32) -> Message + 'a>,
    on_release: Message,
}

impl<'a, Message: Clone + 'a> canvas::Program<Message> for HueProgram<'a, Message> {
    type State = HueCanvasState;

    fn update(
        &self,
        state: &mut Self::State,
        event: &canvas::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<canvas::Action<Message>> {
        match event {
            canvas::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(pos) = cursor.position_in(bounds) {
                    state.dragging = true;
                    let h = ((pos.x / bounds.width.max(1.0)).clamp(0.0, 1.0)) * 359.5;
                    return Some(canvas::Action::publish((self.on_change)(h)).and_capture());
                }
            }
            canvas::Event::Mouse(mouse::Event::CursorMoved { .. }) if state.dragging => {
                if let Some(abs) = cursor.position() {
                    let h = (((abs.x - bounds.x) / bounds.width.max(1.0)).clamp(0.0, 1.0)) * 359.5;
                    return Some(canvas::Action::publish((self.on_change)(h)).and_capture());
                }
            }
            canvas::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
                if state.dragging =>
            {
                state.dragging = false;
                return Some(canvas::Action::publish(self.on_release.clone()).and_capture());
            }
            _ => {}
        }
        None
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let key = HueCacheKey {
            w: bounds.width.to_bits(),
            h: bounds.height.to_bits(),
            hue: self.hue.to_bits(),
            border: c_key(self.border_color),
        };
        let mut inner = state.cache_state.borrow_mut();
        if inner.key.as_ref() != Some(&key) {
            inner.cache.clear();
            inner.key = Some(key);
        }
        let geom = inner.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;
            let track_y = 4.0;
            let track_h = (h - 8.0).max(8.0);

            let rainbow = gradient::Linear::new(Point::new(0.0, 0.0), Point::new(w, 0.0))
                .add_stop(0.0 / 6.0, hsv_to_rgb(0.0, 1.0, 1.0))
                .add_stop(1.0 / 6.0, hsv_to_rgb(60.0, 1.0, 1.0))
                .add_stop(2.0 / 6.0, hsv_to_rgb(120.0, 1.0, 1.0))
                .add_stop(3.0 / 6.0, hsv_to_rgb(180.0, 1.0, 1.0))
                .add_stop(4.0 / 6.0, hsv_to_rgb(240.0, 1.0, 1.0))
                .add_stop(5.0 / 6.0, hsv_to_rgb(300.0, 1.0, 1.0))
                .add_stop(1.0, hsv_to_rgb(0.0, 1.0, 1.0));

            let bar_path = Path::rounded_rectangle(
                Point::new(0.0, track_y),
                Size::new(w, track_h),
                (track_h * 0.5).into(),
            );
            frame.fill(&bar_path, rainbow);
            frame.stroke(
                &bar_path,
                Stroke::default().with_color(self.border_color).with_width(1.0),
            );

            let thumb_x = ((self.hue.rem_euclid(360.0) / 360.0) * w).clamp(9.0, (w - 9.0).max(9.0));
            let center = Point::new(thumb_x, h * 0.5);
            let hue_color = hsv_to_rgb(self.hue, 1.0, 1.0);
            let ring_outer = if relative_luma(hue_color) > 0.65 {
                Color::from_rgba(0.0, 0.0, 0.0, 0.65)
            } else {
                Color::from_rgba(0.0, 0.0, 0.0, 0.45)
            };

            frame.fill(&Path::circle(center, 8.0), hue_color);
            frame.stroke(
                &Path::circle(center, 8.2),
                Stroke::default().with_color(Color::WHITE).with_width(2.2),
            );
            frame.stroke(
                &Path::circle(center, 9.6),
                Stroke::default().with_color(ring_outer).with_width(1.0),
            );
        });
        vec![geom]
    }

    fn mouse_interaction(
        &self,
        state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if state.dragging || cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::parse_hex_color;

    #[test]
    fn hsv_rgb_roundtrip_and_hex_formatting() {
        let samples = [
            Color::from_rgb(1.0, 0.0, 0.0),
            Color::from_rgb(0.0, 1.0, 0.0),
            Color::from_rgb(0.0, 0.0, 1.0),
            Color::from_rgb(0.545, 0.486, 1.0), // Obsidian violet
            Color::from_rgb(0.20, 0.82, 0.60),  // Emerald
            Color::from_rgb(0.0, 0.0, 0.0),
            Color::from_rgb(1.0, 1.0, 1.0),
        ];

        for c in samples {
            let (h, s, v) = rgb_to_hsv(c);
            let back = hsv_to_rgb(h, s, v);
            assert!((c.r - back.r).abs() < 0.01, "r mismatch for {c:?} vs {back:?}");
            assert!((c.g - back.g).abs() < 0.01, "g mismatch for {c:?} vs {back:?}");
            assert!((c.b - back.b).abs() < 0.01, "b mismatch for {c:?} vs {back:?}");
        }

        assert_eq!(color_to_hex(Color::from_rgb(1.0, 0.0, 0.5)), "#FF0080");
        assert_eq!(color_to_hex(Color::BLACK), "#000000");
        assert_eq!(color_to_hex(Color::WHITE), "#FFFFFF");
    }

    #[test]
    fn auto_harmonize_produces_readable_dark_and_light_palettes() {
        let accent = parse_hex_color("#8B7CFF").unwrap();

        let (bg_d, surf_d, text_d) = harmonize_palette_from_accent(accent, false);
        let bg_dc = parse_hex_color(&bg_d).unwrap();
        let surf_dc = parse_hex_color(&surf_d).unwrap();
        let text_dc = parse_hex_color(&text_d).unwrap();
        assert!(relative_luma(bg_dc) < 0.16);
        assert!(relative_luma(surf_dc) > relative_luma(bg_dc));
        assert!(relative_luma(text_dc) > 0.85);

        let (bg_l, surf_l, text_l) = harmonize_palette_from_accent(accent, true);
        let bg_lc = parse_hex_color(&bg_l).unwrap();
        let surf_lc = parse_hex_color(&surf_l).unwrap();
        let text_lc = parse_hex_color(&text_l).unwrap();
        assert!(relative_luma(bg_lc) > 0.88);
        assert!(relative_luma(surf_lc) >= relative_luma(bg_lc));
        assert!(relative_luma(text_lc) < 0.20);
    }
}
