# Benchmarking Moonshine

Goal: produce real, comparable numbers (average fps, frame-time percentiles,
stalls per minute, VRAM and RAM over time) before and after a change. Nothing
here measures for you automatically: you play, the layer records, the script
summarises.

## What the layer already logs

- Once a second, an `info` line `times between presents over N frames:
  shortest / median / 95th / 99th / longest` (host.rs, in the log file).
- `hitch: frame interval exceeded threshold` lines with a per-cause
  breakdown (thin wait, reflex, frame wait, heapfeed, PSO wait, copies).
- The F9 overlay (`LARP_PERF_OVERLAY=1`): fps, 1%/0.1% lows, GPU/CPU load,
  RAM and VRAM, per-pool card memory.
- `LARP_CARD_TIMES` and the `framewaits` / `stall` lines for deeper causes.

## Per-frame CSV: `LARP_BENCH_LOG`

Set `LARP_BENCH_LOG=<path>` and the layer writes one row per presented frame
(`crates/larp-gpu/src/benchlog.rs`):

| column | meaning |
| --- | --- |
| `t_ms` | ms since the first logged frame |
| `frame_ms` | ms since the previous present |
| `vram_used_mb` | card memory in use (DXGI), sampled once a second |
| `ram_private_mb` | the process's private resident memory, sampled once a second |

Unset, the cost is one `OnceLock` read per present. The file is flushed once a
second.

## Running a benchmark

Use the same save, the same route and the same settings for both runs
(resolution, upscaler, frame generation, RT on or off). Play the same 3 minutes.

```powershell
.\scripts\bench.ps1 -Run C:\Games\moonshine\moonshine.exe -Seconds 240 -Label baseline
```

Or set the variable yourself and analyse later:

```powershell
$env:LARP_BENCH_LOG = "$PWD\run1.csv"   # then start the game normally
.\scripts\bench.ps1 -Csv .\run1.csv -Log "<path to the layer's log>" -Skip 30 -Label run1
```

`-Skip` drops the first seconds (loading, shader preparation; default 20).
`-StallMs` sets the stall threshold (default 100 ms). The script prints the
summary and writes `<csv>.summary.json` next to the CSV.

## Reading the summary

- `avg_fps`: frames over time, not the mean of per-second fps.
- `p50_ms`, `p95_ms`, `p99_ms`, `worst_ms`: frame time percentiles.
  With frame generation on, rows are *presented* frames; compare like with like.
- `low1pct_fps`: fps of the slowest 1% of frames.
- `stalls`, `stalls_per_min`: frames over `StallMs`. Stutter shows here long
  before it moves the average.
- `vram_mb_trend` / `ram_mb_trend`: mean of the first third of the run against
  the last third. A steady climb is a leak or unbounded cache; a plateau is not.
- `log_hitch_lines`: how many `hitch:` lines the layer itself printed.

## Comparing two changes

Run each variant at least twice and compare `p50`, `p99` and `stalls_per_min`
before `avg_fps`; run-to-run noise on a live scene is a few percent. Report the
settings with the numbers.
