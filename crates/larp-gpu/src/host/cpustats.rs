//! CPU-side stage counters for `LARP_BENCH_LOG`: with `LARP_BENCH_LOG=<path>` set, a second file
//! `<path>.cpu.csv` gets one row per presented frame (a sibling file so it does not share
//! `benchlog`'s columns with the ray-tracing counters). Off, a present costs one `OnceLock` read.
//!
//! Columns (milliseconds are the frame's sums over all threads, so they may overlap and exceed
//! `frame_ms`; they are the same counters as the hitch warning's): `t_ms`, `frame_ms`, `prep_ms`,
//! `pre_prep_ms`, `thin_wait_ms` (the title thread's wait for the recording workers),
//! `gpu_wait_ms`, `heapfeed_ms`, `frame_wait_ms`, `pso_wait_ms`, `reflex_ms`, `present_ms`,
//! `dlssfg_ms`, `draws`, `making` (pipelines still being made), `tr_threads`, `tr_busy_ms`,
//! `tr_lists`, `tr_load` (busy / (frame_ms * threads)), and `ready_contended`, `ready_wait_ms` (the translators' shared queue lock: locks that waited, and the time), `ready_peak` (deepest queue), `inline_lists`/`inline_ms` (lists the submitting thread translated itself), and `pso_names`/`pso_dups`
//! (cumulative, with `LARP_CPU_DEDUP_STATS=1`: distinct host pipeline descriptions and repeats). Nothing here is a measurement until a
//! run writes it: see `docs/PERF_TEST_CHECKLIST.md`.

use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct Log {
    out: std::io::BufWriter<std::fs::File>,
    start: Instant,
    last: Instant,
    tr: (u64, u64),
    ready: [u64; 5],
    flushed: Instant,
}

static LOG: OnceLock<Option<Mutex<Log>>> = OnceLock::new();

fn open() -> Option<Mutex<Log>> {
    let mut path = std::env::var_os("LARP_BENCH_LOG").filter(|p| !p.is_empty())?;
    path.push(".cpu.csv");
    let file = std::fs::File::create(&path).ok()?;
    let mut out = std::io::BufWriter::new(file);
    let _ = writeln!(
        out,
        "t_ms,frame_ms,prep_ms,pre_prep_ms,thin_wait_ms,gpu_wait_ms,heapfeed_ms,frame_wait_ms,pso_wait_ms,reflex_ms,present_ms,dlssfg_ms,draws,making,tr_threads,tr_busy_ms,tr_lists,tr_load,pso_names,pso_dups,ready_contended,ready_wait_ms,ready_peak,inline_lists,inline_ms"
    );
    let now = Instant::now();
    Some(Mutex::new(Log { out, start: now, last: now, tr: (0, 0), ready: [0; 5], flushed: now }))
}

/// A presented frame: `h_us` are this frame's `HITCH_*` microsecond sums, `draws` its draw count.
pub(super) fn frame(h_us: &[u64; 10], draws: u64) {
    let Some(log) = LOG.get_or_init(open) else { return };
    let mut l = log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = Instant::now();
    let frame_ms = now.duration_since(l.last).as_secs_f64() * 1e3;
    let t_ms = now.duration_since(l.start).as_secs_f64() * 1e3;
    l.last = now;
    let (threads, busy_ns, lists) = crate::list::thin::pool_load();
    let busy_ms = busy_ns.saturating_sub(l.tr.0) as f64 / 1e6;
    let done = lists.saturating_sub(l.tr.1);
    l.tr = (busy_ns, lists);
    let load = if frame_ms > 0.0 && threads > 0 { busy_ms / (frame_ms * threads as f64) } else { 0.0 };
    let (names, dups) = crate::pipeline::host_name_stats();
    let rs = crate::list::thin::ready_stats();
    let d = |i: usize| rs[i].saturating_sub(l.ready[i]);
    let (contended, wait_ns, inline_lists, inline_ns) = (d(0), d(1), d(3), d(4));
    let peak = rs[2];
    l.ready = rs;
    let ms = |slot: usize| h_us[slot] as f64 / 1e3;
    use super::{
        HITCH_DLSSFG, HITCH_FRAME_WAIT, HITCH_GPU_WAIT, HITCH_HEAPFEED, HITCH_PREP, HITCH_PRE_PREP, HITCH_PRESENT,
        HITCH_PSO_WAIT, HITCH_REFLEX, HITCH_THIN_WAIT,
    };
    let _ = writeln!(
        l.out,
        "{t_ms:.2},{frame_ms:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{draws},{},{threads},{busy_ms:.3},{done},{load:.3},{names},{dups},{},{:.3},{},{},{:.3}",
        ms(HITCH_PREP),
        ms(HITCH_PRE_PREP),
        ms(HITCH_THIN_WAIT),
        ms(HITCH_GPU_WAIT),
        ms(HITCH_HEAPFEED),
        ms(HITCH_FRAME_WAIT),
        ms(HITCH_PSO_WAIT),
        ms(HITCH_REFLEX),
        ms(HITCH_PRESENT),
        ms(HITCH_DLSSFG),
        crate::pipeline::making(),
        contended,
        wait_ns as f64 / 1e6,
        peak,
        inline_lists,
        inline_ns as f64 / 1e6,
    );
    if now.duration_since(l.flushed).as_secs() >= 1 {
        l.flushed = now;
        let _ = l.out.flush();
    }
}
