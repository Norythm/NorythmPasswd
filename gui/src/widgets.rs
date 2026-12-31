//! Custom GPU-rendered animated widgets (sliding pill toggle switch + sliding sidebar bar)
//! and pixel-accurate single-line ellipsis text widget.

use std::cell::RefCell;

use iced::advanced::layout;
use iced::advanced::renderer;
use iced::advanced::text::{self as adv_text, Paragraph as _};
use iced::advanced::widget::{tree, Operation, Tree, Widget};
use iced::advanced::Layout;
use iced::alignment;
use iced::widget::canvas::{self, gradient, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, row};
use iced::{
    mouse, Alignment, Color, Element, Font, Length, Padding, Pixels, Point, Rectangle, Renderer,
    Size, Theme,
};

use crate::i18n::{txt, Lang};
use crate::theme::{active_ui_font, color_lerp, ghost_btn, sz, with_alpha, ThemeTokens};

/// Smoothly animated custom pill toggle switch replacing flat OS checkboxes.
///
/// `progress` is driven by `AnimationState` (`0.0` = Off, `1.0` = On) over ~170ms cubic ease-out.
pub fn animated_toggle<'a, Message: Clone + 'a>(
    label: impl Into<String>,
    checked: bool,
    progress: f32,
    on_toggle: Message,
    lang: Lang,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    let switch_canvas: Element<'a, Message> = Canvas::new(ToggleSwitchProgram {
        progress: progress.clamp(0.0, 1.0),
        tokens,
    })
    .width(Length::Fixed(40.0))
    .height(Length::Fixed(22.0))
    .into();

    let label_txt = txt(label.into()).size(sz(13.0)).color(if checked {
        tokens.text
    } else {
        tokens.text_muted
    });

    let inner = if lang.is_rtl() {
        row![label_txt, switch_canvas]
            .spacing(10)
            .align_y(Alignment::Center)
    } else {
        row![switch_canvas, label_txt]
            .spacing(10)
            .align_y(Alignment::Center)
    };

    button(inner)
        .on_press(on_toggle)
        .padding(Padding::from([4, 6]))
        .style(ghost_btn(tokens))
        .into()
}

struct ToggleSwitchProgram {
    progress: f32,
    tokens: ThemeTokens,
}

impl<Message> canvas::Program<Message> for ToggleSwitchProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width;
        let h = bounds.height;
        let r = h * 0.5;

        let off_bg = if self.tokens.is_light {
            with_alpha(self.tokens.text, 0.16)
        } else {
            with_alpha(Color::WHITE, 0.14)
        };
        let track_color = color_lerp(off_bg, self.tokens.accent, self.progress);
        let border_color = color_lerp(
            self.tokens.border,
            with_alpha(self.tokens.accent, 0.85),
            self.progress,
        );

        let track = Path::rounded_rectangle(Point::new(0.5, 0.5), Size::new(w - 1.0, h - 1.0), r.into());
        frame.fill(&track, track_color);
        frame.stroke(
            &track,
            Stroke::default().with_color(border_color).with_width(1.0),
        );

        let thumb_radius = (h - 6.0) * 0.5;
        let min_x = 3.0 + thumb_radius;
        let max_x = w - 3.0 - thumb_radius;
        let cx = min_x + (max_x - min_x) * self.progress;
        let cy = h * 0.5;

        // Subtle thumb shadow
        frame.fill(
            &Path::circle(Point::new(cx, cy + 0.8), thumb_radius + 0.5),
            Color::from_rgba(0.0, 0.0, 0.0, 0.22),
        );
        let thumb_color = if self.progress > 0.5 {
            self.tokens.accent_text
        } else {
            Color::WHITE
        };
        frame.fill(&Path::circle(Point::new(cx, cy), thumb_radius), thumb_color);

        vec![frame.into_geometry()]
    }

    fn mouse_interaction(
        &self,
        _state: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if cursor.is_over(bounds) {
            mouse::Interaction::Pointer
        } else {
            mouse::Interaction::default()
        }
    }
}

