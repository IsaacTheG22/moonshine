//! CPU topology and the thread pools chosen from it.
//!
//! The layer runs the title's threads, a recording/translation pool, shader
//! compilation and storage work side by side. Which logical processors each
//! of them should use depends on the host: Intel hybrid parts have
//! performance and efficiency cores, AMD parts have several L3 domains (CCDs)
//! of which one may carry a 3D V-Cache, SMT doubles the logical processors
//! without doubling the cores, and a small host has nothing to spare.
//!
//! This module is pure: [`Topology`] is built from the records Windows gives
//! (`GetLogicalProcessorInformationEx`, parsed by [`Topology::from_records`])
//! or from a synthetic description in tests, and [`Plan::decide`] turns it
//! into masks and counts without touching the system. Nothing here is
//! measured on a game run: the decisions are rules stated in
//! `docs/TRANSLATION_REWRITE_PLAN.md` section 3 and checked against synthetic
//! topologies, and the plan is logged and exported to the benchmark log so a
//! run can be compared with the old sizing.
//!
//! Only processor group 0 (at most 64 logical processors) is planned, as the
//! title's own placement is; a host with several groups plans on group 0.

/// `RelationProcessorCore` and `RelationCache` of `LOGICAL_PROCESSOR_RELATIONSHIP`.
pub const RELATION_CORE: u32 = 0;
pub const RELATION_CACHE: u32 = 2;

/// One physical core: its efficiency class (larger is faster) and the mask of
/// its logical processors (two or more bits where SMT is on).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Core {
    pub class: u8,
    pub mask: u64,
}

/// One cache: its level, its size in bytes and the logical processors under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cache {
    pub level: u8,
    pub size: u64,
    pub mask: u64,
}

/// What the host is, as far as placement is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Topology {
    cores: Vec<Core>,
    caches: Vec<Cache>,
}

/// The overall shape, for the log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    /// The host did not describe its cores: the plan is by count alone.
    Unknown,
    /// One kind of core under one L3 domain.
    Uniform,
    /// One kind of core under several L3 domains (chiplets).
    Chiplets,
    /// Cores of more than one efficiency class (Intel hybrid, some AMD APUs).
    Hybrid,
}

/// What a caller may force; every field is "decide for me" when `None`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Overrides {
    /// An exact translator count (`LARP_THIN_THREADS`).
    pub translators: Option<usize>,
    /// Keep the translators on the title's cores too (`LARP_THIN_CORES=all`
    /// or `fast`): the plan then leaves their mask empty (unpinned).
    pub unpinned: bool,
}

/// The pools.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub shape: Shape,
    /// The cores of the title's main, render and submission threads: the
    /// fastest class under the largest L3 domain, every logical processor.
    pub hot: u64,
    /// The first logical processor of each hot core (SMT siblings left out):
    /// where a single latency-critical thread should go.
    pub hot_primary: u64,
    /// Logical processors for background work (translation, compilation,
    /// storage): the other kinds of core, or the other L3 domains. 0 when the
    /// host has no processors apart from the hot ones.
    pub background: u64,
    /// Deferred-list translator threads.
    pub translators: usize,
    /// Where they run; 0 leaves them to the scheduler.
    pub translator_mask: u64,
    /// Shader/pipeline compile workers while the title runs (idle-time work
    /// uses more: the caller decides).
    pub compile: usize,
    /// Storage (inflate, texture upload prepare) workers.
    pub storage: usize,
    /// Physical cores and logical processors the plan saw.
    pub cores: usize,
    pub logical: usize,
}

/// At most this many translators (the pool's table has this many shards).
pub const MOST_TRANSLATORS: usize = 12;

impl Topology {
    /// A host that did not describe itself: `logical` processors, all alike,
    /// one core each.
    pub fn flat(logical: usize) -> Topology {
        let logical = logical.clamp(1, 64);
        Topology {
            cores: (0..logical).map(|i| Core { class: 0, mask: 1 << i }).collect(),
            caches: Vec::new(),
        }
    }

    pub fn new(cores: Vec<Core>, caches: Vec<Cache>) -> Topology {
        Topology { cores, caches }
    }

