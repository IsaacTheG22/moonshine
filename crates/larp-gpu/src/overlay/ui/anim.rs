//! The menu's animation clock and tweens. Everything is driven by the
//! menu's own clock (seconds it has been animating, each frame's step
//! clamped so a stall never skips an animation), and nothing runs while
//! nothing moves: [`Tween::active`] says whether a value still travels.

use std::time::Instant;

/// The longest step of the clock, in seconds.
pub(crate) const MAX_STEP: f32 = 0.05;

/// The easing curves the menu uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ease {
    #[allow(dead_code)]
    Linear,
    /// Quick start, soft landing: the default for movement.
    OutCubic,
    /// Slow-fast-slow: for things that cross the panel.
    #[allow(dead_code)]
    InOutCubic,
    /// A little overshoot, for knobs and pills that land.
    OutBack,
    /// Very soft landing: scrolling.
    OutQuint,
}

impl Ease {
    pub(crate) fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::OutCubic => 1.0 - (1.0 - t).powi(3),
            Ease::InOutCubic => {
                if t < 0.5 {
                    4.0 * t * t * t
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
                }
            }
            Ease::OutBack => {
                const C1: f32 = 1.2;
                const C3: f32 = C1 + 1.0;
                1.0 + C3 * (t - 1.0).powi(3) + C1 * (t - 1.0).powi(2)
            }
            Ease::OutQuint => 1.0 - (1.0 - t).powi(5),
        }
    }
}

/// The menu's clock: seconds of animation, advanced by real time clamped to
/// [`MAX_STEP`] a frame.
#[derive(Debug, Default)]
pub(crate) struct Clock {
    last: Option<Instant>,
    now: f32,
}

impl Clock {
    pub(crate) fn now(&self) -> f32 {
        self.now
    }

    /// Advances by the real time since the last call (none for the first),
    /// clamped; returns the step.
    pub(crate) fn tick(&mut self, at: Instant) -> f32 {
        let dt = self.last.map_or(0.0, |l| at.saturating_duration_since(l).as_secs_f32());
        self.last = Some(at);
        self.step(dt)
    }

    /// Advances by `dt` seconds, clamped.
    pub(crate) fn step(&mut self, dt: f32) -> f32 {
        let dt = dt.clamp(0.0, MAX_STEP);
        self.now += dt;
        dt
    }

    /// Forgets the last frame's time: the next tick takes no step (the menu
    /// was idle and the first frame after it must not jump).
    pub(crate) fn rest(&mut self) {
        self.last = None;
    }
}

/// A value travelling from where it was to a target over a time, by a
/// curve. Retargeting mid-flight starts from where the value is now.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tween {
    from: f32,
    to: f32,
    start: f32,
    dur: f32,
    ease: Ease,
}

impl Tween {
    pub(crate) fn at(v: f32) -> Self {
        Self { from: v, to: v, start: 0.0, dur: 0.0, ease: Ease::OutCubic }
    }

    #[cfg(test)]
    pub(crate) fn target(&self) -> f32 {
        self.to
    }

    pub(crate) fn value(&self, now: f32) -> f32 {
        if self.dur <= 0.0 {
            return self.to;
        }
        let t = (now - self.start) / self.dur;
        if t >= 1.0 {
            self.to
        } else {
            self.from + (self.to - self.from) * self.ease.apply(t)
        }
    }

    pub(crate) fn active(&self, now: f32) -> bool {
        self.dur > 0.0 && now - self.start < self.dur
    }

    /// Heads for `to` from the present value. A target it already heads for
    /// is left alone (so a repeated retarget does not restart the curve);
    /// a zero duration jumps.
    pub(crate) fn go(&mut self, now: f32, to: f32, dur: f32, ease: Ease) {
        if (self.to - to).abs() < 1e-4 {
            return;
        }
        self.from = self.value(now);
        self.to = to;
        self.start = now;
        self.dur = dur;
        self.ease = ease;
    }

