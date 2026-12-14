//! Ray-tracing build scheduling: decides when a top-level build can be left out, and
//! gathers the evidence for the refit-versus-rebuild cadence (`docs/RT_PERF_PLAN.md`).
//!
//! Everything here is plain data and arithmetic, tested without a device.
//!
//! - `LARP_RT_TLAS_SKIP=1` (off by default, unmeasured): a title's top-level build whose
//!   instance descriptions are byte-identical to those of the build the standing structure
//!   came from, whose referenced bottom levels have not been written since, and whose
//!   standing structure is still that build, is not recorded: the structure on the card is
//!   already what the build would make. The CPU reads the descriptions as the title wrote
//!   them, which is what a build reads (`rt::job`). `LARP_RT_TLAS_SKIP_MAX=n` (default 30)
//!   forces a real build after `n` skips in a row, so a mistake can not outlive half a second.
//! - Always on, counters only: per-frame churn of the instances (how many descriptions
//!   differ from the previous build's), and full rebuilds of a bottom level whose layout is
//!   the one it was built with (candidates for refit or reuse). They feed `LARP_BENCH_LOG`.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Whether `LARP_RT_TLAS_SKIP` is on.
pub(crate) fn skip_enabled() -> bool {
    static ON: OnceLock<bool> = OnceLock::new();
    *ON.get_or_init(|| {
        let on = matches!(std::env::var("LARP_RT_TLAS_SKIP").as_deref().map(str::trim), Ok("1" | "on" | "true"));
        if on {
            tracing::warn!("rt: LARP_RT_TLAS_SKIP on (experimental): unchanged top-level builds are not recorded");
        }
        on
    })
}

fn max_run() -> u32 {
    static N: OnceLock<u32> = OnceLock::new();
    *N.get_or_init(|| {
        std::env::var("LARP_RT_TLAS_SKIP_MAX").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(30)
    })
}

/// A 64-bit hash of `bytes` (multiply-xor over 8-byte words; not cryptographic).
pub(crate) fn hash_bytes(bytes: &[u8]) -> u64 {
    const K: u64 = 0x9E37_79B9_7F4A_7C15;
    let mut h = 0xCBF2_9CE4_8422_2325u64 ^ (bytes.len() as u64).wrapping_mul(K);
    let mut chunks = bytes.chunks_exact(8);
    for c in &mut chunks {
        let w = u64::from_le_bytes(c.try_into().unwrap());
        h = (h ^ w).wrapping_mul(K);
        h ^= h >> 32;
    }
    let mut tail = [0u8; 8];
    tail[..chunks.remainder().len()].copy_from_slice(chunks.remainder());
    h = (h ^ u64::from_le_bytes(tail)).wrapping_mul(K);
    h ^ (h >> 29)
}

/// What a top-level build's inputs were, as read when it was asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Observation {
    count: u32,
    /// Everything of the structure's shape besides the descriptions (flags, layout signature).
    shape: u64,
    digest: u64,
    /// Each instance description's hash.
    instances: Vec<u64>,
    /// Each distinct bottom level the descriptions name, with its epoch when read.
    bottoms: Vec<(u64, u64)>,
    /// Descriptions that differ from the previous build's at the same index.
    pub(crate) changed: u32,
}

/// What to do with a top-level build.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Decision {
    Build,
    Skip,
}

struct Entry {
    obs: Observation,
    /// The generation (`rt::Generation::build`) the observation's build made.
    build: u64,
    run: u32,
}

#[derive(Default)]
pub(crate) struct Scheduler {
    /// A bottom level's last write, by title address; a value of a counter that only grows.
    epochs: BTreeMap<u64, u64>,
    clock: u64,
    tops: BTreeMap<u64, Entry>,
    /// A bottom level's layout signature and how many times it was built in full in a row.
    bottoms: BTreeMap<u64, (u64, u32)>,
}

const EPOCHS_MOST: usize = 1 << 20;

impl Scheduler {
    /// A structure at `at` was written, replaced or dropped.
    pub(crate) fn touch(&mut self, at: u64) {
        if self.epochs.len() >= EPOCHS_MOST {
            // Every snapshot not 0 then differs; one of 0 means untouched, and a touch makes it > 0.
            self.epochs.clear();
        }
        self.clock += 1;
        self.epochs.insert(at, self.clock);
    }

    fn epoch(&self, at: u64) -> u64 {
        self.epochs.get(&at).copied().unwrap_or(0)
    }

    /// Reads a top-level build's `count` 64-byte descriptions (`bytes`) for the structure at
    /// `dest`; `shape` is whatever else decides the structure's layout and flags.
    pub(crate) fn observe(&self, dest: u64, bytes: &[u8], count: u32, shape: u64) -> Observation {
        let instances: Vec<u64> = bytes.chunks_exact(64).take(count as usize).map(hash_bytes).collect();
        let mut bottoms: Vec<u64> = bytes
            .chunks_exact(64)
            .take(count as usize)
            .map(|d| u64::from_le_bytes(d[56..64].try_into().unwrap()))
            .filter(|&a| a != 0)
            .collect();
        bottoms.sort_unstable();
        bottoms.dedup();
        let bottoms: Vec<(u64, u64)> = bottoms.into_iter().map(|a| (a, self.epoch(a))).collect();
        let changed = match self.tops.get(&dest) {
            Some(e) if e.obs.instances.len() == instances.len() => {
                e.obs.instances.iter().zip(&instances).filter(|(a, b)| a != b).count() as u32
            }
            _ => count,
        };
        Observation { count, shape, digest: hash_bytes(bytes), instances, bottoms, changed }
    }

