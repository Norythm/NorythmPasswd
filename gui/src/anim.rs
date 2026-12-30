use std::time::{Duration, Instant};

pub const COPIED_FEEDBACK_MS: u64 = 1_500;
pub const TOAST_ENTER_MS: u64 = 220;
pub const VIEW_TRANSITION_MS: u64 = 180;
pub const CONFIRM_ENTER_MS: u64 = 160;

/// Cubic ease-out curve mapping `0.0..=1.0` -> `0.0..=1.0`.
pub fn ease_out_cubic(t: f32) -> f32 {
    let clamped = t.clamp(0.0, 1.0);
    1.0 - (1.0 - clamped).powi(3)
}

/// Lightweight, zero-idle-cost GUI animation controller.
///
/// Tracks only transient UI animations (toast entrance, clipboard countdown bar,
/// inline "Copied ✓" button morph, strength meter interpolation, and subtle view/confirm
/// transitions). When all active animations settle, `needs_high_fps()` returns `false`
/// so the 60fps subscription stops automatically and idle CPU stays near 0%.
#[derive(Debug, Clone)]
pub struct AnimationState {
    copied_tag: Option<(String, Instant)>,
    clipboard_countdown: Option<(String, Instant, Duration)>,
    toast_entered_at: Option<Instant>,
    view_transition_at: Option<Instant>,
    confirm_entered_at: Option<Instant>,
    strength_displayed: f32,
    strength_target: f32,
    last_step_at: Option<Instant>,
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
            confirm_entered_at: None,
            strength_displayed: 0.0,
            strength_target: 0.0,
            last_step_at: None,
        }
    }

    pub fn reset(&mut self) {
        self.copied_tag = None;
        self.clipboard_countdown = None;
        self.toast_entered_at = None;
        self.view_transition_at = None;
        self.confirm_entered_at = None;
        self.strength_displayed = 0.0;
        self.strength_target = 0.0;
        self.last_step_at = None;
    }

    /// Trigger inline "Copied ✓" feedback on a specific button and start the draining
    /// clipboard auto-clear countdown bar.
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

    pub fn trigger_confirm_enter(&mut self, now: Instant) {
        self.confirm_entered_at = Some(now);
    }

    pub fn set_strength_target(&mut self, target: f32) {
        self.strength_target = target.clamp(0.0, 1.0);
    }

    pub fn strength_displayed(&self) -> f32 {
        self.strength_displayed.clamp(0.0, 1.0)
    }

    /// Active copy button identifier if still within the 1.5s morph window.
    pub fn copied_id(&self, now: Instant) -> Option<&str> {
        let (ref id, at) = self.copied_tag.as_ref()?;
        if now.saturating_duration_since(*at) < Duration::from_millis(COPIED_FEEDBACK_MS) {
            Some(id.as_str())
        } else {
            None
        }
    }

    /// Active clipboard auto-clear countdown: `(label, remaining_ratio 0..=1, remaining_secs)`.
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
                ease_out_cubic(t)
            }
            None => 1.0,
        }
    }

    #[allow(dead_code)]
    pub fn view_progress(&self, now: Instant) -> f32 {
        match self.view_transition_at {
            Some(at) => {
                let t = now.saturating_duration_since(at).as_secs_f32()
                    / (VIEW_TRANSITION_MS as f32 / 1000.0);
                ease_out_cubic(t)
            }
            None => 1.0,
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

    /// Returns `true` ONLY while at least one transient animation or countdown is running.
    pub fn needs_high_fps(&self, now: Instant) -> bool {
        if self.copied_id(now).is_some() {
            return true;
        }
        if self.clipboard_countdown_state(now).is_some() {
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
        if let Some(at) = self.confirm_entered_at {
            if now.saturating_duration_since(at) < Duration::from_millis(CONFIRM_ENTER_MS) {
                return true;
            }
        }
        (self.strength_displayed - self.strength_target).abs() > 0.005
    }

    /// Advance smooth numeric interpolations and prune expired transient states.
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
            let factor = 1.0 - (-dt * 14.0).exp();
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
        if let Some(at) = self.confirm_entered_at {
            if now.saturating_duration_since(at) >= Duration::from_millis(CONFIRM_ENTER_MS) {
                self.confirm_entered_at = None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_out_cubic_is_clamped_and_monotonic() {
        assert_eq!(ease_out_cubic(-1.0), 0.0);
        assert_eq!(ease_out_cubic(0.0), 0.0);
        assert_eq!(ease_out_cubic(1.0), 1.0);
        assert_eq!(ease_out_cubic(2.0), 1.0);

        let a = ease_out_cubic(0.25);
        let b = ease_out_cubic(0.5);
        let c = ease_out_cubic(0.75);
        assert!(a > 0.25 && a < b && b < c && c < 1.0);
    }

    #[test]
    fn zero_idle_cost_when_settled_and_prunes_on_expiry() {
        let t0 = Instant::now();
        let mut anim = AnimationState::new();
        assert!(!anim.needs_high_fps(t0));
        assert_eq!(anim.copied_id(t0), None);
        assert_eq!(anim.clipboard_countdown_state(t0), None);

        // Trigger copy with 20s clipboard countdown
        anim.mark_copied(Some("detail:pw".into()), "GitHub".into(), 20, t0);
        assert!(anim.needs_high_fps(t0));
        assert_eq!(anim.copied_id(t0), Some("detail:pw"));

        // At 1.6s, inline copied morph expires, but 20s clipboard countdown is still active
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

        // After 20.1s, everything settles cleanly to idle (0% CPU)
        let t_done = t0 + Duration::from_millis(20_100);
        anim.step(t_done);
        assert_eq!(anim.clipboard_countdown_state(t_done), None);
        assert!(!anim.needs_high_fps(t_done));
    }

    #[test]
    fn strength_meter_converges_and_stops_ticking() {
        let mut t = Instant::now();
        let mut anim = AnimationState::new();
        anim.set_strength_target(0.80);
        assert!(anim.needs_high_fps(t));

        for _ in 0..80 {
            t += Duration::from_millis(16);
            anim.step(t);
        }
        assert!((anim.strength_displayed() - 0.80).abs() < 0.01);
        assert!(!anim.needs_high_fps(t));
    }
}
