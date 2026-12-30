use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::theme::ThemeTokens;

pub const COPIED_FEEDBACK_MS: u64 = 1_500;
pub const TOAST_ENTER_MS: u64 = 260;
pub const VIEW_TRANSITION_MS: u64 = 240;
pub const CONFIRM_ENTER_MS: u64 = 190;
pub const NAV_SLIDE_MS: u64 = 270;
pub const SWITCH_SLIDE_MS: u64 = 220;
pub const THEME_MORPH_MS: u64 = 290;
pub const BULK_BAR_SLIDE_MS: u64 = 260;
pub const POPOVER_ENTER_MS: u64 = 230;
pub const INSPECTOR_SLIDE_MS: u64 = 250;
pub const INSPECTOR_SWITCH_MS: u64 = 210;
pub const CONFIG_SAVE_DEBOUNCE_MS: u64 = 250;

/// Cubic ease-out curve mapping `0.0..=1.0` -> `0.0..=1.0`.
pub fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

/// Critically damped spring curve (`1 - (1 + ωt)e^(-ωt)` normalized to exact endpoints `0.0..=1.0`).
/// Produces creamy, zero-jitter deceleration with an Apple/Linear tactile feel.
pub fn spring_critically_damped(t: f32) -> f32 {
    let x = t.clamp(0.0, 1.0);
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    const OMEGA: f32 = 6.8;
    let raw = 1.0 - (1.0 + OMEGA * x) * (-OMEGA * x).exp();
    let end = 1.0 - (1.0 + OMEGA) * (-OMEGA).exp();
    (raw / end).clamp(0.0, 1.0)
}

/// Zero-idle-cost GUI animation controller using critically damped springs.
///
/// Powers visible UI motion:
/// - Sidebar sliding active indicator
/// - View, detail selection & popover slide/reveal transitions
/// - Floating bulk action bar smooth slide-up & exit
/// - Custom animated pill toggle switches
/// - Smooth theme color morphing across all 12 themes
/// - Floating toast entrance + 20s clipboard countdown bar + 1.5s "Copied ✓" button morph
/// - Smooth password strength bar interpolation
/// - Debounced `config.json` persistence during Color Studio / slider drags
///
/// When all active animations settle, `needs_high_fps()` returns `false` so the 60fps
/// subscription stops automatically (`0 FPS` idle CPU) and NEVER touches `last_activity`.
#[derive(Debug, Clone)]
pub struct AnimationState {
    copied_tag: Option<(String, Instant)>,
    clipboard_countdown: Option<(String, Instant, Duration)>,
    toast_entered_at: Option<Instant>,
    view_transition_at: Option<Instant>,
    popover_entered_at: Option<Instant>,
    confirm_entered_at: Option<Instant>,
    strength_displayed: f32,
    strength_target: f32,
    last_step_at: Option<Instant>,

    // Sidebar sliding active tab indicator (index 0..5 for primary tabs)
    nav_from: f32,
    nav_to: f32,
    nav_started_at: Option<Instant>,

    // Floating bulk action bar slide/fade (0.0 hidden -> 1.0 visible)
    bulk_from: f32,
    bulk_to: f32,
    bulk_started_at: Option<Instant>,

    // Docked inspector open/close spring (0.0 closed -> 1.0 open) & account switch slide
    inspector_from: f32,
    inspector_to: f32,
    inspector_started_at: Option<Instant>,
    inspector_switch_at: Option<Instant>,

    // Animated toggle switches: key -> (from, to, started_at)
    switches: HashMap<String, (f32, f32, Instant)>,

    // Smooth theme crossfade
    theme_morph: Option<(ThemeTokens, ThemeTokens, Instant)>,

    // Debounced disk persistence for smooth color-picker / opacity dragging
    config_save_due: Option<Instant>,
}

impl Default for AnimationState {
    fn default() -> Self {
        Self::new()
    }
}