    /// Whether the build described by `obs` for `dest` can be left out, `standing` being the
    /// generation now current there. A `Skip` counts one in a row; reaching the limit builds.
    pub(crate) fn decide(&mut self, dest: u64, obs: &Observation, standing: Option<u64>, limit: u32) -> Decision {
        let Some(e) = self.tops.get_mut(&dest) else { return Decision::Build };
        let same = standing == Some(e.build)
            && e.obs.count == obs.count
            && obs.count > 0
            && e.obs.shape == obs.shape
            && e.obs.digest == obs.digest
            && e.obs.instances == obs.instances
            && e.obs.bottoms.len() == obs.bottoms.len()
            && e.obs.bottoms.iter().all(|&(a, ep)| self.epochs.get(&a).copied().unwrap_or(0) == ep);
        if same && e.run < limit {
            e.run += 1;
            Decision::Skip
        } else {
            Decision::Build
        }
    }

    /// The build for `dest` that `obs` described was recorded, making generation `build`.
    pub(crate) fn built(&mut self, dest: u64, build: u64, obs: Observation) {
        self.tops.insert(dest, Entry { obs, build, run: 0 });
    }

    /// `dest` is gone (freed or discarded).
    pub(crate) fn forget(&mut self, dest: u64) {
        self.tops.remove(&dest);
        self.bottoms.remove(&dest);
    }

    /// A bottom level at `dest` with layout signature `sig` was built; true if it was built in
    /// full before with the same layout (a refit, or nothing, may have done).
    pub(crate) fn bottom_built(&mut self, dest: u64, sig: u64, full: bool) -> bool {
        let e = self.bottoms.entry(dest).or_insert((sig, 0));
        let repeat = full && e.0 == sig && e.1 > 0;
        if e.0 != sig {
            *e = (sig, 0);
        }
        if full {
            e.1 = e.1.saturating_add(1);
        } else {
            e.1 = 0;
        }
        repeat
    }
}

/// Consecutive refits a top level may take before a full rebuild, from the share of its
/// instances that changed since the previous build (permille). More churn degrades a refit's
/// tree sooner, so it is rebuilt sooner. Policy only: nothing calls it yet (the cadence is the
/// title's), the counters say what it would have done.
#[cfg_attr(not(test), allow(dead_code))]
pub(crate) fn refit_budget(changed_permille: u32) -> u32 {
    match changed_permille {
        0..=9 => 64,
        10..=49 => 32,
        50..=199 => 16,
        _ => 8,
    }
}

static SCHED: Mutex<Option<Scheduler>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Scheduler) -> R) -> R {
    let mut g = SCHED.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    f(g.get_or_insert_with(Scheduler::default))
}

/// Counters: instances read, changed; top builds asked, skipped; bottom full rebuilds with an
/// unchanged layout.
static STATS: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

/// Cumulative `[instances, changed, tops asked, tops skipped, repeated full bottom builds]`.
pub(crate) fn totals() -> [u64; 5] {
    std::array::from_fn(|i| STATS[i].load(Relaxed))
}

pub(crate) fn touch(at: u64) {
    with(|s| s.touch(at));
}

pub(crate) fn forget(at: u64) {
    with(|s| s.forget(at));
}

/// Reads and judges a top-level build; `None` if its descriptions are unreadable.
pub(crate) fn consider(dest: u64, source: u64, count: u32, shape: u64, standing: Option<u64>) -> Option<(Decision, Observation)> {
    if count == 0 || count > 1 << 16 {
        return None;
    }
    let mut bytes = vec![0u8; count as usize * 64];
    if !crate::host::read_title(source as *const u8, &mut bytes) {
        return None;
    }
    with(|s| {
        let obs = s.observe(dest, &bytes, count, shape);
        STATS[0].fetch_add(u64::from(count), Relaxed);
        STATS[1].fetch_add(u64::from(obs.changed), Relaxed);
        STATS[2].fetch_add(1, Relaxed);
        let d = if skip_enabled() { s.decide(dest, &obs, standing, max_run()) } else { Decision::Build };
        if d == Decision::Skip {
            STATS[3].fetch_add(1, Relaxed);
        }
        Some((d, obs))
    })
}

pub(crate) fn top_built(dest: u64, build: u64, obs: Observation) {
    with(|s| s.built(dest, build, obs));
}

