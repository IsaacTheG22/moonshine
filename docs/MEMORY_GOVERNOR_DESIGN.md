# Unified memory governor: design (not implemented)

Status: design only. Build it after a baseline run (`LARP_BENCH_LOG`, the F9
overlay, `LARP_MEM_LOG`) shows where memory actually goes. Owner: DLSS/FG/memory
runtime.

## What exists today

- `cardmem.rs`: reads DXGI `QueryVideoMemoryInfo` once a frame (held 50 ms
  during loads), derives `target = budget - max(budget/32, MARGIN_LEAST)` and a
  streaming `pressure level` (raised after `RAISE_FRAMES` hot frames when
  refusals occur, the card is over target, or it spills past the budget;
  lowered after a calm run). The level thins streamed texture bands
  (`texture_drop`, `adaptive_drop`).
- `mips.rs` store trimming and heap compaction, `heaps.rs` spare trimming
  (`trim_idle_card_spare`, upload heaps by `PRESSURE` at 3/4 of the
  reservation), `ownedslab.rs` (reuse of freed uploaded ranges), `poolheap.rs`
  (alias pool, shared host copies under a 12 GiB budget), `texheap.rs` block
  sizing.
- Opt-in: `LARP_MEM_MARGIN_MB` (lower target), `LARP_GROWTH_WATCH` (log only).

## Gap

Each consumer reacts to its own signal at its own time. Nothing owns a
single budget that says how many bytes textures, geometry/RT structures,
render targets, upload/staging heaps and the DLSS/FG features may hold, so the
first sign of trouble is the card passing its budget, after which Windows
evicts resident heaps (reports: frame time jumps and stays, #3789 #3285 #2821).

## Proposed shape

1. One struct `Budget { total, target, classes: [Class; N] }` with classes
   Textures, Geometry, RtStructures, Targets, Uploads, Upscaler. Each class has a
   `floor` (never trimmed below), a `soft` and a `used` figure fed from the
   places that already count bytes (`hostmem` pools, `texheap::bytes`,
   `rt` slab counts, `ownedslab::bytes`).
2. A pure function `plan(budget, used, trend) -> Vec<Action>` run once a frame
   (and tested with synthetic budgets): when `used_total` projected over the next
   N frames (slope of the last 120 frames) passes `target`, actions are chosen
   in a fixed order of least visible first: release idle upload spares, trim
   empty texture blocks, compact sparse texture heaps, shrink RT slack, then
   raise texture pressure one level. Hysteresis: an action class is not
   repeated for `cooldown` frames; levels fall only after `calm` frames below
   `target - reserve`.
3. Residency: set `SetResidencyPriority` by class (alias pool and fed heaps
   HIGH, streamed texture heaps NORMAL, spare/idle heaps LOW) so that if the OS
   must evict, it evicts cold heaps first. Already partly present in `mips.rs`
   and `poolheap.rs`.
4. Counters: per-class `used` and the action taken go to `LARP_BENCH_LOG`
   (`mem_*` columns) and a once-a-second `memory governor:` line.
5. Switch: `LARP_MEM_GOVERNOR=1` (off by default) replaces step 2 of
   `cardmem::pressure_tick` with `plan`; with it off nothing changes.

## Test plan

- Unit: `plan` with synthetic series (steady, ramp, spike, over-budget start)
  never exceeds `target` in simulation, never trims below class floors, does not
  oscillate (action count bounded per minute).
- In game: 60 minute drive with `LARP_MEM_GOVERNOR=1` vs off; compare
  `vram_mb_trend`, `p99_ms`, stalls per minute, and texture pressure level
  time (should be lower on the governed run if trimming of cheap classes comes
  first).

## Risks

Thin textures sooner if class floors are wrong; compaction costs GPU copies;
a stale `used` figure from a class that counts late would over-trim. Hence
off by default and counters first.