    pub fn cores(&self) -> &[Core] {
        &self.cores
    }

    /// Whether the host described its cores.
    pub fn is_described(&self) -> bool {
        !self.caches.is_empty() || self.cores.iter().any(|c| c.class != 0 || c.mask.count_ones() > 1)
    }

    /// Parses the buffers of `GetLogicalProcessorInformationEx` for
    /// `RelationProcessorCore` (`cores`) and `RelationCache` (`caches`): each a
    /// run of variable-size records, size at offset 4. Records of other
    /// groups than 0, or malformed ones, are skipped; `None` when the core
    /// buffer has no usable record.
    pub fn from_records(cores: &[u8], caches: &[u8]) -> Option<Topology> {
        let mut found = Vec::new();
        for rec in records(cores) {
            // relationship, size, flags, class, 20 reserved, group count at
            // 30, then group masks (mask at 32, group at 40).
            if rec.len() < 48 || word(rec, 0, 4) != u64::from(RELATION_CORE) || word(rec, 30, 2) != 1 || word(rec, 40, 2) != 0 {
                continue;
            }
            let mask = word(rec, 32, 8);
            if mask != 0 {
                found.push(Core { class: rec[9], mask });
            }
        }
        if found.is_empty() {
            return None;
        }
        let mut seen = Vec::new();
        for rec in records(caches) {
            // level at 8, size at 12, mask at 40, group at 48.
            if rec.len() < 56 || word(rec, 0, 4) != u64::from(RELATION_CACHE) || word(rec, 48, 2) != 0 {
                continue;
            }
            let cache = Cache { level: rec[8], size: word(rec, 12, 4), mask: word(rec, 40, 8) };
            if cache.mask != 0 && !seen.contains(&cache) {
                seen.push(cache);
            }
        }
        Some(Topology { cores: found, caches: seen })
    }

    fn logical_mask(&self) -> u64 {
        self.cores.iter().fold(0, |all, c| all | c.mask)
    }

    /// The efficiency classes present, slowest first.
    fn classes(&self) -> Vec<u8> {
        let mut classes: Vec<u8> = self.cores.iter().map(|c| c.class).collect();
        classes.sort_unstable();
        classes.dedup();
        classes
    }

    /// The L3 domains over `within`: (size, mask restricted to `within`).
    fn l3_domains(&self, within: u64) -> Vec<(u64, u64)> {
        let mut domains: Vec<(u64, u64)> = Vec::new();
        for cache in self.caches.iter().filter(|c| c.level == 3 && c.mask & within != 0) {
            let entry = (cache.size, cache.mask & within);
            if !domains.contains(&entry) {
                domains.push(entry);
            }
        }
        domains.sort_by_key(|&(_, mask)| mask.trailing_zeros());
        domains
    }
}

/// The CPU-set ids (`GetSystemCpuSetInformation`) of the logical processors of `mask` in group 0.
/// The buffer is a run of `SYSTEM_CPU_SET_INFORMATION` records (size first, unlike the other relation): size at 0, type at 4 (0 is a CPU
/// set), then the set: id at 8, group at 12, logical processor index at 14. Other types and
/// other groups are skipped.
pub fn cpu_set_ids(buffer: &[u8], mask: u64) -> Vec<u32> {
    let mut at = 0;
    let mut ids = Vec::new();
    while let Some(rest) = buffer.get(at..) {
        let size = word(rest, 0, 4) as usize;
        if size < 16 || size > rest.len() {
            break;
        }
        let r = &rest[..size];
        let lp = word(r, 14, 1) as u32;
        if word(r, 4, 4) == 0 && word(r, 12, 2) == 0 && lp < 64 && mask >> lp & 1 == 1 {
            ids.push(word(r, 8, 4) as u32);
        }
        at += size;
    }
    ids
}

/// `LARP_CPU_SOFT_SETS=1` (off by default, unmeasured): pools are placed with CPU sets, which the
/// scheduler prefers but may leave when the cores are busy, instead of a hard affinity mask.
pub fn soft_sets(value: Option<&str>) -> bool {
    value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "on" | "true" | "yes"))
}