/// Smoothly sliding vertical active-tab indicator pill rendered on GPU canvas for the sidebar.
pub fn sidebar_sliding_indicator<'a, Message: 'a>(
    y_offset: f32,
    pill_height: f32,
    total_height: f32,
    visible: bool,
    tokens: ThemeTokens,
) -> Element<'a, Message> {
    Canvas::new(NavIndicatorProgram {
        y_offset,
        pill_height,
        visible,
        accent: tokens.accent,
        accent_end: tokens.accent_end,
        gradient_enabled: tokens.gradient_enabled,
    })
    .width(Length::Fixed(4.0))
    .height(Length::Fixed(total_height.max(1.0)))
    .into()
}

struct NavIndicatorProgram {
    y_offset: f32,
    pill_height: f32,
    visible: bool,
    accent: Color,
    accent_end: Color,
    gradient_enabled: bool,
}

impl<Message> canvas::Program<Message> for NavIndicatorProgram {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        if !self.visible {
            return vec![frame.into_geometry()];
        }
        let y = self.y_offset.clamp(0.0, (bounds.height - self.pill_height).max(0.0));
        let pill = Path::rounded_rectangle(
            Point::new(0.5, y),
            Size::new(3.0, self.pill_height),
            2.0.into(),
        );
        if self.gradient_enabled {
            let grad = gradient::Linear::new(
                Point::new(0.5, y),
                Point::new(0.5, y + self.pill_height),
            )
            .add_stop(0.0, self.accent)
            .add_stop(1.0, self.accent_end);
            frame.fill(&pill, grad);
        } else {
            frame.fill(&pill, self.accent);
        }
        vec![frame.into_geometry()]
    }
}

#[derive(Default)]
struct CachedCanvasState<K: PartialEq> {
    inner: RefCell<CachedCanvasInner<K>>,
}

struct CachedCanvasInner<K: PartialEq> {
    key: Option<K>,
    cache: canvas::Cache,
}

impl<K: PartialEq> Default for CachedCanvasInner<K> {
    fn default() -> Self {
        Self {
            key: None,
            cache: canvas::Cache::new(),
        }
    }
}

fn color_key(c: Color) -> (u8, u8, u8, u8) {
    (
        (c.r * 255.0).round() as u8,
        (c.g * 255.0).round() as u8,
        (c.b * 255.0).round() as u8,
        (c.a * 255.0).round() as u8,
    )
}

/// Subtle architectural hairline grid + minimal corner frame brackets for the Unlock / Create
/// canvas (~5% opacity, cached GPU geometry with 0% idle CPU).
pub fn architectural_backdrop<'a, Message: 'a>(tokens: ThemeTokens) -> Element<'a, Message> {
    Canvas::new(ArchitecturalBackdropProgram { tokens })
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

struct ArchitecturalBackdropProgram {
    tokens: ThemeTokens,
}

impl<Message> canvas::Program<Message> for ArchitecturalBackdropProgram {
    type State = CachedCanvasState<(u32, u32, bool, (u8, u8, u8, u8))>;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let key = (
            bounds.width.to_bits(),
            bounds.height.to_bits(),
            self.tokens.is_light,
            color_key(self.tokens.text),
        );
        let mut inner = state.inner.borrow_mut();
        if inner.key.as_ref() != Some(&key) {
            inner.cache.clear();
            inner.key = Some(key);
        }
        let geom = inner.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;
            if w < 16.0 || h < 16.0 {
                return;
            }

            let grid_alpha = if self.tokens.is_light { 0.045 } else { 0.04 };
            let bracket_alpha = if self.tokens.is_light { 0.11 } else { 0.085 };
            let grid_stroke = Stroke::default()
                .with_color(with_alpha(self.tokens.text, grid_alpha))
                .with_width(1.0);
            let bracket_stroke = Stroke::default()
                .with_color(with_alpha(self.tokens.text, bracket_alpha))
                .with_width(1.0);

