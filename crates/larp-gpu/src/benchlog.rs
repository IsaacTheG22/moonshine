//! `LARP_BENCH_LOG=<path>`: one CSV row per presented frame, for
//! `scripts/bench.ps1` (see `docs/BENCHMARK.md`).
//!
//! Columns: `t_ms` (since the first frame logged), `frame_ms` (time since the
//! previous present), `vram_used_mb` and `ram_private_mb` (sampled once a
//! second and repeated on the rows between), then per frame: `rt_tlas`,
//! `rt_blas`, `rt_upd` (host acceleration-structure builds since the previous
//! row) and `rt_us` (microseconds recording them). Off, a present costs one
//! `OnceLock` read. The file is created (truncating) at the first frame and
//! flushed once a second, so a killed run keeps all but its last second.

use std::io::Write;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

struct Log {
    out: std::io::BufWriter<std::fs::File>,
    start: Instant,
    last: Instant,
    sampled: Option<Instant>,
    vram_mb: u64,
    ram_mb: u64,
    rt: [u64; 6],
}

static LOG: OnceLock<Option<Mutex<Log>>> = OnceLock::new();

fn open() -> Option<Mutex<Log>> {
    let path = std::env::var_os("LARP_BENCH_LOG").filter(|p| !p.is_empty())?;
    let file = match std::fs::File::create(&path) {
        Ok(f) => f,
        Err(e) => {
            tracing::warn!("bench log: cannot create {}: {e}", path.to_string_lossy());
            return None;
        }
    };
    let mut out = std::io::BufWriter::new(file);
    let _ = writeln!(out, "t_ms,frame_ms,vram_used_mb,ram_private_mb,rt_tlas,rt_blas,rt_upd,rt_us");
    tracing::info!("bench log: writing one row per frame to {}", path.to_string_lossy());
    let now = Instant::now();
    Some(Mutex::new(Log { out, start: now, last: now, sampled: None, vram_mb: 0, ram_mb: 0, rt: [0; 6] }))
}

/// One of the title's frames reached the host's present.
pub(crate) fn frame() {
    let Some(log) = LOG.get_or_init(open) else { return };
    let mut l = log.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let now = Instant::now();
    let due = l.sampled.is_none_or(|at| now.duration_since(at).as_secs() >= 1);
    if due {
        l.sampled = Some(now);
        l.vram_mb = crate::host::host().and_then(|h| h.video_memory()).map_or(0, |[_, used, ..]| used >> 20);
        l.ram_mb = crate::host::private_resident() >> 20;
    }
    let t_ms = now.duration_since(l.start).as_secs_f64() * 1000.0;
    let frame_ms = now.duration_since(l.last).as_secs_f64() * 1000.0;
    l.last = now;
    let (vram, ram) = (l.vram_mb, l.ram_mb);
    let rt = crate::rtdiag::totals();
    let d = |i: usize| rt[i].saturating_sub(l.rt[i]);
    let (tlas, blas, upd, us) = (d(0), d(1) + d(3), d(2), d(5));
    l.rt = rt;
    let _ = writeln!(l.out, "{t_ms:.2},{frame_ms:.3},{vram},{ram},{tlas},{blas},{upd},{us}");
    if due {
        let _ = l.out.flush();
    }
}