impl AnimationState {
    pub fn new() -> Self {
        Self {
            copied_tag: None,
            clipboard_countdown: None,
            toast_entered_at: None,
            view_transition_at: None,
            popover_entered_at: None,
            confirm_entered_at: None,
            strength_displayed: 0.0,
            strength_target: 0.0,
            last_step_at: None,
            nav_from: 0.0,
            nav_to: 0.0,
            nav_started_at: None,
            bulk_from: 0.0,
            bulk_to: 0.0,
            bulk_started_at: None,
            inspector_from: 0.0,
            inspector_to: 0.0,
            inspector_started_at: None,
            inspector_switch_at: None,
            switches: HashMap::new(),
            theme_morph: None,
            config_save_due: None,
        }
    }

    pub fn reset(&mut self) {
        self.copied_tag = None;
        self.clipboard_countdown = None;
        self.toast_entered_at = None;
        self.view_transition_at = None;
        self.popover_entered_at = None;
        self.confirm_entered_at = None;
        self.strength_displayed = 0.0;
        self.strength_target = 0.0;
        self.last_step_at = None;
        self.nav_from = 0.0;
        self.nav_to = 0.0;
        self.nav_started_at = None;
        self.bulk_from = 0.0;
        self.bulk_to = 0.0;
        self.bulk_started_at = None;
        self.inspector_from = 0.0;
        self.inspector_to = 0.0;
        self.inspector_started_at = None;
        self.inspector_switch_at = None;
        self.switches.clear();
        self.theme_morph = None;
        self.config_save_due = None;
    }

    pub fn mark_copied(
        &mut self,
        copy_id: Option<String>,
        label: String,
        clear_secs: u64,
        now: Instant,
    ) {
        if let Some(id) = copy_id {
            if !id.is_empty() {
                self.copied_tag = Some((id, now));
            }
        }
        if clear_secs > 0 {
            self.clipboard_countdown = Some((label, now, Duration::from_secs(clear_secs)));
        }
        self.toast_entered_at = Some(now);
    }

    pub fn trigger_toast_enter(&mut self, now: Instant) {
        self.toast_entered_at = Some(now);
    }

    pub fn clear_clipboard_countdown(&mut self) {
        self.clipboard_countdown = None;
    }

    pub fn clear_toast(&mut self) {
        self.toast_entered_at = None;
    }

    pub fn trigger_view_transition(&mut self, now: Instant) {
        self.view_transition_at = Some(now);
    }

    pub fn trigger_popover_enter(&mut self, now: Instant) {
        self.popover_entered_at = Some(now);
    }

    pub fn trigger_confirm_enter(&mut self, now: Instant) {
        self.confirm_entered_at = Some(now);
    }

    pub fn set_strength_target(&mut self, target: f32) {
        self.strength_target = target.clamp(0.0, 1.0);
    }

    pub fn strength_displayed(&self) -> f32 {
        self.strength_displayed.clamp(0.0, 1.0)
    }

    /// Animate the sidebar active indicator with a critically damped spring.
    pub fn slide_nav_to(&mut self, target_slot: usize, now: Instant) {
        let current = self.nav_position(now);
        let target = target_slot as f32;
        if (current - target).abs() > 0.001 {
            self.nav_from = current;
            self.nav_to = target;
            self.nav_started_at = Some(now);
        }
    }

    pub fn nav_position(&self, now: Instant) -> f32 {
        let Some(started) = self.nav_started_at else {
            return self.nav_to;
        };
        let t = now.saturating_duration_since(started).as_secs_f32()
            / (NAV_SLIDE_MS as f32 / 1000.0);
        let eased = spring_critically_damped(t);
        self.nav_from + (self.nav_to - self.nav_from) * eased
    }

    /// Smoothly slide the floating bulk action bar into or out of view.
    pub fn set_bulk_bar_visible(&mut self, visible: bool, now: Instant) {
        let target = if visible { 1.0 } else { 0.0 };
        if (self.bulk_to - target).abs() > 0.001 {
            self.bulk_from = self.bulk_bar_progress(now);
            self.bulk_to = target;
            self.bulk_started_at = Some(now);
        }
    }

    pub fn bulk_bar_progress(&self, now: Instant) -> f32 {
        let Some(started) = self.bulk_started_at else {
            return self.bulk_to;
        };
        let t = now.saturating_duration_since(started).as_secs_f32()
            / (BULK_BAR_SLIDE_MS as f32 / 1000.0);
        let eased = spring_critically_damped(t);
        (self.bulk_from + (self.bulk_to - self.bulk_from) * eased).clamp(0.0, 1.0)
    }