            let step = 48.0_f32;
            let cx = (w * 0.5).floor();
            let cy = (h * 0.5).floor();
            let x_start = cx - (cx / step).ceil() * step;
            let mut x = x_start;
            while x <= w {
                if x >= 0.0 {
                    let px = x + 0.5;
                    frame.stroke(
                        &Path::line(Point::new(px, 0.0), Point::new(px, h)),
                        grid_stroke,
                    );
                }
                x += step;
            }
            let y_start = cy - (cy / step).ceil() * step;
            let mut y = y_start;
            while y <= h {
                if y >= 0.0 {
                    let py = y + 0.5;
                    frame.stroke(
                        &Path::line(Point::new(0.0, py), Point::new(w, py)),
                        grid_stroke,
                    );
                }
                y += step;
            }

            let inset = 28.0_f32.min(w * 0.12).min(h * 0.12);
            let arm = 22.0_f32;
            let l = inset + 0.5;
            let r = (w - inset) - 0.5;
            let t = inset + 0.5;
            let b = (h - inset) - 0.5;

            let corners = [
                (Point::new(l, t + arm), Point::new(l, t), Point::new(l + arm, t)),
                (Point::new(r - arm, t), Point::new(r, t), Point::new(r, t + arm)),
                (Point::new(l, b - arm), Point::new(l, b), Point::new(l + arm, b)),
                (Point::new(r - arm, b), Point::new(r, b), Point::new(r, b - arm)),
            ];
            for (p0, p1, p2) in corners {
                let path = Path::new(|builder| {
                    builder.move_to(p0);
                    builder.line_to(p1);
                    builder.line_to(p2);
                });
                frame.stroke(&path, bracket_stroke);
            }
        });
        vec![geom]
    }
}

/// Minimalist horizontal hairline divider with a tiny geometric center diamond (`── ◆ ──`),
/// cached across frames via `canvas::Cache`.
pub fn diamond_divider<'a, Message: 'a>(tokens: ThemeTokens) -> Element<'a, Message> {
    Canvas::new(DiamondDividerProgram { tokens })
        .width(Length::Fixed(164.0))
        .height(Length::Fixed(12.0))
        .into()
}

struct DiamondDividerProgram {
    tokens: ThemeTokens,
}

impl<Message> canvas::Program<Message> for DiamondDividerProgram {
    type State = CachedCanvasState<((u8, u8, u8, u8), (u8, u8, u8, u8))>;

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let key = (color_key(self.tokens.border), color_key(self.tokens.text));
        let mut inner = state.inner.borrow_mut();
        if inner.key.as_ref() != Some(&key) {
            inner.cache.clear();
            inner.key = Some(key);
        }
        let geom = inner.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let cy = bounds.height * 0.5;
            let cx = w * 0.5;
            let half_d = 3.2;
            let gap = 10.0;

            let line_stroke = Stroke::default()
                .with_color(self.tokens.border)
                .with_width(1.0);
            frame.stroke(
                &Path::line(Point::new(0.0, cy), Point::new((cx - gap).max(0.0), cy)),
                line_stroke,
            );
            frame.stroke(
                &Path::line(Point::new((cx + gap).min(w), cy), Point::new(w, cy)),
                line_stroke,
            );

            let diamond = Path::new(|builder| {
                builder.move_to(Point::new(cx, cy - half_d));
                builder.line_to(Point::new(cx + half_d, cy));
                builder.line_to(Point::new(cx, cy + half_d));
                builder.line_to(Point::new(cx - half_d, cy));
                builder.close();
            });
            frame.fill(&diamond, with_alpha(self.tokens.text, 0.72));
        });
        vec![geom]
    }
}

/// Single-line text widget that measures its exact pixel budget at layout time and truncates
/// overflowing text with trailing `...`, strictly clipped to its own layout bounds.
pub fn ellipsis_text<Message>(content: impl AsRef<str>) -> EllipsisText<Message> {
    EllipsisText {
        content: content.as_ref().to_owned(),
        size: None,
        font: Some(active_ui_font()),
        color: None,
        width: Length::Fill,
        align_x: adv_text::Alignment::Default,
        _msg: std::marker::PhantomData,
    }
}

