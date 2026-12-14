//! Pure policies for the host's ray-tracing acceleration structures: refit or rebuild
//! (`RT1`), which builds fit a frame's budget (`RT2`), and the key under which identical
//! geometry shares one structure (`RT4`). See `docs/TRANSLATION_REWRITE_PLAN.md` section 7.1.
//!
//! Nothing here touches D3D12; `larp-gpu` asks these functions what to do. They are
//! deterministic so that they are tested exhaustively, and each is behind a switch there
//! (`LARP_RT_REFIT`, `LARP_RT_SCHED`, `LARP_RT_BLAS_DEDUP`, default off until measured).

/// What happened to one bottom-level structure since it was last built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct History {
    /// Builds of this structure with `ALLOW_UPDATE` set can be refitted.
    pub allows_update: bool,
    /// Frames since the last full build.
    pub frames_since_build: u32,
    /// Refits since the last full build.
    pub refits_since_build: u32,
    /// Bounds volume at the last full build and now (any consistent unit).
    pub volume_at_build: f64,
    pub volume_now: f64,
    /// The vertex or index count changed, or the topology (index data) did.
    pub topology_changed: bool,
}

/// Limits of the refit policy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RefitLimits {
    /// Rebuild after this many refits in a row: refitting degrades tree quality.
    pub max_refits: u32,
    /// Rebuild when the bounds volume grew past this ratio of the build's.
    pub max_growth: f64,
}