    /// Smoothly spring-animate the Docked Inspector panel open (`1.0`) or closed (`0.0`).
    pub fn set_inspector_open(&mut self, open: bool, now: Instant) {
        let target = if open { 1.0 } else { 0.0 };
        if (self.inspector_to - target).abs() > 0.001 {
            self.inspector_from = self.inspector_progress(now);
            self.inspector_to = target;
            self.inspector_started_at = Some(now);
        }
    }

    pub fn inspector_progress(&self, now: Instant) -> f32 {
        let Some(started) = self.inspector_started_at else {
            return self.inspector_to;
        };
        let t = now.saturating_duration_since(started).as_secs_f32()
            / (INSPECTOR_SLIDE_MS as f32 / 1000.0);
        let eased = spring_critically_damped(t);
        (self.inspector_from + (self.inspector_to - self.inspector_from) * eased).clamp(0.0, 1.0)
    }

    /// Trigger a silky spring content-settle inside the Docked Inspector when switching accounts.
    pub fn trigger_inspector_switch(&mut self, now: Instant) {
        self.inspector_switch_at = Some(now);
    }

    pub fn inspector_slide_offset(&self, now: Instant) -> f32 {
        match self.inspector_switch_at {
            Some(at) => {
                let t = now.saturating_duration_since(at).as_secs_f32()
                    / (INSPECTOR_SWITCH_MS as f32 / 1000.0);
                ((1.0 - spring_critically_damped(t)) * 10.0).max(0.0)
            }
            None => 0.0,
        }
    }

    /// Animate a named custom toggle switch smoothly with a critically damped spring.
    pub fn toggle_switch(&mut self, key: &str, new_checked: bool, now: Instant) {
        let current = self.switch_progress(key, !new_checked, now);
        let target = if new_checked { 1.0 } else { 0.0 };
        self.switches
            .insert(key.to_string(), (current, target, now));
    }

    pub fn switch_progress(&self, key: &str, checked: bool, now: Instant) -> f32 {
        if let Some(&(from, to, started)) = self.switches.get(key) {
            let t = now.saturating_duration_since(started).as_secs_f32()
                / (SWITCH_SLIDE_MS as f32 / 1000.0);
            let eased = spring_critically_damped(t);
            (from + (to - from) * eased).clamp(0.0, 1.0)
        } else if checked {
            1.0
        } else {
            0.0
        }
    }

    /// Start a smooth 290ms spring crossfade between two theme palettes.
    pub fn morph_theme(&mut self, from: ThemeTokens, to: ThemeTokens, now: Instant) {
        self.theme_morph = Some((from, to, now));
    }

    pub fn resolve_theme_tokens(&self, target: ThemeTokens, now: Instant) -> ThemeTokens {
        let Some((from, to, started)) = self.theme_morph else {
            return target;
        };
        let t = now.saturating_duration_since(started).as_secs_f32()
            / (THEME_MORPH_MS as f32 / 1000.0);
        if t >= 1.0 {
            target
        } else {
            ThemeTokens::lerp(from, to, spring_critically_damped(t))
        }
    }

    pub fn schedule_config_save(&mut self, now: Instant) {
        self.config_save_due = Some(now + Duration::from_millis(CONFIG_SAVE_DEBOUNCE_MS));
    }

    pub fn clear_pending_config_save(&mut self) {
        self.config_save_due = None;
    }

    pub fn take_due_config_save(&mut self, now: Instant) -> bool {
        if let Some(due) = self.config_save_due {
            if now >= due {
                self.config_save_due = None;
                return true;
            }
        }
        false
    }

    pub fn copied_id(&self, now: Instant) -> Option<&str> {
        let (ref id, at) = self.copied_tag.as_ref()?;
        if now.saturating_duration_since(*at) < Duration::from_millis(COPIED_FEEDBACK_MS) {
            Some(id.as_str())
        } else {
            None
        }
    }