/// The records of a `GetLogicalProcessorInformationEx` buffer.
fn records(buffer: &[u8]) -> impl Iterator<Item = &[u8]> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let size = word(buffer.get(at..)?, 4, 4) as usize;
        if size < 8 || at + size > buffer.len() {
            return None;
        }
        let rec = &buffer[at..at + size];
        at += size;
        Some(rec)
    })
}

/// Little-endian `bytes` of `rec` from `at` (0 past its end).
fn word(rec: &[u8], at: usize, bytes: usize) -> u64 {
    let mut v = 0u64;
    for i in 0..bytes {
        v |= u64::from(rec.get(at + i).copied().unwrap_or(0)) << (8 * i);
    }
    v
}

fn lowest_bit(mask: u64) -> u64 {
    mask & mask.wrapping_neg()
}

fn count(mask: u64) -> usize {
    mask.count_ones() as usize
}

impl Plan {
    /// Chooses the pools. The rules, in order:
    ///
    /// 1. The *hot* set is the cores of the fastest efficiency class under the
    ///    largest L3 domain among them (a V-Cache chiplet, or the only one).
    ///    With three or more classes (Meteor Lake and later) the slowest class
    ///    is the low-power island and is left out of every pool.
    /// 2. The *background* set is everything else that is left: slower classes
    ///    (E-cores), or fast cores under another L3 domain.
    /// 3. Translators go on the background set when it has at least
    ///    [`MIN_BACKGROUND`] logical processors, one per processor up to
    ///    [`MOST_TRANSLATORS`], pinned there so they cannot preempt the
    ///    title's pinned threads. Otherwise they are unpinned and number half
    ///    of the logical processors (2 to 8): with nothing to spare they must
    ///    share, and more of them than half only oversubscribes the cores the
    ///    title's threads use (the sizing measured on 6C/12T in `thin.rs`).
    /// 4. Compile and storage workers follow the same split: the background
    ///    set when it exists (never fewer than 2), else a quarter of the
    ///    logical processors.
    pub fn decide(topology: &Topology, overrides: Overrides) -> Plan {
        let all = topology.logical_mask();
        let logical = count(all);
        let classes = topology.classes();
        let described = topology.is_described();
        let usable = if classes.len() >= 3 {
            let low = classes[0];
            all & !topology.cores.iter().filter(|c| c.class == low).fold(0, |m, c| m | c.mask)
        } else {
            all
        };
        let fastest = classes.last().copied().unwrap_or(0);
        let fast = topology.cores.iter().filter(|c| c.class == fastest).fold(0, |m, c| m | c.mask);
        // The hot domain: the largest L3 over the fast cores; the lowest
        // numbered of equal ones.
        let domains = topology.l3_domains(fast);
        let hot = match domains.iter().map(|d| d.0).max() {
            Some(largest) => domains
                .iter()
                .filter(|d| d.0 == largest)
                .map(|d| d.1)
                .next()
                .unwrap_or(fast),
            None => fast,
        };
        let hot = if hot == 0 { fast } else { hot };
        let hot_primary = topology
            .cores
            .iter()
            .filter(|c| c.mask & hot != 0)
            .fold(0, |m, c| m | lowest_bit(c.mask & hot));
        let background = usable & !hot;
        let bg = count(background);
        let shape = if !described {
            Shape::Unknown
        } else if classes.len() > 1 {
            Shape::Hybrid
        } else if domains.len() > 1 {
            Shape::Chiplets
        } else {
            Shape::Uniform
        };
        let usable_logical = count(usable);
        let (mut translators, mut mask) = if bg >= MIN_BACKGROUND {
            (bg.min(MOST_TRANSLATORS), background)
        } else {
            ((usable_logical / 2).clamp(2, 8), 0)
        };
        if let Some(n) = overrides.translators {
            translators = n.clamp(1, MOST_TRANSLATORS);
        }
        if overrides.unpinned {
            mask = 0;
        }
        let share = |n: usize| if bg >= MIN_BACKGROUND { bg.clamp(2, n) } else { (usable_logical / 4).clamp(1, n) };
        Plan {
            shape,
            hot,
            hot_primary,
            background,
            translators,
            translator_mask: mask,
            compile: share(8),
            storage: share(4),
            cores: topology.cores.len(),
            logical,
        }
    }
}

