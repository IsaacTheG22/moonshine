# Performance and visual test checklist

Nothing below was measured when it was written: every change is "unmeasured"
until you run it. Baseline first: build the commit before the change (or set
the env var to its off value), then the new one, and compare with
`scripts/bench.ps1` (see `BENCHMARK.md`).

## Fixed test route

Same save, same ~3 minute loop: 60 s driving through the city at night
(local shadows, reflections), 60 s on foot near water and docks, 30 s indoors
with lamps, 30 s looking at the sky (clouds). Settings: Series X, your
resolution, DLSS preset, FG as you play, hardware RT on. Do each run twice.

```powershell
.\scripts\bench.ps1 -Run <path>\moonshine.exe -Seconds 240 -Label baseline
```

Read `p50_ms`, `p99_ms`, `stalls_per_min`, `vram_mb_trend`, `ram_mb_trend`
first; `avg_fps` last. A change is real only if both runs agree.

## Per-change checks

| Change | How to test | Pass looks like |
| --- | --- | --- |
| Pipeline-wait wakeups, stall log, DStorage buffer (#1761 #1762 #1776 #1777 #1779 #1754) | Bench the first 5 min of a fresh shader cache and a warm one | fewer `hitch:` lines and lower `p99_ms`; no hangs |
| Local shadow atlas broadcast (#1614), sun shadow fog tiles (#1225 `LARP_FOG_TILE_BOUNDS=0` turns it off), LanePairs (#1208) | Night drive with F10 local shadows at Medium/High/Ultra; sunlit walls and poles against sky | no dark rectangles on road or walls; compare with `LARP_FOG_TILE_BOUNDS=0` if sky tiles look wrong |
| Water colour fringes (#1596), mirror quality | Dock at dusk/night; F10 mirror quality Low vs default; `LARP_ALIAS_SHARE=0` | no green/purple outlines on rails and ropes. Note: alias sharing is on only for cards with a budget under 12 GiB; a 16 GB card does not use it |
| Texture mips / clouds (#1628 #1493) | Look up at clouds near the player | no tiled blocky cloud edges |
| FG (#1625 #1620 #1592 #1575, #1502 logging) | FG on, open/close pause menu, alt-tab, fast camera turns | no flash, no frozen HUD copy |
| DLSS feature reuse (#1666) | Switch DLSS mode a few times | no VRAM jump in the overlay (F9), no crash |
| Memory and compaction (#1678 #1607 #1541 #1377 #1265 #1709 #1703, #1441) | 30 min play; watch `vram_mb_trend`, `ram_mb_trend` | trends flat after 10 min; `LARP_UPLOADED_SLAB_REUSE=0` is the A/B switch for #1441 |
| RT build work (#1693 #1692 #1465 #1464 #1330 #1248) | RT on, drive fast through new areas | lower `p99_ms`; no flickering geometry or reflections |
| Worker sizing (#1563), submit thread (#1294) | Bench first 5 min | shorter startup hitching |
| Shader transforms (#1795 #1285 #1531 #1797-skipped) | Visual pass over the route | no new colour or lighting differences |

## Env vars added or exposed by this work

- `LARP_BENCH_LOG=<path>`: per-frame CSV for `bench.ps1`.
- `LARP_STALL_TRACE=<ms>` (or `on` = 50): when nothing presents for that long,
  logs every thread's CPU use over 25 ms and where it is (module+offset).
  Use it for the ~150 ms stalls of #1704: run with `LARP_STALL_TRACE=50`, find
  `stall trace:` lines in the log, send them with the build id.
- `LARP_UPLOADED_SLAB_REUSE=0`: turn off the freed-range reuse of #1441.
- `LARP_FOG_TILE_BOUNDS=0`: turn off #1225's fog tile bound guard.
- `LARP_AUTO_SAFE=0`: turn off the automatic safe start. By default, after a
  run in which the host device was removed (TDR), the next launch writes
  `auto safe start:` lines to the log, holds DLSS frame generation off for
  that one run and marks `rt_local_shadows` and `mirror_quality` for the
  settings layer to show at their lowest level (`larp_gpu::autosafe::demoted`;
  the settings code does not call it yet, so only the frame generation hold
  is live). The marker is `device-removed.flag` in the pipeline cache folder.
  Test: create that file by hand, start the game, check the log line, check
  that the second start after it is normal.
- `LARP_LOG_HITCH_DETAIL=1`: adds a submission-detail line to each hitch
  report (#1530).
- Carried by ported PRs (see each commit): `LARP_FMA_SPLIT=0`,
  `LARP_HEAP_NONUNIFORM`, `LARP_PRELOAD_MESH_PAIRS`, `LARP_RECORD_PRIORITY`,
  `LARP_SMT_OFF_TUNING`, `LARP_ALIAS_ISOLATE_R11`.

## Added in round 2

| Change | How to test | Pass looks like |
| --- | --- | --- |
| #1530 relay scan stops at first incomplete submission, write-watch ask batching | bench the route; `LARP_LOG_HITCH_DETAIL=1` for one run | lower `p99_ms`; hitch detail shows `prep_ms` split |
| #1535 batched mip readbacks | stream through a new area; look at texture pop-in | same textures, fewer long frames |
| #1768 workers recover when RAM returns at startup, #1780 compute PSO cache | cold start with a cold cache, then a warm start | shorter shader-preparation time on the second start |
| #1542 texture barrier list reuse | bench | no change in visuals |

CPU stall audit (round 2): the present and submit paths were read for locks
held across D3D12 calls, sleeps, per-frame syscalls and fence over-waiting.
The per-frame queries (DXGI memory, `VirtualQuery`, process memory) are cached
per frame or per second already and the waits are on events with timeouts;
nothing was found that the code justifies changing without a trace. Use
`LARP_STALL_TRACE=50` to get that trace.

## Not ported, and why

- #1197: the same two shaders are already paired lanes through #1208.
- #1561: the same min/max shadow rounding problem as #1246, which is in.
- #1562: conflicts in intent with #1285 (both rewrite the water resolve; 5 of
  #1285's tests fail with both).
- #1675, #1580, #1540, #1008, #971: compaction and streaming headroom for 8 GB
  cards; no evidence they help a 16 GB card and they change the compaction
  trigger on every card.

## Round 3: runtime diagnostics and safety nets

Black blocks (#1601 #1553 #1487 #1757) need evidence from your machine. Do
this once, on the night route where they show:

1. Start with `LARP_DEBUG_RT_SHADOW=1` and `LARP_BENCH_LOG=<path>` (or via
   `bench.ps1 -Run`; set the first variable in the shell before it).
2. Play the night drive. When blocks appear, note the time (the CSV's `t_ms`
   is since the first frame; the log's lines carry wall-clock time).
3. The log has one `rt debug:` line a second: top-level builds, bottom-level
   builds, updates, recording time. `bench.ps1` prints
   `rt_frames_with_builds_pct`, `rt_record_ms_per_frame` and the frame time
   with and without builds. Blocks that track frames with many TLAS builds
   or updates point at the TLAS path; blocks with steady builds do not.
4. Repeat with `LARP_RT_NO_UPDATES=top` (in-place TLAS updates become full
   builds). If the blocks vanish, a stale or refitted TLAS is the cause; send
   both logs. If not, it is not the TLAS update path. Expect more build time.
5. Also try, one at a time: F10 local shadows Low; `LARP_RT=off`;
   `LARP_FOG_TILE_BOUNDS=0`. Report which of these changes the blocks.

Other additions:
- DLSS now replaces a non-finite or huge jitter and a non-positive frame time
  (first 8 logged as `DLSS: the title passed ...`). If you ever see those
  lines, send the log: the title is passing bad inputs. Grain or smear that
  does not clear after a camera cut is the symptom this guards.
- `memory growth:` warning: logged when RAM or VRAM climbs 1 GB over 10
  minutes and is still rising. Play 60+ minutes; no such line means flat.
  `LARP_GROWTH_WATCH=0` turns it off.
- New bench CSV columns `rt_tlas, rt_blas, rt_upd, rt_us` (per frame).

Reviewed, nothing changed (no evidence to justify a change without a run):
- Mip bias: `mip_bias.rs` already implements NVIDIA's `log2(render/display)
  - 1` rule behind `LARP_MIP_BIAS` with tests.
- DLSS preset: K by default, `LARP_DLSS_PRESET` overrides; per-mode presets
  were not changed without a visual A/B.
- Memory governor: `cardmem.rs` already raises streaming pressure when the
  card is over its target or the pool is full, and lowers it when calm. A
  second governor would duplicate it; `LARP_MEM_GOVERNOR` was not added.
- Pacing: the swap chain has 2 buffers (Streamline's count when it owns the
  chain), Reflex markers and sleep are in `reflex.rs`, and the game's own
  frame-rate cap offers 20/30/40/60. For the 40 fps target set F10
  Frame-rate cap to 40.

## RT cost and memory A/B knobs that already exist

No new code for these; each is a one-variable A/B run with `bench.ps1` and
`LARP_DEBUG_RT_SHADOW=1` (compare `p99_ms`, `rt_record_ms_per_frame`, VRAM):

- `LARP_RT_FAST_TRACE=0` (TLAS built for fast build instead of fast trace:
  cheaper TLAS builds, possibly slower rays), default `TlasOnly`, `all` also
  promotes BLASes (larger, slower to build).
- `LARP_RT_NO_UPDATES=top` (more build time; a correctness probe, not a speedup).
- `LARP_RT_POSITIONS_MB=<n>`: size of the RT position pool (BVH memory).
- `LARP_UPLOADED_SLAB_REUSE=0|1`, `LARP_ALIAS_SHARE=0|1` (host copies of the
  alias pool; on by default only under a 12 GiB budget).
- `LARP_COMPACT_TEXTURES=always|0` (heap compaction).

Not attempted: moving TLAS/BLAS builds to an async compute queue and changing
refit-versus-rebuild cadence. The builds are recorded where the title builds
them (its own cadence), and a queue change needs a measured baseline from the
benchmark above first. The `rt_*` columns give that baseline.

## Queued while the monitors were off (off by default; test when you can)

- `LARP_MEM_MARGIN_MB=512` (try 256, 512, 1024): more headroom below the
  card's budget so streaming pressure starts earlier. Test for the "frame time
  jumps 50x once VRAM passes the budget" reports (#3789 #3285 #2821): a
  30 minute drive with the F9 overlay's VRAM row; with it on, VRAM should stay
  under the budget and frame time should not step up. Cost: textures thin
  sooner on a card that is full. Not for a 16 GB card unless you see the
  cliff.
- `LARP_MEM_GOVERNOR=1` (built, off by default; design in
  `MEMORY_GOVERNOR_DESIGN.md`): when the card's use is within two reserves of
  its target and projected (600 frames ahead) to pass it, streaming pressure
  starts at the over-target level early and idle spare heaps are trimmed; it
  lets go after 300 calm frames. Test: 60 minute drive with VRAM near the
  budget (an 8-12 GB card, or a large `LARP_MEM_MARGIN_MB` to emulate); compare
  with it off: no frame-time step as VRAM nears the budget, `streaming
  pressure:` lines before the `card_over` ones. Only the use/target/reserve
  trend is governed; the design's per-class budgets are not built yet.
- Menu frame rate hook: `larp_gpu::frame::set_menu_fps(Some(60))` and
  `set_menu_open(bool)` exist for the settings layer; nothing calls them yet,
  so nothing changes. When wired: scene at 30 or 40, open the menu, the menu
  should run at 60 and the scene return to its cap on close.
- #3749 (HDR on a second display) is already handled by `pick_output`
  (an HDR output is chosen before the first one); test with HDR on the
  non-primary monitor.

Needs in-game evidence before more code (not attempted): moving TLAS builds
to async compute, refit-versus-rebuild cadence, 16 MiB texture heaps with
hurry evacuation, GPU_UPLOAD in-place fed heap, capping texture copies per
frame, residency priorities per pool, staging arenas in ReBAR, committing
streamed geometry whole on 14 GiB and up. Each changes allocation or
submission behaviour that cannot be checked from tests; the growth watch,
the `rt_*` bench columns and `LARP_MEM_LOG` give the baseline to judge them by.

## v0.7.3 regression reports (#2380 #2381 #2405 #2406 #2421 #2371)

Static review of `git diff v0.7.2 v0.7.3 -- crates/larp-gpu/src` (one release
commit, 8ae22b0, so no bisect by commit): the largest runtime changes are
`list/thin.rs` (+961), `detile_gpu.rs` (+540), `draw.rs`, `barriers.rs`,
`mips/maintenance.rs`, `heaps.rs` (deferred 128 MiB heap release on a
background reaper, background upload refill), `mips.rs` (small compaction
slices while VRAM is healthy: 8 MiB / 12 textures). Nothing in these reads as a
slowdown by inspection; the evidence has to come from a run:

1. Build or take v0.7.2 and v0.7.3 (tags exist) with the same bench patch
   (`LARP_BENCH_LOG`), run the fixed route on both, same settings.
2. If v0.7.3 is slower, bisect by file: take v0.7.3 and revert one of
   `list/thin.rs`, `detile_gpu.rs`, `heaps.rs`, `mips/maintenance.rs`, `draw.rs`
   to its v0.7.2 content (`git checkout v0.7.2 -- <file>`), rebuild, re-run.
   `tr_busy_ms` and `tr_threads` in the CSV show translator load.
3. Our tree: also try `LARP_PROMOTE_BINDINGS` off (default) vs on for visuals.

## Known unfixed

- #1601 #1553 #1487 #1757 (black blocks): #1614 and #1225 target causes in the
  local-shadow atlas and fog tiles; whether they clear the reports needs your
  night route. If blocks remain, note whether `LARP_RT=off` and F10 local
  shadows Low change them (the reports say Low does for #1487, not for #1757,
  which sits on a 16x16 render-pixel screen tile grid and not on RT).
- #1704 stalls: unexplained; use `LARP_STALL_TRACE`.
- Not ported: #1565 (an 11k line v0.8.0 rollup touching input and settings),
  #971 (8 GB card heap sizing; conflicts in four files; no benefit expected on a
  16 GB card), #1562 (water resolve gating; its shader tests fail when merged).

## Translation rewrite (see `TRANSLATION_REWRITE_PLAN.md`)

Everything here is unmeasured. Each item names the switch that restores the old behaviour.

| Change | How to test | Pass looks like |
| --- | --- | --- |
| Topology-derived pools (`LARP_TOPOLOGY`, default on; `=0` is the old fixed sizing) | Fixed route, twice with default and twice with `LARP_TOPOLOGY=0`, both with `LARP_BENCH_LOG`. Send the `topology:` and `deferred lists:` lines from the log. | The `topology:` line names your cores (this PC: hybrid, P-cores `0xffff`, E-cores as background). `p99_ms` and `stalls_per_min` equal or better; `tr_busy_ms / (frame_ms * tr_threads)` shows how loaded the pool is (near 0 means too many translators, near 1 too few). If E-core translators add latency (higher p50), try `LARP_THIN_CORES=all`. |
| Translator pinning off the title's cores | Same run with `LARP_THIN_CORES=all` (unpinned) vs default | Compare `p99_ms`; Task Manager's per-core view shows translators on the E-cores only by default |
| `LARP_BENCH_LOG` columns `tr_threads`, `tr_busy_ms`, `tr_lists` | Any bench run | extra three columns, `bench.ps1` still prints |

Queued (needs your in-game evidence before code; see the plan section 1.5):

1. 16x16 black local-shadow blocks: take a screenshot where they appear, then the same spot with F10 local shadows Low, and with `LARP_RT=off`. Note whether the block edges align to 16 px of the *screen* (render grid) or move with the camera. Send both screenshots and the `LARP_DEBUG_RT_SHADOW` line.
2. Water neon outline: one screenshot at the dock, one with `LARP_ALIAS_SHARE=0`.
3. Black textures at night: run once with `LARP_LOG=info` and send any `descriptor slot clamped` lines (added when the clamp telemetry lands; not yet in the build).

### Promoted bindings default OFF (vodka #2171 black blocks)
- A/B: run the same scene with the default (promotion off) and with `LARP_PROMOTE_BINDINGS=1`.
- Check: are the black rectangular blocks gone by default? Any fps or `thin_wait_ms` change (unmeasured so far)?
- Related: possibly the same family as the RT-shadow 16x16 tile blocks (#1601). If blocks vanish only with promotion off, the cause is in the promotion pass.
- Bisect (promotion is off by default): enable one kind at a time, `LARP_PROMOTE_CBVS=1`, `LARP_PROMOTE_SRVS=1`, `LARP_PROMOTE_TABLE_SRVS=1`, `LARP_PROMOTE_TABLE_UAVS=1`, `LARP_PROMOTE_SAMPLERS=1`, `LARP_PACKED_SHIFTS=1` (with a kind or the master on). Clear the shader cache between runs. The first kind that brings the black blocks back is the culprit.

## RT scheduler (`docs/RT_PERF_PLAN.md`; unmeasured, off by default)

New `LARP_BENCH_LOG` columns (appended, always on): `rt_inst` (instance descriptions read in top-level builds),
`rt_inst_changed` (of those, different from the previous build at the same index), `rt_tlas_asked`,
`rt_tlas_skipped`, `rt_blas_repeat` (bottom levels rebuilt in full with the layout they already had).

| Test | How | Pass looks like |
| --- | --- | --- |
| Baseline counters | One fixed route (standing still 60 s, then driving 2 min) with `LARP_BENCH_LOG`, nothing else set | Send the five columns summed per phase. `rt_inst_changed / rt_inst` near 0 standing still means the skip can help; near 1 even then means the title rewrites its instances every frame and it cannot. |
| TLAS skip A/B | Same route twice with `LARP_RT_TLAS_SKIP=1` and without; also `LARP_DEBUG_RT_SHADOW=1` | `rt_tlas_skipped > 0` standing still, `rt_us` and `p99_ms` equal or lower, shadows and reflections identical in a before/after screenshot at the same spot. Any missing or stale shadow/reflection after a moving object stops: report, and retry with `LARP_RT_TLAS_SKIP_MAX=1` (skips at most one in a row). |
| Repeat BLAS evidence | Same baseline | `rt_blas_repeat` per second: if large, the title rebuilds unchanged geometry and reuse is worth writing. |


## CPU-side (see `CPU_PERF_PLAN.md`)

All unmeasured. Use the same save and route for every pair, 3 minutes in the dense area, and
`LARP_BENCH_LOG=C:\Games\moonshine-test\logs\bench.csv` (it now also writes `bench.csv.cpu.csv`
with `prep_ms, pre_prep_ms, thin_wait_ms, gpu_wait_ms, heapfeed_ms, frame_wait_ms, pso_wait_ms,
reflex_ms, present_ms, draws, making, tr_threads, tr_busy_ms, tr_lists, tr_load`).

| # | Test | How | Pass looks like |
| --- | --- | --- | --- |
| C0 | Where the frame goes (baseline, no switches) | One run; compute medians and p99 of each `.cpu.csv` column, and `thin_wait_ms` vs `tr_load` | Tells which of plan items 2-6 to build: high `thin_wait_ms` with low `tr_load` = ordering/latency (plan 3); high with `tr_load` near 1 = pool too small or contention (plan 2); high `prep_ms` = plan 4-6 |
| C1 | Startup compile queue (same build twice) | Start twice on one build with a cold then warm cache; keep `play.log.err`. Compare `pipelines: ... queued` and the `being_made` figure at 60 s | Second start shows far fewer left to make; if both are equal the manifest/blobs are not reused (send the `warm manifest` lines) |
| C2 | `LARP_CPU_PIPELINE_SCALE=1` | Cold start with and without; read the `host pipeline workers: started workers=.. while_held=..` and `LARP_CPU_PIPELINE_SCALE sized` lines; note `being_made` after 5 minutes and the RAM in Task Manager | `while_held` goes 8 -> 12 on this PC; `being_made` falls faster; RAM stays under about 85% and the PC stays usable. Stop and send the log if the pagefile grows |
| C3 | `LARP_CPU_SOFT_SETS=1` | Same route with and without | `p99_ms` and `thin_wait_ms` p99 equal or lower; Task Manager shows translators mostly on the E-cores but not stuck there |
| C4 | `LARP_LAZY_PIPELINES=1` (existing switch) | Cold start with and without | Queue size in the `queued=` line drops from 84058 to about the drawn history; the title menu is reached sooner; watch for first-use stalls (`pipeline: stall on draw/dispatch`) |
| C5 | `LARP_THIN_THREADS` sweep | 8, 12 (default from the topology plan), 16 | The value after which `tr_load` is below 0.5 and `thin_wait_ms` stops falling is the right one; more only adds contention |
| C6 | Allocation / lookup evidence | After C0, if `prep_ms` dominates, a 60 s ETW CPU sampling trace of the title thread (WPR "CPU usage"), top 20 functions | Names the functions for plan items 4-6; send the table |
| C7 | PSO dedup size | `LARP_CPU_DEDUP_STATS=1` with `LARP_BENCH_LOG`, one normal run | last row's `pso_dups / (pso_names + pso_dups)`: large = build the name-keyed share (plan §9); small = skip |
| C8 | #2420 4C/8T | On a 4C/8T PC: default vs `LARP_SUBRENDER_WORKERS=5` vs `LARP_THIN_THREADS=2` vs `LARP_TOPOLOGY=0`, `.cpu.csv` each | The setting with the lowest `prep_ms`/`thin_wait_ms` p99; if `tr_load` is under 0.3 default, lower the translator count for hosts under 12 logical |