pub struct EllipsisText<Message> {
    content: String,
    size: Option<Pixels>,
    font: Option<Font>,
    color: Option<Color>,
    width: Length,
    align_x: adv_text::Alignment,
    _msg: std::marker::PhantomData<Message>,
}

impl<Message> EllipsisText<Message> {
    pub fn size(mut self, size: impl Into<Pixels>) -> Self {
        self.size = Some(size.into());
        self
    }

    pub fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }

    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }
}

struct EllipsisState<P: adv_text::Paragraph> {
    raw_content: String,
    last_avail_w: f32,
    last_size: Pixels,
    last_font: Font,
    last_align_x: adv_text::Alignment,
    paragraph: adv_text::paragraph::Plain<P>,
}

impl<P: adv_text::Paragraph<Font = Font>> Default for EllipsisState<P> {
    fn default() -> Self {
        Self {
            raw_content: String::new(),
            last_avail_w: f32::NAN,
            last_size: Pixels(0.0),
            last_font: Font::DEFAULT,
            last_align_x: adv_text::Alignment::Default,
            paragraph: adv_text::paragraph::Plain::default(),
        }
    }
}

fn normalize_single_line(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_ws = false;
    for ch in raw.trim().chars() {
        if ch == '\r' || ch == '\n' || ch == '\t' {
            if !prev_ws {
                out.push(' ');
                prev_ws = true;
            }
        } else {
            out.push(ch);
            prev_ws = false;
        }
    }
    out
}

/// Binary-searches the longest character prefix of `single_line` that fits with `"..."` appended.
fn truncate_prefix_with_ellipsis(single_line: &str, mut fits: impl FnMut(&str) -> bool) -> String {
    if fits(single_line) {
        return single_line.to_owned();
    }

    let char_ends: Vec<usize> = single_line
        .char_indices()
        .map(|(i, c)| i + c.len_utf8())
        .collect();

    let mut lo = 1usize;
    let mut hi = char_ends.len();
    let mut best = 0usize;
    let mut candidate = String::with_capacity(single_line.len() + 3);

    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        candidate.clear();
        candidate.push_str(single_line[..char_ends[mid - 1]].trim_end());
        candidate.push_str("...");
        if fits(&candidate) {
            best = mid;
            lo = mid + 1;
        } else {
            hi = mid - 1;
        }
    }

    if best == 0 {
        if fits("...") {
            "...".to_owned()
        } else {
            String::new()
        }
    } else {
        let mut out = String::with_capacity(char_ends[best - 1] + 3);
        out.push_str(single_line[..char_ends[best - 1]].trim_end());
        out.push_str("...");
        out
    }
}