/// The fewest background logical processors that make it worth pinning the
/// translators there: four is where a separate pool stops being a single
/// core's worth of help.
pub const MIN_BACKGROUND: usize = 4;

/// Parses the overrides from environment-like text: `LARP_THIN_THREADS` (a
/// count of at least 1) and `LARP_THIN_CORES` (`all` or `fast` keep the
/// translators with the title's threads).
pub fn overrides(threads: Option<&str>, cores: Option<&str>) -> Overrides {
    Overrides {
        translators: threads.and_then(|s| s.trim().parse::<usize>().ok()).filter(|&n| n >= 1),
        unpinned: cores.is_some_and(|c| matches!(c.trim().to_ascii_lowercase().as_str(), "all" | "fast" | "pcores" | "1")),
    }
}

/// `LARP_TOPOLOGY=0` turns the topology plan off (the sizing before it).
pub fn enabled(value: Option<&str>) -> bool {
    !value.is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

#[cfg(all(windows, target_arch = "x86_64"))]
mod host {
    use super::*;
    use std::sync::OnceLock;
    use windows_sys::Win32::System::SystemInformation::GetLogicalProcessorInformationEx;

    fn read(relation: u32) -> Option<Vec<u8>> {
        let mut bytes = 0u32;
        // SAFETY: the first call only asks for the size.
        unsafe { GetLogicalProcessorInformationEx(relation as _, std::ptr::null_mut(), &mut bytes) };
        if bytes == 0 || bytes > 1 << 20 {
            return None;
        }
        // The records contain u64 masks, so keep the buffer 8-aligned.
        let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
        // SAFETY: the buffer covers `bytes` bytes.
        let ok = unsafe { GetLogicalProcessorInformationEx(relation as _, buffer.as_mut_ptr().cast(), &mut bytes) };
        if ok == 0 {
            return None;
        }
        let mut raw = vec![0u8; bytes as usize];
        // SAFETY: both cover `bytes` bytes.
        unsafe { std::ptr::copy_nonoverlapping(buffer.as_ptr().cast::<u8>(), raw.as_mut_ptr(), bytes as usize) };
        Some(raw)
    }

    pub fn pin_current_thread(mask: u64) -> bool {
        use windows_sys::Win32::System::Threading::{GetCurrentThread, SetThreadAffinityMask};
        // SAFETY: a pseudo handle for this thread.
        mask != 0 && unsafe { SetThreadAffinityMask(GetCurrentThread(), mask as usize) } != 0
    }

    /// Prefers the logical processors of `mask` for this thread by CPU sets (soft: the scheduler
    /// may still run it elsewhere). False when the system gives no sets or refuses.
    pub fn prefer_current_thread(mask: u64) -> bool {
        use windows_sys::Win32::System::SystemInformation::GetSystemCpuSetInformation;
        use windows_sys::Win32::System::Threading::{GetCurrentProcess, GetCurrentThread, SetThreadSelectedCpuSets};
        static SETS: OnceLock<Vec<u8>> = OnceLock::new();
        let raw = SETS.get_or_init(|| {
            let mut bytes = 0u32;
            // SAFETY: the first call only asks for the size.
            unsafe { GetSystemCpuSetInformation(std::ptr::null_mut(), 0, &mut bytes, GetCurrentProcess(), 0) };
            if bytes == 0 || bytes > 1 << 20 {
                return Vec::new();
            }
            let mut buffer = vec![0u64; (bytes as usize).div_ceil(8)];
            // SAFETY: the buffer covers `bytes` bytes.
            let ok = unsafe { GetSystemCpuSetInformation(buffer.as_mut_ptr().cast(), bytes, &mut bytes, GetCurrentProcess(), 0) };
            if ok == 0 {
                return Vec::new();
            }
            let mut raw = vec![0u8; bytes as usize];
            // SAFETY: both cover `bytes` bytes.
            unsafe { std::ptr::copy_nonoverlapping(buffer.as_ptr().cast::<u8>(), raw.as_mut_ptr(), bytes as usize) };
            raw
        });
        let ids = cpu_set_ids(raw, mask);
        // SAFETY: a pseudo handle for this thread; `ids` outlives the call.
        !ids.is_empty() && unsafe { SetThreadSelectedCpuSets(GetCurrentThread(), ids.as_ptr(), ids.len() as u32) } != 0
    }

    /// The running host, read once.
    pub fn detect() -> &'static Topology {
        static HOST: OnceLock<Topology> = OnceLock::new();
        HOST.get_or_init(|| {
            let cores = read(RELATION_CORE);
            let caches = read(RELATION_CACHE).unwrap_or_default();
            cores
                .and_then(|c| Topology::from_records(&c, &caches))
                .unwrap_or_else(|| Topology::flat(std::thread::available_parallelism().map_or(8, |n| n.get())))
        })
    }
}