    /// Sets the value at once.
    pub(crate) fn jump(&mut self, v: f32) {
        *self = Self::at(v);
    }

    /// A pulse: from `peak` to `to` (a flash that fades).
    pub(crate) fn flash(&mut self, now: f32, peak: f32, to: f32, dur: f32) {
        self.from = peak;
        self.to = to;
        self.start = now;
        self.dur = dur;
        self.ease = Ease::OutCubic;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_zero_end_at_one_and_never_go_backwards_except_the_overshoot() {
        for ease in [Ease::Linear, Ease::OutCubic, Ease::InOutCubic, Ease::OutBack, Ease::OutQuint] {
            assert!(ease.apply(0.0).abs() < 1e-6, "{ease:?}");
            assert!((ease.apply(1.0) - 1.0).abs() < 1e-6, "{ease:?}");
            assert_eq!(ease.apply(-3.0), ease.apply(0.0));
            assert_eq!(ease.apply(9.0), ease.apply(1.0));
            if ease != Ease::OutBack {
                let mut last = 0.0;
                for i in 0..=100 {
                    let v = ease.apply(i as f32 / 100.0);
                    assert!(v >= last - 1e-6, "{ease:?} at {i}");
                    last = v;
                }
            }
        }
        assert!((1..100).any(|i| Ease::OutBack.apply(i as f32 / 100.0) > 1.0), "it overshoots");
        assert!(Ease::OutCubic.apply(0.5) > 0.8, "ease-out is fast first");
    }

    #[test]
    fn a_tween_travels_completes_and_reports_activity() {
        let mut t = Tween::at(0.0);
        assert!(!t.active(0.0));
        t.go(1.0, 10.0, 0.5, Ease::Linear);
        assert!(t.active(1.2));
        assert_eq!(t.value(1.0), 0.0);
        assert!((t.value(1.25) - 5.0).abs() < 1e-4);
        assert_eq!(t.value(1.5), 10.0);
        assert!(!t.active(1.5));
        assert_eq!(t.value(9.0), 10.0);
    }

    #[test]
    fn retargeting_mid_flight_starts_from_where_the_value_is() {
        let mut t = Tween::at(0.0);
        t.go(0.0, 10.0, 1.0, Ease::Linear);
        let mid = t.value(0.5);
        assert!((mid - 5.0).abs() < 1e-4);
        t.go(0.5, 0.0, 1.0, Ease::Linear);
        assert!((t.value(0.5) - mid).abs() < 1e-4, "no jump at the retarget");
        assert!((t.value(1.0) - 2.5).abs() < 1e-4, "heads back");
        assert_eq!(t.value(1.5), 0.0);
        // The same target again does not restart the curve.
        let before = t.value(1.2);
        t.go(1.2, 0.0, 1.0, Ease::Linear);
        assert_eq!(t.value(1.2), before);
    }

    #[test]
    fn a_zero_duration_jumps_and_a_flash_fades_out() {
        let mut t = Tween::at(1.0);
        t.go(2.0, 5.0, 0.0, Ease::OutCubic);
        assert_eq!(t.value(2.0), 5.0);
        assert!(!t.active(2.0));
        t.flash(3.0, 1.0, 0.0, 0.4);
        assert_eq!(t.value(3.0), 1.0);
        assert_eq!(t.value(3.4), 0.0);
        t.jump(0.25);
        assert_eq!(t.value(0.0), 0.25);
    }

    #[test]
    fn the_clock_clamps_each_step_and_forgets_idle_time() {
        let mut clock = Clock::default();
        let t0 = Instant::now();
        assert_eq!(clock.tick(t0), 0.0);
        let dt = clock.tick(t0 + std::time::Duration::from_secs(5));
        assert_eq!(dt, MAX_STEP);
        assert_eq!(clock.now(), MAX_STEP);
        clock.rest();
        assert_eq!(clock.tick(t0 + std::time::Duration::from_secs(9)), 0.0);
        assert_eq!(clock.step(-1.0), 0.0);
    }
}
