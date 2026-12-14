//! `LARP_MEM_GOVERNOR=1` (off unless set): act on the card's memory before
//! its budget is crossed, not after (design: `docs/MEMORY_GOVERNOR_DESIGN.md`).
//!
//! `cardmem` raises streaming pressure once the use is over its target. Past
//! the budget Windows evicts resident heaps and frame times can jump and stay
//! there, so a card that is climbing towards its target gets the same
//! pressure early: [`Governor::step`] looks at the last frames' use, projects
//! it [`HORIZON`] frames ahead, and when the projection passes the target
//! while the use is already within two reserves of it, it asks for the
//! pressure floor `cardmem` gives a card over target ([`Plan::floor`]) and for
//! idle spare heaps to be trimmed ([`Plan::trim`]). It lets go only after the
//! projection has stayed below the target less a reserve for [`CALM`]
//! frames (hysteresis, so a card hovering at the line does not flap).
//!
//! The step is pure (the caller passes the figures), so it is tested with
//! synthetic series.

use std::collections::VecDeque;

/// Frames of use kept for the projection.
const WINDOW: usize = 120;
/// Frames ahead the use is projected.
const HORIZON: u64 = 600;
/// Calm frames before an early request ends.
const CALM: u32 = 300;
/// The fewest samples a projection needs.
const LEAST: usize = 30;

/// What the governor asks for this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct Plan {
    /// The streaming pressure floor to apply (0: none).
    pub(crate) floor: u32,
    /// Trim idle spare heaps now.
    pub(crate) trim: bool,
}

#[derive(Default)]
pub(crate) struct Governor {
    /// `(frame, used bytes)`, oldest first.
    samples: VecDeque<(u64, u64)>,
    early: bool,
    calm: u32,
}

/// `LARP_MEM_GOVERNOR=1`.
pub(crate) fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        let on = matches!(std::env::var("LARP_MEM_GOVERNOR").as_deref().map(str::trim), Ok("1" | "on"));
        if on {
            tracing::info!("memory governor: on, pressure starts before the card reaches its target");
        }
        on
    })
}

impl Governor {
    /// The use projected [`HORIZON`] frames past the newest sample: the newest
    /// use plus the climb between the means of the oldest and newest thirds
    /// of the window, per frame, over the horizon. Never below the newest use
    /// when climbing, never above it when not.
    fn projected(&self) -> Option<u64> {
        let n = self.samples.len();
        if n < LEAST {
            return None;
        }
        let third = n / 3;
        let mean = |it: &mut dyn Iterator<Item = &(u64, u64)>| {
            let (mut f, mut u, mut c) = (0u128, 0u128, 0u128);
            for &(frame, used) in it {
                f += u128::from(frame);
                u += u128::from(used);
                c += 1;
            }
            (f / c, u / c)
        };
        let (f0, u0) = mean(&mut self.samples.iter().take(third));
        let (f1, u1) = mean(&mut self.samples.iter().skip(n - third));
        let newest = self.samples[n - 1].1;
        if f1 <= f0 || u1 <= u0 {
            return Some(newest);
        }
        let per_frame = (u1 - u0) as f64 / (f1 - f0) as f64;
        Some(newest.saturating_add((per_frame * HORIZON as f64) as u64))
    }

    /// One frame's step with the frame's figures: `used` and `target` of the
    /// card, and its `reserve` (`Figures::reserve`). `floor_when_early` is the
    /// pressure floor to ask for (`cardmem`'s level for a card over target).
    pub(crate) fn step(&mut self, frame: u64, used: u64, target: u64, reserve: u64, floor_when_early: u32) -> Plan {
        if self.samples.back().is_some_and(|&(f, _)| f == frame) {
            self.samples.pop_back();
        }
        self.samples.push_back((frame, used));
        if self.samples.len() > WINDOW {
            self.samples.pop_front();
        }
        let Some(projected) = self.projected() else { return Plan::default() };
        let near = used >= target.saturating_sub(reserve.saturating_mul(2));
        if projected > target && near {
            self.early = true;
            self.calm = 0;
        } else if self.early {
            if projected < target.saturating_sub(reserve) {
                self.calm += 1;
                if self.calm >= CALM {
                    self.early = false;
                    self.calm = 0;
                }
            } else {
                self.calm = 0;
            }
        }
        if self.early && used <= target {
            Plan { floor: floor_when_early, trim: true }
        } else {
            // Over the target `cardmem` already acts; nothing to add.
            Plan::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GIB: u64 = 1 << 30;
    const TARGET: u64 = 14 * GIB;
    const RESERVE: u64 = GIB;

    fn run(g: &mut Governor, start: u64, frames: std::ops::Range<u64>, used: impl Fn(u64) -> u64) -> Vec<(u64, Plan)> {
        let _ = start;
        frames.map(|f| (f, g.step(f, used(f), TARGET, RESERVE, 2))).collect()
    }

    #[test]
    fn a_steady_card_gets_nothing() {
        let mut g = Governor::default();
        let plans = run(&mut g, 0, 0..2000, |_| 10 * GIB);
        assert!(plans.iter().all(|(_, p)| *p == Plan::default()));
        // Even steady near the target: no climb, no projection past it.
        let mut g = Governor::default();
        let plans = run(&mut g, 0, 0..2000, |_| TARGET - GIB / 2);
        assert!(plans.iter().all(|(_, p)| *p == Plan::default()));
    }

    #[test]
    fn a_climb_towards_the_target_is_answered_before_it_is_crossed() {
        let mut g = Governor::default();
        // 9 GiB rising 1 MiB a frame: crosses 14 GiB at frame 5120.
        let plans = run(&mut g, 0, 0..5120, |f| 9 * GIB + f * (1 << 20));
        let first = plans.iter().find(|(_, p)| p.floor != 0).map(|(f, _)| *f).expect("answered");
        assert!(first < 5120, "early: {first}");
        assert!(first >= 5120 - 2 * 1024, "only once within two reserves of the target: {first}");
        assert!(plans[first as usize].1.trim);
    }

    #[test]
    fn it_lets_go_only_after_a_calm_stretch_and_does_not_flap() {
        let mut g = Governor::default();
        let climb = run(&mut g, 0, 0..5000, |f| 9 * GIB + f * (1 << 20));
        assert!(climb.last().unwrap().1.floor != 0);
        // The use falls back to 8 GiB and stays: asks for a while, then stops.
        let calm = run(&mut g, 0, 5000..7000, |_| 8 * GIB);
        let last_asked = calm.iter().rposition(|(_, p)| p.floor != 0);
        let released = calm.iter().position(|(_, p)| p.floor == 0).expect("released");
        assert!(released + 1 >= CALM as usize, "held for the calm stretch: {released}");
        assert!(last_asked.is_none_or(|l| l < released), "no flapping after release");
    }

    #[test]
    fn over_the_target_it_adds_nothing_to_what_cardmem_does() {
        let mut g = Governor::default();
        let plans = run(&mut g, 0, 0..400, |f| TARGET + f * (1 << 20));
        assert!(plans.iter().all(|(_, p)| *p == Plan::default()));
    }

    #[test]
    fn too_few_samples_give_nothing() {
        let mut g = Governor::default();
        let plans = run(&mut g, 0, 0..LEAST as u64 - 1, |f| TARGET - f);
        assert!(plans.iter().all(|(_, p)| *p == Plan::default()));
    }
}