#[cfg(not(all(windows, target_arch = "x86_64")))]
mod host {
    use super::*;
    pub fn pin_current_thread(_: u64) -> bool {
        false
    }
    pub fn prefer_current_thread(_: u64) -> bool {
        false
    }
    pub fn detect() -> &'static Topology {
        static HOST: std::sync::OnceLock<Topology> = std::sync::OnceLock::new();
        HOST.get_or_init(|| Topology::flat(std::thread::available_parallelism().map_or(8, |n| n.get())))
    }
}

/// The running host's topology, read once.
pub fn detect() -> &'static Topology {
    host::detect()
}

/// Restricts the calling thread to the logical processors of `mask` (group 0).
/// False when the mask is empty or the system refuses; never panics.
pub fn pin_current_thread(mask: u64) -> bool {
    host::pin_current_thread(mask)
}

/// Places the calling thread on `mask`: by CPU sets (soft) when `LARP_CPU_SOFT_SETS=1`, falling
/// back to the hard mask if the system gives no sets; else the hard affinity mask as before.
pub fn place_current_thread(mask: u64) -> bool {
    static SOFT: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let soft = *SOFT.get_or_init(|| soft_sets(std::env::var("LARP_CPU_SOFT_SETS").ok().as_deref()));
    (soft && host::prefer_current_thread(mask)) || pin_current_thread(mask)
}