impl Default for RefitLimits {
    fn default() -> Self {
        RefitLimits { max_refits: 30, max_growth: 1.5 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Build {
    /// Nothing changed: keep the structure.
    Keep,
    Refit,
    Rebuild,
}

/// Whether a structure whose inputs `changed` is kept, refitted or rebuilt.
pub fn refit_or_rebuild(h: &History, changed: bool, limits: RefitLimits) -> Build {
    if !changed {
        return Build::Keep;
    }
    let grown = h.volume_at_build > 0.0 && h.volume_now / h.volume_at_build > limits.max_growth;
    let never_built = h.frames_since_build == u32::MAX;
    if !h.allows_update || h.topology_changed || h.refits_since_build >= limits.max_refits || grown || never_built {
        Build::Rebuild
    } else {
        Build::Refit
    }
}

/// A build waiting to be done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pending {
    pub id: u64,
    /// Estimated GPU microseconds.
    pub cost_us: u32,
    /// Needed by this frame's top-level structure (in view or in ray reach).
    pub needed: bool,
    /// Frames it has already waited.
    pub waited: u32,
}

/// Chooses the builds for this frame: every needed build and every build that has waited
/// `max_wait` frames goes (a deferred build is never starved), the rest in order of
/// waiting time while they fit `budget_us`. Returns the ids to build, in submission order
/// (needed first, then longest waiting, ties by id so the order is deterministic).
pub fn schedule(pending: &[Pending], budget_us: u32, max_wait: u32) -> Vec<u64> {
    let mut order: Vec<&Pending> = pending.iter().collect();
    order.sort_by(|a, b| {
        let forced = |p: &Pending| p.needed || p.waited >= max_wait;
        forced(b)
            .cmp(&forced(a))
            .then(b.waited.cmp(&a.waited))
            .then(a.id.cmp(&b.id))
    });
    let mut spent = 0u64;
    let mut out = Vec::new();
    for p in order {
        let forced = p.needed || p.waited >= max_wait;
        if forced || spent + u64::from(p.cost_us) <= u64::from(budget_us) {
            spent += u64::from(p.cost_us);
            out.push(p.id);
        }
    }
    out
}

/// The sharing key of a bottom-level build: FNV-1a over everything that decides its result.
/// Two builds with equal keys may share one structure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BlasKey(pub u64);

pub fn blas_key(flags: u32, geometries: &[Geometry<'_>]) -> BlasKey {
    let mut h = 0xcbf2_9ce4_8422_2325u64;
    let mut eat = |bytes: &[u8]| {
        for &b in bytes {
            h ^= u64::from(b);
            h = h.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    eat(&flags.to_le_bytes());
    eat(&(geometries.len() as u32).to_le_bytes());
    for g in geometries {
        eat(&[g.opaque as u8]);
        eat(&g.vertex_stride.to_le_bytes());
        eat(&(g.vertices.len() as u64).to_le_bytes());
        eat(g.vertices);
        eat(&(g.indices.len() as u64).to_le_bytes());
        eat(g.indices);
    }
    BlasKey(h)
}

/// One geometry of a build, as bytes.
#[derive(Clone, Copy, Debug)]
pub struct Geometry<'a> {
    pub opaque: bool,
    pub vertex_stride: u32,
    pub vertices: &'a [u8],
    pub indices: &'a [u8],
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hist() -> History {
        History {
            allows_update: true,
            frames_since_build: 3,
            refits_since_build: 2,
            volume_at_build: 10.0,
            volume_now: 11.0,
            topology_changed: false,
        }
    }

    #[test]
    fn unchanged_inputs_keep_the_structure() {
        assert_eq!(refit_or_rebuild(&hist(), false, RefitLimits::default()), Build::Keep);
    }

    #[test]
    fn moved_vertices_refit_until_a_limit() {
        let l = RefitLimits::default();
        assert_eq!(refit_or_rebuild(&hist(), true, l), Build::Refit);
        assert_eq!(refit_or_rebuild(&History { refits_since_build: 30, ..hist() }, true, l), Build::Rebuild);
        assert_eq!(refit_or_rebuild(&History { volume_now: 16.0, ..hist() }, true, l), Build::Rebuild);
        assert_eq!(refit_or_rebuild(&History { volume_now: 15.0, ..hist() }, true, l), Build::Refit);
        assert_eq!(refit_or_rebuild(&History { allows_update: false, ..hist() }, true, l), Build::Rebuild);
        assert_eq!(refit_or_rebuild(&History { topology_changed: true, ..hist() }, true, l), Build::Rebuild);
        assert_eq!(refit_or_rebuild(&History { frames_since_build: u32::MAX, ..hist() }, true, l), Build::Rebuild);
        assert_eq!(refit_or_rebuild(&History { volume_at_build: 0.0, ..hist() }, true, l), Build::Refit, "no ratio from an empty volume");
    }

    fn p(id: u64, cost_us: u32, needed: bool, waited: u32) -> Pending {
        Pending { id, cost_us, needed, waited }
    }

    #[test]
    fn needed_builds_always_go_and_the_rest_fit_the_budget() {
        let pending = [p(1, 500, false, 0), p(2, 900, true, 0), p(3, 300, false, 2), p(4, 400, false, 1)];
        // needed 2 (900) goes; then by waiting time: 3 (300) fits 1200, 4 (400) does not, 1 (500) does not.
        assert_eq!(schedule(&pending, 1200, 8), vec![2, 3]);
        assert_eq!(schedule(&pending, 0, 8), vec![2]);
        assert_eq!(schedule(&pending, 10_000, 8), vec![2, 3, 4, 1]);
    }

    #[test]
    fn a_deferred_build_is_never_starved() {
        let pending = [p(7, 5000, false, 8), p(8, 100, false, 0)];
        assert_eq!(schedule(&pending, 0, 8), vec![7], "waited the maximum: forced regardless of budget");
        let mut waited = 0;
        let mut built_at = None;
        for frame in 0..20 {
            let q = [p(1, 5000, false, waited)];
            if schedule(&q, 100, 8).contains(&1) {
                built_at = Some(frame);
                break;
            }
            waited += 1;
        }
        assert_eq!(built_at, Some(8));
    }

    #[test]
    fn scheduling_is_deterministic_in_ties() {
        let pending = [p(5, 10, false, 1), p(2, 10, false, 1), p(9, 10, false, 1)];
        assert_eq!(schedule(&pending, 20, 8), vec![2, 5]);
    }

    #[test]
    fn identical_geometry_shares_a_key_and_any_difference_splits_it() {
        let v = [1u8, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12];
        let i = [0u8, 0, 1, 0, 2, 0];
        let g = |vs: &'static [u8]| Geometry { opaque: true, vertex_stride: 12, vertices: vs, indices: &i };
        let a = blas_key(3, &[Geometry { vertices: &v, ..g(&[]) }]);
        assert_eq!(a, blas_key(3, &[Geometry { vertices: &v, ..g(&[]) }]));
        let mut v2 = v;
        v2[11] ^= 1;
        assert_ne!(a, blas_key(3, &[Geometry { vertices: &v2, ..g(&[]) }]));
        assert_ne!(a, blas_key(2, &[Geometry { vertices: &v, ..g(&[]) }]), "flags");
        assert_ne!(a, blas_key(3, &[Geometry { vertices: &v, opaque: false, ..g(&[]) }]), "opacity");
        assert_ne!(a, blas_key(3, &[Geometry { vertices: &v, ..g(&[]) }, Geometry { vertices: &v, ..g(&[]) }]), "count");
        // The boundary between vertex and index bytes is part of the key.
        let x = [1u8, 2, 3, 4];
        let k1 = blas_key(0, &[Geometry { opaque: true, vertex_stride: 4, vertices: &x[..2], indices: &x[2..] }]);
        let k2 = blas_key(0, &[Geometry { opaque: true, vertex_stride: 4, vertices: &x[..3], indices: &x[3..] }]);
        assert_ne!(k1, k2);
    }
}