impl<Message, R> Widget<Message, Theme, R> for EllipsisText<Message>
where
    R: adv_text::Renderer<Font = Font>,
{
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<EllipsisState<R::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(EllipsisState::<R::Paragraph>::default())
    }

    fn size(&self) -> Size<Length> {
        Size {
            width: self.width,
            height: Length::Shrink,
        }
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &R,
        limits: &layout::Limits,
    ) -> layout::Node {
        let state = tree.state.downcast_mut::<EllipsisState<R::Paragraph>>();
        let avail_w = limits.max().width;
        let size = self.size.unwrap_or_else(|| renderer.default_size());
        let font = self.font.unwrap_or_else(|| renderer.default_font());

        let width_same = (avail_w.is_finite()
            && state.last_avail_w.is_finite()
            && (avail_w - state.last_avail_w).abs() < 0.5)
            || (!avail_w.is_finite() && !state.last_avail_w.is_finite() && !state.last_avail_w.is_nan());

        let needs_rebuild = !width_same
            || state.raw_content != self.content
            || state.last_size != size
            || state.last_font != font
            || state.last_align_x != self.align_x;

        if needs_rebuild {
            let normalized = normalize_single_line(&self.content);
            let measure_bounds = Size::new(100_000.0, 100_000.0);

            let fitted = if !avail_w.is_finite() {
                normalized
            } else if avail_w <= 0.0 {
                String::new()
            } else {
                truncate_prefix_with_ellipsis(&normalized, |candidate| {
                    let p = R::Paragraph::with_text(adv_text::Text {
                        content: candidate,
                        bounds: measure_bounds,
                        size,
                        line_height: adv_text::LineHeight::default(),
                        font,
                        align_x: adv_text::Alignment::Default,
                        align_y: alignment::Vertical::Top,
                        shaping: adv_text::Shaping::Advanced,
                        wrapping: adv_text::Wrapping::None,
                    });
                    p.min_width() <= avail_w
                })
            };

            let final_bounds = Size::new(
                if avail_w.is_finite() {
                    avail_w.max(1.0)
                } else {
                    100_000.0
                },
                100_000.0,
            );
            let _ = state.paragraph.update(adv_text::Text {
                content: fitted.as_str(),
                bounds: final_bounds,
                size,
                line_height: adv_text::LineHeight::default(),
                font,
                align_x: self.align_x,
                align_y: alignment::Vertical::Top,
                shaping: adv_text::Shaping::Advanced,
                wrapping: adv_text::Wrapping::None,
            });

            state.raw_content.clone_from(&self.content);
            state.last_avail_w = avail_w;
            state.last_size = size;
            state.last_font = font;
            state.last_align_x = self.align_x;
        }

        let min_bounds = state.paragraph.min_bounds();
        let clamped_w = if avail_w.is_finite() {
            min_bounds.width.min(avail_w)
        } else {
            min_bounds.width
        };

        layout::sized(limits, self.width, Length::Shrink, |_| {
            Size::new(clamped_w, min_bounds.height)
        })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        _theme: &Theme,
        defaults: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let bounds = layout.bounds();
        let Some(clip) = bounds.intersection(viewport) else {
            return;
        };

        let state = tree.state.downcast_ref::<EllipsisState<R::Paragraph>>();
        let paragraph = state.paragraph.raw();
        let anchor = bounds.anchor(
            paragraph.min_bounds(),
            paragraph.align_x(),
            paragraph.align_y(),
        );

        renderer.fill_paragraph(
            paragraph,
            anchor,
            self.color.unwrap_or(defaults.text_color),
            clip,
        );
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &R,
        operation: &mut dyn Operation,
    ) {
        operation.text(None, layout.bounds(), &self.content);
    }
}

impl<'a, Message: 'a> From<EllipsisText<Message>> for Element<'a, Message, Theme, Renderer> {
    fn from(widget: EllipsisText<Message>) -> Self {
        Element::new(widget)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_collapses_newlines_and_trims() {
        assert_eq!(normalize_single_line("  hello\n\r\nworld\t!  "), "hello world !");
        assert_eq!(normalize_single_line("sample_id123"), "sample_id123");
    }

    #[test]
    fn truncate_keeps_short_text_without_ellipsis() {
        let res = truncate_prefix_with_ellipsis("short@mail.com", |s| s.chars().count() <= 20);
        assert_eq!(res, "short@mail.com");
    }

    #[test]
    fn truncate_adds_three_dots_on_overflow() {
        let sample = "sample_entry_label_0123456789abcdefghijk";
        let res = truncate_prefix_with_ellipsis(sample, |s| s.chars().count() <= 15);
        assert_eq!(res, "sample_entry...");
        assert!(res.ends_with("..."));
        assert!(res.chars().count() <= 15);
    }

    #[test]
    fn truncate_trims_trailing_space_before_dots() {
        let res = truncate_prefix_with_ellipsis("hello world again", |s| s.chars().count() <= 9);
        assert_eq!(res, "hello...");
    }

    #[test]
    fn truncate_handles_utf8_and_tiny_budget() {
        let ar = "حساب البريد الإلكتروني الشخصي";
        let res = truncate_prefix_with_ellipsis(ar, |s| s.chars().count() <= 10);
        assert!(res.ends_with("..."));
        assert!(res.chars().count() <= 10);

        assert_eq!(
            truncate_prefix_with_ellipsis("abcdef", |s| s.chars().count() <= 3),
            "..."
        );
        assert_eq!(
            truncate_prefix_with_ellipsis("abcdef", |s| s.chars().count() <= 2),
            ""
        );
    }
}
