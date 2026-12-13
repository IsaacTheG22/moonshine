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
- Carried by ported PRs (see each commit): `LARP_FMA_SPLIT=0`,
  `LARP_HEAP_NONUNIFORM`, `LARP_PRELOAD_MESH_PAIRS`, `LARP_RECORD_PRIORITY`,
  `LARP_SMT_OFF_TUNING`, `LARP_ALIAS_ISOLATE_R11`.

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
