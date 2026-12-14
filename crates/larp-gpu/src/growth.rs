//! A long-session growth watch: once a minute the process's private resident
//! memory and the card's use are sampled; when either has climbed by
//! [`GROW_MB`] or more over the last [`WINDOW`] minutes and is higher at
//! every one of the last three samples, one `warn` line says so (at most once
//! every [`WINDOW`] minutes), with both figures, so a log of a long session
//! shows when memory started to creep and which of the two did.
//!
//! Every [`HEALTH_MINUTES`] minutes one `info` line `health:` also gives the
//! two figures, so a log shows the memory trend of a session even when nothing
//! crept (the launcher's report bundle collects these lines).
//!
//! `LARP_GROWTH_WATCH=0` turns it off. It reads two counters a minute and
//! changes nothing.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Minutes of samples compared.
const WINDOW: usize = 10;
/// Minutes between the `health:` lines.
const HEALTH_MINUTES: u64 = 5;
/// The climb over the window that is said, in MB.
const GROW_MB: u64 = 1024;

/// Whether `series` (oldest first, one sample a minute) climbed by at least
/// `grow` over its whole length and is still rising over its last three.
pub(crate) fn creeping(series: &VecDeque<u64>, grow: u64) -> bool {
    if series.len() < WINDOW {
        return false;
    }
    let (first, last) = (series[0], series[series.len() - 1]);
    let n = series.len();
    last >= first + grow && series[n - 1] > series[n - 2] && series[n - 2] > series[n - 3]
}

struct State {
    at: Instant,
    ram: VecDeque<u64>,
    vram: VecDeque<u64>,
    said: Option<Instant>,
    samples: u64,
}

static STATE: Mutex<Option<State>> = Mutex::new(None);

fn enabled() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var("LARP_GROWTH_WATCH").map_or(true, |v| v.trim() != "0"))
}

/// Called with every present.
pub(crate) fn tick() {
    if !enabled() {
        return;
    }
    let mut held = STATE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let s = held.get_or_insert_with(|| State {
        at: Instant::now(),
        ram: VecDeque::new(),
        vram: VecDeque::new(),
        said: None,
        samples: 0,
    });
    if s.at.elapsed() < Duration::from_secs(60) {
        return;
    }
    s.at = Instant::now();
    let ram = crate::host::private_resident() >> 20;
    let vram = crate::host::host().and_then(|h| h.video_memory()).map_or(0, |[_, used, ..]| used >> 20);
    for (series, v) in [(&mut s.ram, ram), (&mut s.vram, vram)] {
        series.push_back(v);
        if series.len() > WINDOW {
            series.pop_front();
        }
    }
    s.samples += 1;
    if s.samples % HEALTH_MINUTES == 0 {
        tracing::info!("health: private RAM {ram} MB, card use {vram} MB");
    }
    let quiet = s.said.is_some_and(|t| t.elapsed() < Duration::from_secs(60 * WINDOW as u64));
    if !quiet && (creeping(&s.ram, GROW_MB) || creeping(&s.vram, GROW_MB)) {
        s.said = Some(Instant::now());
        tracing::warn!(
            "memory growth: over the last {WINDOW} minutes private RAM went {} -> {} MB and the card's use {} -> {} MB; \
             at least one of them is still rising (LARP_GROWTH_WATCH=0 turns this off)",
            s.ram.front().copied().unwrap_or(0),
            ram,
            s.vram.front().copied().unwrap_or(0),
            vram
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(v: &[u64]) -> VecDeque<u64> {
        v.iter().copied().collect()
    }

    #[test]
    fn a_steady_climb_is_creeping() {
        let up: Vec<u64> = (0..10).map(|i| 4000 + i * 200).collect();
        assert!(creeping(&series(&up), 1024));
    }

    #[test]
    fn a_plateau_or_a_short_series_is_not() {
        assert!(!creeping(&series(&[4000; 10]), 1024));
        assert!(!creeping(&series(&[4000, 6000, 8000]), 1024));
        // Climbed and then fell back: not still rising.
        let mut hump: Vec<u64> = (0..8).map(|i| 4000 + i * 400).collect();
        hump.extend([6000, 5500]);
        assert!(!creeping(&series(&hump), 1024));
    }

    #[test]
    fn a_small_climb_is_not() {
        let slow: Vec<u64> = (0..10).map(|i| 4000 + i * 10).collect();
        assert!(!creeping(&series(&slow), 1024));
    }
}