    pub fn clipboard_countdown_state(&self, now: Instant) -> Option<(&str, f32, u64)> {
        let (ref label, started, total) = self.clipboard_countdown.as_ref()?;
        let elapsed = now.saturating_duration_since(*started);
        if elapsed >= *total || total.is_zero() {
            return None;
        }
        let rem = total.saturating_sub(elapsed);
        let ratio = (rem.as_secs_f32() / total.as_secs_f32()).clamp(0.0, 1.0);
        let rem_secs = rem.as_secs_f32().ceil().max(1.0) as u64;
        Some((label.as_str(), ratio, rem_secs))
    }

    pub fn toast_progress(&self, now: Instant) -> f32 {
        match self.toast_entered_at {
            Some(at) => {
                let t = now.saturating_duration_since(at).as_secs_f32()
                    / (TOAST_ENTER_MS as f32 / 1000.0);
                spring_critically_damped(t)
            }
            None => 1.0,
        }
    }

    pub fn view_progress(&self, now: Instant) -> f32 {
        match self.view_transition_at {
            Some(at) => {
                let t = now.saturating_duration_since(at).as_secs_f32()
                    / (VIEW_TRANSITION_MS as f32 / 1000.0);
                spring_critically_damped(t)
            }
            None => 1.0,
        }
    }

    /// Creamy vertical slide-in offset (`12.0` -> `0.0`) during tab/selection transitions.
    pub fn view_slide_offset(&self, now: Instant) -> f32 {
        ((1.0 - self.view_progress(now)) * 12.0).max(0.0)
    }

    pub fn popover_slide_offset(&self, now: Instant) -> f32 {
        match self.popover_entered_at {
            Some(at) => {
                let t = now.saturating_duration_since(at).as_secs_f32()
                    / (POPOVER_ENTER_MS as f32 / 1000.0);
                ((1.0 - spring_critically_damped(t)) * 8.0).max(0.0)
            }
            None => 0.0,
        }
    }

    #[allow(dead_code)]
    pub fn confirm_progress(&self, now: Instant) -> f32 {
        match self.confirm_entered_at {
            Some(at) => {
                let t = now.saturating_duration_since(at).as_secs_f32()
                    / (CONFIRM_ENTER_MS as f32 / 1000.0);
                ease_out_cubic(t)
            }
            None => 1.0,
        }
    }

    /// Returns `true` ONLY while at least one visible animation, countdown, or debounced save
    /// is actively in flight. Once settled, returns `false` -> 0 FPS idle CPU!
    pub fn needs_high_fps(&self, now: Instant) -> bool {
        if self.copied_id(now).is_some()
            || self.clipboard_countdown_state(now).is_some()
            || self.config_save_due.is_some()
        {
            return true;
        }
        if let Some(at) = self.toast_entered_at {
            if now.saturating_duration_since(at) < Duration::from_millis(TOAST_ENTER_MS) {
                return true;
            }
        }
        if let Some(at) = self.view_transition_at {
            if now.saturating_duration_since(at) < Duration::from_millis(VIEW_TRANSITION_MS) {
                return true;
            }
        }
        if let Some(at) = self.popover_entered_at {
            if now.saturating_duration_since(at) < Duration::from_millis(POPOVER_ENTER_MS) {
                return true;
            }
        }
        if let Some(at) = self.confirm_entered_at {
            if now.saturating_duration_since(at) < Duration::from_millis(CONFIRM_ENTER_MS) {
                return true;
            }
        }
        if let Some(at) = self.nav_started_at {
            if now.saturating_duration_since(at) < Duration::from_millis(NAV_SLIDE_MS) {
                return true;
            }
        }
        if let Some(at) = self.bulk_started_at {
            if now.saturating_duration_since(at) < Duration::from_millis(BULK_BAR_SLIDE_MS) {
                return true;
            }
        }
        if let Some(at) = self.inspector_started_at {
            if now.saturating_duration_since(at) < Duration::from_millis(INSPECTOR_SLIDE_MS) {
                return true;
            }
        }
        if let Some(at) = self.inspector_switch_at {
            if now.saturating_duration_since(at) < Duration::from_millis(INSPECTOR_SWITCH_MS) {
                return true;
            }
        }
        if let Some((_, _, at)) = self.theme_morph {
            if now.saturating_duration_since(at) < Duration::from_millis(THEME_MORPH_MS) {
                return true;
            }
        }
        if self.switches.values().any(|&(_, _, at)| {
            now.saturating_duration_since(at) < Duration::from_millis(SWITCH_SLIDE_MS)
        }) {
            return true;
        }
        (self.strength_displayed - self.strength_target).abs() > 0.005
    }