/// The plan for the running host with the environment's overrides, decided
/// and logged once. `LARP_TOPOLOGY=0` gives `None` (callers keep their old
/// sizing).
pub fn plan() -> Option<&'static Plan> {
    static PLAN: std::sync::OnceLock<Option<Plan>> = std::sync::OnceLock::new();
    PLAN.get_or_init(|| {
        if !enabled(std::env::var("LARP_TOPOLOGY").ok().as_deref()) {
            tracing::info!("topology: LARP_TOPOLOGY=0; thread pools keep their fixed sizing");
            return None;
        }
        let o = overrides(std::env::var("LARP_THIN_THREADS").ok().as_deref(), std::env::var("LARP_THIN_CORES").ok().as_deref());
        let plan = Plan::decide(detect(), o);
        tracing::info!(
            shape = ?plan.shape,
            cores = plan.cores,
            logical = plan.logical,
            hot = format_args!("{:#x}", plan.hot),
            background = format_args!("{:#x}", plan.background),
            translators = plan.translators,
            translator_mask = format_args!("{:#x}", plan.translator_mask),
            compile = plan.compile,
            storage = plan.storage,
            "topology: thread pools chosen from the host's cores (LARP_TOPOLOGY=0 turns this off)"
        );
        Some(plan)
    })
    .as_ref()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` cores of `class` with `smt` logical processors each from `first`.
    fn cores(first: usize, n: usize, smt: usize, class: u8) -> Vec<Core> {
        (0..n)
            .map(|i| Core { class, mask: (((1u64 << smt) - 1) << (first + i * smt)) })
            .collect()
    }

    fn l3(size_mb: u64, from: usize, logical: usize) -> Cache {
        Cache { level: 3, size: size_mb << 20, mask: (((1u128 << logical) - 1) << from) as u64 }
    }

    fn intel_8p_16e() -> Topology {
        let mut c = cores(0, 8, 2, 1);
        c.extend(cores(16, 16, 1, 0));
        Topology::new(c, vec![l3(36, 0, 32)])
    }

    fn amd_7800x3d() -> Topology {
        Topology::new(cores(0, 8, 2, 0), vec![l3(96, 0, 16)])
    }

    fn amd_16c_2ccd() -> Topology {
        Topology::new(cores(0, 16, 2, 0), vec![l3(32, 0, 16), l3(32, 16, 16)])
    }

    fn amd_7950x3d() -> Topology {
        Topology::new(cores(0, 16, 2, 0), vec![l3(96, 0, 16), l3(32, 16, 16)])
    }

    fn quad() -> Topology {
        Topology::new(cores(0, 4, 1, 0), vec![l3(8, 0, 4)])
    }

    fn six_twelve() -> Topology {
        Topology::new(cores(0, 6, 2, 0), vec![l3(32, 0, 12)])
    }

    fn ultra_8p_12e() -> Topology {
        let mut c = cores(0, 8, 1, 2);
        c.extend(cores(8, 12, 1, 1));
        Topology::new(c, vec![l3(36, 0, 20)])
    }

    fn decide(t: &Topology) -> Plan {
        Plan::decide(t, Overrides::default())
    }

    #[test]
    fn intel_hybrid_puts_background_work_on_the_e_cores() {
        let p = decide(&intel_8p_16e());
        assert_eq!(p.shape, Shape::Hybrid);
        assert_eq!(p.hot, 0xffff, "the 8 P-cores with their SMT siblings");
        assert_eq!(p.hot_primary, 0x5555);
        assert_eq!(p.background, 0xffff_0000);
        assert_eq!(p.translators, 12, "16 E-cores, capped at the pool's shards");
        assert_eq!(p.translator_mask, 0xffff_0000);
        assert_eq!((p.compile, p.storage), (8, 4));
        assert_eq!((p.cores, p.logical), (24, 32));
    }

    #[test]
    fn intel_without_smt_uses_each_p_core_once() {
        let p = decide(&ultra_8p_12e());
        assert_eq!(p.hot, 0xff);
        assert_eq!(p.hot_primary, 0xff);
        assert_eq!(p.background, 0xfff00);
        assert_eq!(p.translators, 12);
    }

    #[test]
    fn single_chiplet_with_vcache_shares_everything() {
        let p = decide(&amd_7800x3d());
        assert_eq!(p.shape, Shape::Uniform);
        assert_eq!(p.hot, 0xffff);
        assert_eq!(p.background, 0);
        assert_eq!(p.translators, 8, "half of 16 logical processors");
        assert_eq!(p.translator_mask, 0, "unpinned: nothing to spare");
        assert_eq!((p.compile, p.storage), (4, 4));
    }

    #[test]
    fn two_equal_chiplets_keep_translators_off_the_title_chiplet() {
        let p = decide(&amd_16c_2ccd());
        assert_eq!(p.shape, Shape::Chiplets);
        assert_eq!(p.hot, 0xffff, "the lowest numbered of equal domains");
        assert_eq!(p.background, 0xffff_0000);
        assert_eq!(p.translators, 12);
        assert_eq!(p.translator_mask, 0xffff_0000);
    }

    #[test]
    fn vcache_chiplet_is_the_hot_one_even_when_numbered_second() {
        let p = decide(&amd_7950x3d());
        assert_eq!(p.hot, 0xffff);
        assert_eq!(p.background, 0xffff_0000);
        let mut t = amd_7950x3d();
        t.caches = vec![l3(32, 0, 16), l3(96, 16, 16)];
        let p = decide(&t);
        assert_eq!(p.hot, 0xffff_0000, "the 96 MB domain");
        assert_eq!(p.hot_primary, 0x5555_0000);
        assert_eq!(p.background, 0xffff);
        assert_eq!(p.translator_mask, 0xffff);
    }

    #[test]
    fn small_hosts_share_and_keep_two_translators() {
        let p = decide(&quad());
        assert_eq!(p.hot, 0xf);
        assert_eq!(p.background, 0);
        assert_eq!(p.translators, 2);
        assert_eq!(p.translator_mask, 0);
        assert_eq!((p.compile, p.storage), (1, 1));
        let p = decide(&six_twelve());
        assert_eq!(p.translators, 6, "the 6C/12T sizing measured before");
    }

    #[test]
    fn unknown_hosts_fall_back_to_the_count() {
        for (n, want) in [(2, 2), (4, 2), (8, 4), (12, 6), (16, 8), (32, 8), (64, 8)] {
            let t = Topology::flat(n);
            assert!(!t.is_described());
            let p = decide(&t);
            assert_eq!(p.shape, Shape::Unknown);
            assert_eq!(p.translators, want, "{n} logical");
            assert_eq!(p.translator_mask, 0);
        }
    }

    #[test]
    fn three_classes_leave_the_low_power_island_alone() {
        // Meteor Lake: 6 P (HT), 8 E, 2 LP-E.
        let mut c = cores(0, 6, 2, 2);
        c.extend(cores(12, 8, 1, 1));
        c.extend(cores(20, 2, 1, 0));
        let p = decide(&Topology::new(c, vec![l3(24, 0, 22)]));
        assert_eq!(p.hot, 0xfff);
        assert_eq!(p.background, 0xff000, "the E-cores only");
        assert_eq!(p.translators, 8);
        assert_eq!(p.translator_mask & 0x300000, 0, "no LP-E core");
    }

    #[test]
    fn a_few_efficiency_cores_are_not_a_pool() {
        // 6P+4E: four background processors is the threshold.
        let mut c = cores(0, 6, 2, 1);
        c.extend(cores(12, 4, 1, 0));
        let p = decide(&Topology::new(c, vec![l3(18, 0, 16)]));
        assert_eq!((p.translators, p.translator_mask), (4, 0xf000));
        let mut c = cores(0, 6, 2, 1);
        c.extend(cores(12, 2, 1, 0));
        let p = decide(&Topology::new(c, vec![l3(18, 0, 14)]));
        assert_eq!(p.translator_mask, 0, "two E-cores are too few to pin to");
        assert_eq!(p.translators, 7);
    }

    #[test]
    fn overrides_win() {
        let o = overrides(Some("3"), None);
        assert_eq!(Plan::decide(&intel_8p_16e(), o).translators, 3);
        assert_eq!(Plan::decide(&intel_8p_16e(), o).translator_mask, 0xffff_0000);
        let o = overrides(Some("99"), Some("all"));
        let p = Plan::decide(&intel_8p_16e(), o);
        assert_eq!((p.translators, p.translator_mask), (MOST_TRANSLATORS, 0));
        assert_eq!(overrides(Some("0"), Some("auto")), Overrides::default());
        assert_eq!(overrides(Some("x"), Some(" FAST ")), Overrides { translators: None, unpinned: true });
        assert!(enabled(None) && enabled(Some("1")) && !enabled(Some("0")) && !enabled(Some(" Off ")));
    }

    fn core_record(class: u8, mask: u64, group: u16) -> Vec<u8> {
        let mut r = vec![0u8; 48];
        r[4..8].copy_from_slice(&48u32.to_le_bytes());
        r[9] = class;
        r[30..32].copy_from_slice(&1u16.to_le_bytes());
        r[32..40].copy_from_slice(&mask.to_le_bytes());
        r[40..42].copy_from_slice(&group.to_le_bytes());
        r
    }

    fn cache_record(level: u8, size: u32, mask: u64, group: u16) -> Vec<u8> {
        let mut r = vec![0u8; 56];
        r[0..4].copy_from_slice(&RELATION_CACHE.to_le_bytes());
        r[4..8].copy_from_slice(&56u32.to_le_bytes());
        r[8] = level;
        r[12..16].copy_from_slice(&size.to_le_bytes());
        r[40..48].copy_from_slice(&mask.to_le_bytes());
        r[48..50].copy_from_slice(&group.to_le_bytes());
        r
    }

    #[test]
    fn records_parse_and_skip_other_groups_and_junk() {
        let cores: Vec<u8> = [
            core_record(1, 0b11, 0),
            core_record(1, 0b1100, 0),
            core_record(0, 0b1_0000, 0),
            core_record(0, 0b10_0000, 1),
            vec![0, 0, 0, 0, 3, 0, 0, 0], // a record too short to be a core
        ]
        .concat();
        let caches: Vec<u8> = [
            cache_record(3, 32 << 20, 0b11_1111, 0),
            cache_record(3, 32 << 20, 0b11_1111, 0),
            cache_record(2, 1 << 20, 0b11, 0),
            cache_record(3, 16 << 20, 0b1, 1),
        ]
        .concat();
        let t = Topology::from_records(&cores, &caches).unwrap();
        assert_eq!(t.cores(), &[Core { class: 1, mask: 0b11 }, Core { class: 1, mask: 0b1100 }, Core { class: 0, mask: 0b1_0000 }]);
        assert_eq!(t.caches.len(), 2, "the duplicate and the other group are dropped");
        let p = decide(&t);
        assert_eq!(p.hot, 0b1111);
        assert!(Topology::from_records(&[], &[]).is_none());
        assert!(Topology::from_records(&[1, 2, 3], &[]).is_none());
    }

    #[test]
    fn plan_is_stable_for_every_synthetic_host() {
        for t in [intel_8p_16e(), amd_7800x3d(), amd_16c_2ccd(), amd_7950x3d(), quad(), six_twelve(), ultra_8p_12e(), Topology::flat(1)] {
            let p = decide(&t);
            assert!((1..=MOST_TRANSLATORS).contains(&p.translators));
            assert_eq!(p.hot & p.background, 0, "pools never overlap");
            assert_ne!(p.hot, 0);
            assert_eq!(p.hot_primary & !p.hot, 0);
            assert_eq!(p.translator_mask & p.hot, 0, "translators never take the title's cores when pinned");
            assert!(p.compile >= 1 && p.storage >= 1);
            assert_eq!(p, decide(&t), "deterministic");
        }
    }

    fn set_record(id: u32, group: u16, lp: u8, kind: u32) -> Vec<u8> {
        let mut r = vec![0u8; 32];
        r[0..4].copy_from_slice(&32u32.to_le_bytes());
        r[4..8].copy_from_slice(&kind.to_le_bytes());
        r[8..12].copy_from_slice(&id.to_le_bytes());
        r[12..14].copy_from_slice(&group.to_le_bytes());
        r[14] = lp;
        r
    }

    #[test]
    fn cpu_set_ids_follow_the_mask_and_skip_other_groups_and_kinds() {
        let buffer: Vec<u8> = [
            set_record(0x100, 0, 0, 0),
            set_record(0x101, 0, 1, 0),
            set_record(0x110, 0, 16, 0),
            set_record(0x111, 0, 17, 0),
            set_record(0x200, 1, 16, 0),
            set_record(0x300, 0, 17, 1),
        ]
        .concat();
        assert_eq!(cpu_set_ids(&buffer, 0xffff_0000), vec![0x110, 0x111]);
        assert_eq!(cpu_set_ids(&buffer, 0b11), vec![0x100, 0x101]);
        assert!(cpu_set_ids(&buffer, 0).is_empty());
        assert!(cpu_set_ids(&[], u64::MAX).is_empty());
        assert!(soft_sets(Some(" ON ")) && !soft_sets(None) && !soft_sets(Some("0")));
    }

    #[cfg(all(windows, target_arch = "x86_64"))]
    #[test]
    fn this_host_gets_a_sane_plan() {
        let t = detect();
        let p = Plan::decide(t, Overrides::default());
        eprintln!("host plan: {p:?} described={}", t.is_described());
        assert_ne!(p.hot, 0);
        assert_eq!(p.hot & p.background, 0);
        assert!((1..=MOST_TRANSLATORS).contains(&p.translators));
    }
}
