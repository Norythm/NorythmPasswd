//! Custom GPU-rendered animated widgets (sliding pill toggle switch + sliding sidebar bar).

use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
use iced::widget::{button, row};
use iced::{mouse, Alignment, Color, Element, Length, Padding, Point, Rectangle, Renderer, Size, Theme};

use crate::i18n::{txt, Lang};
use crate::theme::{color_lerp, ghost_btn, sz, with_alpha, ThemeTokens};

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
    accent: Color,
) -> Element<'a, Message> {
    Canvas::new(NavIndicatorProgram {
        y_offset,
        pill_height,
        visible,
        accent,
    })
    .width(Length::Fixed(4.0))
    .height(Length::Fixed(total_height))
    .into()
}

struct NavIndicatorProgram {
    y_offset: f32,
    pill_height: f32,
    visible: bool,
    accent: Color,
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
        frame.fill(&pill, self.accent);
        vec![frame.into_geometry()]
    }
}