pub(crate) fn bottom_built(dest: u64, sig: u64, full: bool) {
    if with(|s| s.bottom_built(dest, sig, full)) {
        STATS[4].fetch_add(1, Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desc(id: u8, bottom: u64) -> [u8; 64] {
        let mut d = [0u8; 64];
        d[0] = id;
        d[56..64].copy_from_slice(&bottom.to_le_bytes());
        d
    }

    fn scene(ids: &[(u8, u64)]) -> Vec<u8> {
        ids.iter().flat_map(|&(i, b)| desc(i, b)).collect()
    }

    #[test]
    fn hash_sees_every_byte_and_the_length() {
        let a = [1u8; 13];
        let mut b = a;
        b[12] = 2;
        assert_ne!(hash_bytes(&a), hash_bytes(&b));
        assert_ne!(hash_bytes(&a), hash_bytes(&a[..12]));
        assert_eq!(hash_bytes(&a), hash_bytes(&a));
    }

    #[test]
    fn identical_scene_skips_until_the_limit() {
        let mut s = Scheduler::default();
        let bytes = scene(&[(1, 0x1000), (2, 0x2000)]);
        let o = s.observe(7, &bytes, 2, 5);
        assert_eq!(s.decide(7, &o, Some(1), 3), Decision::Build, "nothing built yet");
        s.built(7, 1, o);
        let o = s.observe(7, &bytes, 2, 5);
        assert_eq!(o.changed, 0);
        for _ in 0..3 {
            assert_eq!(s.decide(7, &o, Some(1), 3), Decision::Skip);
        }
        assert_eq!(s.decide(7, &o, Some(1), 3), Decision::Build, "limit forces a build");
    }

    #[test]
    fn a_changed_instance_a_written_bottom_or_a_new_generation_builds() {
        let mut s = Scheduler::default();
        let bytes = scene(&[(1, 0x1000), (2, 0x2000)]);
        let o = s.observe(7, &bytes, 2, 5);
        s.built(7, 1, o.clone());
        // changed description
        let moved = scene(&[(1, 0x1000), (3, 0x2000)]);
        let o2 = s.observe(7, &moved, 2, 5);
        assert_eq!(o2.changed, 1);
        assert_eq!(s.decide(7, &o2, Some(1), 9), Decision::Build);
        // other shape (flags)
        let o3 = s.observe(7, &bytes, 2, 6);
        assert_eq!(s.decide(7, &o3, Some(1), 9), Decision::Build);
        // not the generation recorded
        assert_eq!(s.decide(7, &o, Some(2), 9), Decision::Build);
        assert_eq!(s.decide(7, &o, None, 9), Decision::Build);
        // a bottom level written since the build
        s.touch(0x2000);
        let o4 = s.observe(7, &bytes, 2, 5);
        assert_eq!(s.decide(7, &o4, Some(1), 9), Decision::Build);
    }

    #[test]
    fn a_bottom_written_after_the_snapshot_blocks_the_skip() {
        let mut s = Scheduler::default();
        let bytes = scene(&[(1, 0x1000)]);
        let o = s.observe(7, &bytes, 1, 0);
        s.built(7, 1, o);
        s.touch(0x1000); // the bottom level is rebuilt after the top was observed
        let o = s.observe(7, &bytes, 1, 0);
        assert_eq!(s.decide(7, &o, Some(1), 9), Decision::Build);
    }

    #[test]
    fn untouched_bottoms_do_not_block_and_epoch_clear_is_safe() {
        let mut s = Scheduler::default();
        let bytes = scene(&[(1, 0x1000)]);
        s.touch(0x1000);
        let o = s.observe(7, &bytes, 1, 0);
        s.built(7, 1, o);
        s.epochs.extend((0..EPOCHS_MOST as u64).map(|i| (0x10_0000 + i, 1)));
        s.touch(0x1000); // clears, then stamps
        let o = s.observe(7, &bytes, 1, 0);
        assert_eq!(s.decide(7, &o, Some(1), 9), Decision::Build);
    }

    #[test]
    fn forget_and_empty_scenes_build() {
        let mut s = Scheduler::default();
        let bytes = scene(&[(1, 0x1000)]);
        let o = s.observe(7, &bytes, 1, 0);
        s.built(7, 1, o.clone());
        s.forget(7);
        assert_eq!(s.decide(7, &o, Some(1), 9), Decision::Build);
        let e = s.observe(8, &[], 0, 0);
        s.built(8, 1, e.clone());
        assert_eq!(s.decide(8, &e, Some(1), 9), Decision::Build);
    }

    #[test]
    fn repeated_full_bottom_builds_are_counted_by_layout() {
        let mut s = Scheduler::default();
        assert!(!s.bottom_built(1, 9, true));
        assert!(s.bottom_built(1, 9, true));
        assert!(!s.bottom_built(1, 8, true), "a new layout");
        assert!(!s.bottom_built(1, 8, false), "a refit is not a repeat");
        assert!(!s.bottom_built(1, 8, true), "refit reset the run");
    }

    #[test]
    fn refit_budget_falls_as_churn_rises() {
        let b: Vec<u32> = [0, 9, 10, 49, 50, 199, 200, 1000].map(refit_budget).to_vec();
        assert_eq!(b, [64, 64, 32, 32, 16, 16, 8, 8]);
    }
}
