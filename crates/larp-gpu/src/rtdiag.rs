//! Evidence for the ray-traced shadow and black-block reports (upstream
//! #1601 #1553 #1487 #1757), available in a release build.
//!
//! - `LARP_DEBUG_RT_SHADOW=1`: once a second an `info` line says what the host
//!   builders did that second: top-level builds, bottom-level builds and
//!   updates, builds the layer refused or dropped, the time spent recording
//!   them, and the longest single recording. The same cumulative counts go to
//!   the per-frame benchmark log (`LARP_BENCH_LOG`), so a frame with dark
//!   blocks can be matched to the frame's builds.
//! - `LARP_RT_NO_UPDATES=top|all`: a safety net, off by default: the title's
//!   in-place updates of top-level (or all) acceleration structures are made
//!   full builds, which rules a stale or refitted TLAS in or out as the cause
//!   of blocks that come and go. Costs build time; not a fix by itself.
//!
//! Nothing here changes what is drawn unless `LARP_RT_NO_UPDATES` is set.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

/// What a record call did.
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Top,
    Bottom,
    Update,
    Rehydrate,
}

/// Cumulative since the start: top builds, bottom builds, updates,
/// rehydrates, record calls, microseconds recording, longest call in
/// microseconds, builds turned from updates by `LARP_RT_NO_UPDATES`.
static TOTALS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

pub(crate) fn count(kind: Kind) {
    TOTALS[kind as usize].fetch_add(1, Relaxed);
}

pub(crate) fn recorded(since: Instant) {
    let us = since.elapsed().as_micros() as u64;
    TOTALS[4].fetch_add(1, Relaxed);
    TOTALS[5].fetch_add(us, Relaxed);
    TOTALS[6].fetch_max(us, Relaxed);
}

/// Cumulative `[top, bottom, update, rehydrate, calls, record_us]`.
pub(crate) fn totals() -> [u64; 6] {
    [0, 1, 2, 3, 4, 5].map(|i| TOTALS[i].load(Relaxed))
}

/// Whether `LARP_DEBUG_RT_SHADOW` is on.
pub(crate) fn debugging() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = matches!(std::env::var("LARP_DEBUG_RT_SHADOW").as_deref().map(str::trim), Ok("1" | "on" | "true"));
        if on {
            tracing::info!("rt debug: LARP_DEBUG_RT_SHADOW on, one line a second of host ray-tracing builds");
        }
        on
    })
}

/// How `LARP_RT_NO_UPDATES` rewrites updates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum NoUpdates {
    Off,
    Top,
    All,
}

pub(crate) fn parse_no_updates(v: Option<&str>) -> NoUpdates {
    match v.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        Some("top" | "tlas" | "1" | "on") => NoUpdates::Top,
        Some("all") => NoUpdates::All,
        _ => NoUpdates::Off,
    }
}

fn no_updates() -> NoUpdates {
    static MODE: OnceLock<NoUpdates> = OnceLock::new();
    *MODE.get_or_init(|| {
        let m = parse_no_updates(std::env::var("LARP_RT_NO_UPDATES").ok().as_deref());
        if m != NoUpdates::Off {
            tracing::warn!("rt debug: LARP_RT_NO_UPDATES={m:?}: in-place updates are made full builds");
        }
        m
    })
}

/// Whether a request for an in-place update of a structure (`top`: a TLAS)
/// is made a full build instead.
pub(crate) fn full_instead(top: bool) -> bool {
    let full = match no_updates() {
        NoUpdates::Off => false,
        NoUpdates::Top => top,
        NoUpdates::All => true,
    };
    if full {
        TOTALS[7].fetch_add(1, Relaxed);
    }
    full
}

/// Called with every present: the once-a-second line.
pub(crate) fn second() {
    if !debugging() {
        return;
    }
    static LAST: OnceLock<std::sync::Mutex<(Instant, [u64; 8])>> = OnceLock::new();
    let last = LAST.get_or_init(|| std::sync::Mutex::new((Instant::now(), [0; 8])));
    let mut l = last.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if l.0.elapsed().as_secs() < 1 {
        return;
    }
    let now: [u64; 8] = std::array::from_fn(|i| TOTALS[i].load(Relaxed));
    let d: [u64; 8] = std::array::from_fn(|i| now[i].saturating_sub(l.1[i]));
    TOTALS[6].store(0, Relaxed);
    *l = (Instant::now(), now);
    tracing::info!(
        "rt debug: last second: top-level builds {}, bottom-level builds {}, updates {}, rehydrates {}, record \
         calls {}, recording {:.1} ms (longest call {:.1} ms), updates made full builds {}",
        d[0],
        d[1],
        d[2],
        d[3],
        d[4],
        d[5] as f64 / 1e3,
        now[6] as f64 / 1e3,
        d[7]
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_updates_values() {
        assert_eq!(parse_no_updates(None), NoUpdates::Off);
        assert_eq!(parse_no_updates(Some("0")), NoUpdates::Off);
        assert_eq!(parse_no_updates(Some(" TOP ")), NoUpdates::Top);
        assert_eq!(parse_no_updates(Some("all")), NoUpdates::All);
    }
}
