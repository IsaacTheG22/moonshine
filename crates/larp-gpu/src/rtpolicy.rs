//! Pure ray-tracing policies, tested without a device (`docs/RT_PERF_PLAN.md`). Each has its
//! own off-by-default switch name reserved here; NONE is wired to the build path yet (the switches do
//! not exist until the wiring lands, see the plan, section 6).
//!
//! - [`rebuild_due`] (`LARP_RT_CADENCE=1`): refit-versus-rebuild cadence by instance churn.
//! - [`cull`] (`LARP_RT_CULL=1`): which instances lie outside every RT pass's range.
//! - [`ray_flags`] (`LARP_RT_FLAGS=1`): the DXR ray flags a pass kind may always add.

/// Whether a top level that has been refitted `refits` times in a row since its last full
/// build is rebuilt now, given that `changed` of its `total` instances changed since the
/// previous build. The budget falls as churn rises ([`crate::rtsched::refit_budget`]); a
/// structure that grew or shrank (`total` differs from the build's `built_total`) rebuilds.
pub(crate) fn rebuild_due(refits: u32, changed: u32, total: u32, built_total: u32) -> bool {
    if total != built_total {
        return true;
    }
    let permille = if total == 0 { 0 } else { (u64::from(changed) * 1000 / u64::from(total)) as u32 };
    refits >= crate::rtsched::refit_budget(permille)
}

/// An instance for culling: its world position (the 3x4 transform's translation) and the
/// radius of a sphere that holds its bottom level (0 when unknown: never culled by range).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Probe {
    pub(crate) at: [f32; 3],
    pub(crate) radius: f32,
}

/// A pass's reach: rays start within `range` of `origin`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Reach {
    pub(crate) origin: [f32; 3],
    pub(crate) range: f32,
}

/// The `Probe` of a 64-byte instance description: the translation is the last column of its
/// row-major 3x4 transform (floats 3, 7 and 11).
pub(crate) fn probe_of(desc: &[u8; 64], radius: f32) -> Probe {
    let f = |i: usize| f32::from_le_bytes(desc[i * 4..i * 4 + 4].try_into().unwrap());
    Probe { at: [f(3), f(7), f(11)], radius }
}

/// Per instance, whether it is outside every reach (and may be left out of the build). An
/// instance of unknown radius, or with a non-finite position, is kept; with no reach given
/// nothing is culled (the title's passes are unknown).
pub(crate) fn cull(instances: &[Probe], reaches: &[Reach]) -> Vec<bool> {
    instances
        .iter()
        .map(|p| {
            if reaches.is_empty() || p.radius <= 0.0 || !p.at.iter().all(|v| v.is_finite()) {
                return false;
            }
            reaches.iter().all(|r| {
                let d: f32 = (0..3).map(|i| (p.at[i] - r.origin[i]).powi(2)).sum::<f32>().sqrt();
                d - p.radius > r.range
            })
        })
        .collect()
}

pub(crate) const FORCE_OPAQUE: u32 = 0x1;
pub(crate) const ACCEPT_FIRST_HIT: u32 = 0x4;
pub(crate) const SKIP_CLOSEST_HIT: u32 = 0x8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Pass {
    /// Occlusion only: any hit ends it (sun and local shadows).
    Shadow,
    /// Needs the closest hit and its shading (reflections, GI).
    Closest,
}

/// Ray flags a pass kind may always add without changing what its shader can observe:
/// occlusion rays only ask whether anything is hit, so the first hit ends the search and no
/// closest-hit shader runs; a pass that shades the closest hit gets none. `opaque_scene`
/// (every geometry opaque, which the title promises through its geometry flags) adds
/// `FORCE_OPAQUE`, which skips any-hit work.
pub(crate) fn ray_flags(pass: Pass, opaque_scene: bool) -> u32 {
    let base = match pass {
        Pass::Shadow => ACCEPT_FIRST_HIT | SKIP_CLOSEST_HIT,
        Pass::Closest => 0,
    };
    if opaque_scene { base | FORCE_OPAQUE } else { base }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cadence_rebuilds_sooner_with_churn_and_on_a_size_change() {
        assert!(!rebuild_due(10, 0, 1000, 1000));
        assert!(rebuild_due(64, 0, 1000, 1000));
        assert!(rebuild_due(10, 500, 1000, 1000), "half the scene moved: past the budget of 8 at 10 refits");
        assert!(!rebuild_due(7, 500, 1000, 1000));
        assert!(rebuild_due(0, 0, 1001, 1000));
        assert!(!rebuild_due(0, 0, 0, 0));
    }

    fn p(x: f32, r: f32) -> Probe {
        Probe { at: [x, 0.0, 0.0], radius: r }
    }

    #[test]
    fn culls_only_what_every_reach_misses() {
        let near = Reach { origin: [0.0; 3], range: 100.0 };
        let far = Reach { origin: [1000.0, 0.0, 0.0], range: 100.0 };
        let items = [p(50.0, 1.0), p(500.0, 1.0), p(150.0, 60.0), p(990.0, 1.0)];
        assert_eq!(cull(&items, &[near]), [false, true, false, true]);
        assert_eq!(cull(&items, &[near, far]), [false, true, false, false]);
    }

    #[test]
    fn unknown_radius_nonfinite_or_no_reach_is_kept() {
        let r = Reach { origin: [0.0; 3], range: 1.0 };
        assert_eq!(cull(&[p(1e6, 0.0), Probe { at: [f32::NAN, 0.0, 0.0], radius: 1.0 }], &[r]), [false, false]);
        assert_eq!(cull(&[p(1e6, 1.0)], &[]), [false]);
    }

    #[test]
    fn probe_reads_the_translation_column() {
        let mut d = [0u8; 64];
        for (i, v) in [(3, 1.5f32), (7, -2.0), (11, 9.0)] {
            d[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(probe_of(&d, 2.0), Probe { at: [1.5, -2.0, 9.0], radius: 2.0 });
    }

    #[test]
    fn flag_table() {
        assert_eq!(ray_flags(Pass::Shadow, false), 0xC);
        assert_eq!(ray_flags(Pass::Shadow, true), 0xD);
        assert_eq!(ray_flags(Pass::Closest, false), 0);
        assert_eq!(ray_flags(Pass::Closest, true), 1);
    }
}
