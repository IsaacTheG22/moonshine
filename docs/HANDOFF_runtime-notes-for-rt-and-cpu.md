# Notes from the DLSS/FG/memory runtime owner for rt-perf and cpu-perf

## For rt-perf (rt.rs, bvh.rs, rr, shadow)
- `rtdiag.rs` (mine, keep): `LARP_DEBUG_RT_SHADOW=1` one `rt debug:` line a
  second; `rtdiag::totals()` feeds the `rt_*` bench columns. Counters are bumped
  in `rt::record_jobs` next to `C[counter]`; `recorded()` times `record`.
  If you move builds elsewhere, keep calling `rtdiag::count` and `recorded`.
- `LARP_RT_NO_UPDATES=top|all` is wired in `rt::build_flags` via
  `rtdiag::full_instead`: turns in-place updates into full builds (probe for a
  stale/refitted TLAS). Scratch: a full build may need more scratch than the
  title gave for the update; same risk as the existing "update without a
  structure" path.
- Existing knobs: `LARP_RT_FAST_TRACE=0|all` (TLAS fast-trace promotion; BLAS
  promotion inflates size ~1.47x on NVIDIA and caused holes in RT shadows, #66),
  `LARP_RT_POSITIONS_MB`, `LARP_RT=off`.
- Builds are recorded where the title calls them (`built` -> `record`); cadence
  (refit vs rebuild) is the title's. Async overlap would need the builds
  recorded on a separate list and a fence before the first dispatch that reads
  the TLAS; not attempted.
- Black-block reports (#1601 #1553 #1487 #1757): #1614 and #1225 are ported;
  the 16x16 render-pixel tile grid in #1757 also shows with RT off, so look at
  the screen-space tiled passes (sun shadow/occlusion) before the RT path.
- PR #1562 (water resolve gating) was reverted: it conflicts with #1285's tests.

## For cpu-perf
- `LARP_STALL_TRACE=<ms>` (`stalltrace.rs`): watcher thread, when no present for
  that long it samples every thread twice 25 ms apart (CPU time and RIP as
  module+offset). First tool to use for #1704-type stalls where the frame-line
  timers do not add up.
- Audit result: per-frame queries (DXGI memory, process memory, `VirtualQuery`)
  are cached per frame/second; waits are event waits with timeouts; I found no
  lock-across-D3D12 call to change without a trace.
- `LARP_LOG_HITCH_DETAIL=1` (ported #1530) splits `prep_ms`; `LARP_HITCH_MS`
  sets the hitch threshold (default 65).
- `bench.ps1` reports translator-thread columns another session added; keep the
  CSV header and `scripts/bench.ps1` in step when adding columns.
- Thread placement is already topology-aware (`LARP_CORES`,
  `LARP_FAST_MIN_PROCESSORS`); `LARP_SMT_OFF_TUNING` came with a ported PR.

## Still mine
`frame::set_menu_fps/set_menu_open` (hook exists, waiting for the menu-ui
setting), `autosafe::demoted`, DLSS validation (`LARP_UPSCALER_VALIDATE`),
growth watch, `LARP_MEM_MARGIN_MB`.