    pub fn step(&mut self, now: Instant) {
        let dt = self
            .last_step_at
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32().min(0.1))
            .unwrap_or(1.0 / 60.0);
        self.last_step_at = Some(now);

        let diff = self.strength_target - self.strength_displayed;
        if diff.abs() <= 0.005 {
            self.strength_displayed = self.strength_target;
        } else {
            let factor = 1.0 - (-dt * 12.0).exp();
            self.strength_displayed = (self.strength_displayed + diff * factor).clamp(0.0, 1.0);
        }

        if let Some((_, at)) = self.copied_tag {
            if now.saturating_duration_since(at) >= Duration::from_millis(COPIED_FEEDBACK_MS) {
                self.copied_tag = None;
            }
        }
        if let Some((_, started, total)) = self.clipboard_countdown {
            if now.saturating_duration_since(started) >= total {
                self.clipboard_countdown = None;
            }
        }
        if let Some(at) = self.view_transition_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(VIEW_TRANSITION_MS) {
                self.view_transition_at = None;
            }
        }
        if let Some(at) = self.popover_entered_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(POPOVER_ENTER_MS) {
                self.popover_entered_at = None;
            }
        }
        if let Some(at) = self.confirm_entered_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(CONFIRM_ENTER_MS) {
                self.confirm_entered_at = None;
            }
        }
        if let Some(at) = self.nav_started_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(NAV_SLIDE_MS) {
                self.nav_from = self.nav_to;
                self.nav_started_at = None;
            }
        }
        if let Some(at) = self.bulk_started_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(BULK_BAR_SLIDE_MS) {
                self.bulk_from = self.bulk_to;
                self.bulk_started_at = None;
            }
        }
        if let Some(at) = self.inspector_started_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(INSPECTOR_SLIDE_MS) {
                self.inspector_from = self.inspector_to;
                self.inspector_started_at = None;
            }
        }
        if let Some(at) = self.inspector_switch_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(INSPECTOR_SWITCH_MS) {
                self.inspector_switch_at = None;
            }
        }
        if let Some((_, _, at)) = self.theme_morph {
            if now.saturating_duration_since(at) >= Duration::from_millis(THEME_MORPH_MS) {
                self.theme_morph = None;
            }
        }
        self.switches.retain(|_, &mut (_, _, at)| {
            now.saturating_duration_since(at) < Duration::from_millis(SWITCH_SLIDE_MS)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{AppTheme, CustomColors};

    #[test]
    fn ease_out_and_critically_damped_spring_are_smooth_and_bounded() {
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);

        assert_eq!(spring_critically_damped(-0.5), 0.0);
        assert_eq!(spring_critically_damped(0.0), 0.0);
        assert_eq!(spring_critically_damped(1.0), 1.0);
        assert_eq!(spring_critically_damped(1.5), 1.0);

        // Critically damped spring rises smoothly with zero overshoot
        let mut prev = 0.0;
        for step in 1..=20 {
            let val = spring_critically_damped(step as f32 / 20.0);
            assert!(val >= prev && val <= 1.0);
            prev = val;
        }
    }

    #[test]
    fn zero_idle_cost_when_settled_and_prunes_on_expiry() {
        let t0 = Instant::now();
        let mut anim = AnimationState::new();
        assert!(!anim.needs_high_fps(t0));

        anim.mark_copied(Some("detail:pw".into()), "GitHub".into(), 20, t0);
        assert!(anim.needs_high_fps(t0));
        assert_eq!(anim.copied_id(t0), Some("detail:pw"));

        let t_mid = t0 + Duration::from_millis(1_600);
        anim.step(t_mid);
        assert_eq!(anim.copied_id(t_mid), None);
        let (lbl, ratio, secs) = anim
            .clipboard_countdown_state(t_mid)
            .expect("countdown still active");
        assert_eq!(lbl, "GitHub");
        assert!(ratio > 0.85 && ratio < 0.95);
        assert_eq!(secs, 19);
        assert!(anim.needs_high_fps(t_mid));

        let t_done = t0 + Duration::from_millis(20_100);
        anim.step(t_done);
        assert_eq!(anim.clipboard_countdown_state(t_done), None);
        assert!(!anim.needs_high_fps(t_done));
    }

    #[test]
    fn spring_sidebar_bulk_bar_switches_and_theme_morph_settle_to_idle() {
        let t0 = Instant::now();
        let mut anim = AnimationState::new();

        anim.slide_nav_to(3, t0);
        anim.set_bulk_bar_visible(true, t0);
        anim.trigger_popover_enter(t0);
        anim.toggle_switch("glass_mode", true, t0);
        let dark = AppTheme::Obsidian.tokens(&CustomColors::default());
        let light = AppTheme::AlabasterLight.tokens(&CustomColors::default());
        anim.morph_theme(dark, light, t0);

        assert!(anim.needs_high_fps(t0));
        let mid = t0 + Duration::from_millis(120);
        let nav_mid = anim.nav_position(mid);
        assert!(nav_mid > 1.0 && nav_mid < 3.0);
        let bulk_mid = anim.bulk_bar_progress(mid);
        assert!(bulk_mid > 0.3 && bulk_mid < 1.0);
        let tok_mid = anim.resolve_theme_tokens(light, mid);
        assert!(tok_mid.bg.r > dark.bg.r && tok_mid.bg.r < light.bg.r);

        // Settle completely -> 0 FPS idle
        let t_done = t0 + Duration::from_millis(400);
        anim.step(t_done);
        assert!((anim.nav_position(t_done) - 3.0).abs() < 0.001);
        assert!((anim.bulk_bar_progress(t_done) - 1.0).abs() < 0.001);
        assert!(!anim.needs_high_fps(t_done));

        // Dismiss bulk bar -> smoothly returns to 0 and settles
        anim.set_bulk_bar_visible(false, t_done);
        assert!(anim.needs_high_fps(t_done));
        let t_exit = t_done + Duration::from_millis(320);
        anim.step(t_exit);
        assert!((anim.bulk_bar_progress(t_exit) - 0.0).abs() < 0.001);
        assert!(!anim.needs_high_fps(t_exit));
    }

    #[test]
    fn strength_meter_converges_and_stops_ticking() {
        let mut t = Instant::now();
        let mut anim = AnimationState::new();
        anim.set_strength_target(0.80);
        assert!(anim.needs_high_fps(t));

        for _ in 0..90 {
            t += Duration::from_millis(16);
            anim.step(t);
        }
        assert!((anim.strength_displayed() - 0.80).abs() < 0.01);
        assert!(!anim.needs_high_fps(t));
    }

    #[test]
    fn inspector_open_close_and_switch_springs_settle_to_zero_fps_idle() {
        let t0 = Instant::now();
        let mut anim = AnimationState::new();
        assert_eq!(anim.inspector_progress(t0), 0.0);
        assert!(!anim.needs_high_fps(t0));

        anim.set_inspector_open(true, t0);
        anim.trigger_inspector_switch(t0);
        assert!(anim.needs_high_fps(t0));

        let mid = t0 + Duration::from_millis(100);
        let p_mid = anim.inspector_progress(mid);
        assert!(p_mid > 0.3 && p_mid < 1.0);
        assert!(anim.inspector_slide_offset(mid) > 0.0);

        let settled = t0 + Duration::from_millis(320);
        anim.step(settled);
        assert!((anim.inspector_progress(settled) - 1.0).abs() < 0.001);
        assert_eq!(anim.inspector_slide_offset(settled), 0.0);
        assert!(!anim.needs_high_fps(settled));

        anim.set_inspector_open(false, settled);
        assert!(anim.needs_high_fps(settled));
        let closed = settled + Duration::from_millis(320);
        anim.step(closed);
        assert_eq!(anim.inspector_progress(closed), 0.0);
        assert!(!anim.needs_high_fps(closed));
    }
}
