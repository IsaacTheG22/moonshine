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
