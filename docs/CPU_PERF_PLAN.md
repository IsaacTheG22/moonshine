# CPU-side performance plan

Static analysis of the frame path and the startup path. **Nothing here is measured on a run of
this build**: every number below is either from a log the user already had (named, with its
date) or is labelled *unmeasured*. In-game A/B tests are queued in `PERF_TEST_CHECKLIST.md`
("CPU-side" section); switches are `LARP_CPU_*` and off by default until a run proves them.

## 1. What the logs say

* `vodka-0.7.0` `play.log.err` (older run): 389 of 507 hitches had `prep_ms` as the largest
  stage, `thin_wait_ms` caused a few 0.6-1.6 s stalls, `gpu_wait_ms` was 0, median in-world
  rate 27 fps against a 30 target (20-24 in dense areas of 6000-13000 draws/frame), median
  prep about 13 ms. So the title thread is CPU-bound in preparing and in waiting for the list
  workers; the GPU is not the limit there.
* `moonshine-test/logs/play.log.err` (14 Dec, 28 logical processors, 31 GiB): the startup
  hold queued 84058 pipelines from earlier runs (`quad_mask_variants=13773`,
  `drawn_preloads=5526`; 97500 being made at the first stall) with `workers=8` on 28 logical
  processors. After a first burst (about 1700 pipelines in the first seconds, blob hits) the
  count fell about 1-2 per second. See section 5.

## 2. The frame path and its cost model (stages, in `LARP_BENCH_LOG`'s `.cpu.csv`)

```
title threads --> list calls recorded as words (list/thin.rs front)         [title thread]
      |                      | closed lists go to READY (one Mutex<VecDeque>, one Condvar WORK)
      |                      v
      |            translator pool (larp-list-N, topology-sized): run_slice() per chunk
      |                      |  per chunk: lock Recording.inner, translate, publish `back` list
      v                      v
submit (thin.rs ~1100-1200): title thread waits for each Recording in submission order
      |      (timed 1 ms waits, inline-translates what is not yet taken)  --> thin_wait_ms
      v
host.rs prepare (prep_ms, pre_prep_ms): resolve pipelines, descriptors, barriers, copies
      |
      v
ExecuteCommandLists --> present --> frame()  (counters swap here)
```

| Stage | Counter (`.cpu.csv`) | What it contains | Cost model (unmeasured) |
|---|---|---|---|
| pre-prep | `pre_prep_ms` | lock acquisition and set-up before prepare | one lock round trip per submission |
| prep | `prep_ms` | host-side preparation of the frame's lists: pipeline lookup, descriptor staging, barriers, copy decisions | linear in draws (6000-13000/frame in dense areas) times per-draw work: hash lookups for pipeline/root signature/descriptor tables, `Arc` clones, tracing macros |
| thin wait | `thin_wait_ms` | the submitting thread waiting for translator workers | max over lists of (queue wait + translate time) when the pool is saturated; head-of-line because lists are waited for in submission order |
| heapfeed | `heapfeed_ms` | feeding the title's graphics heap to the card | proportional to bytes the title announces |
| frame wait / reflex / pso wait | `frame_wait_ms`, `reflex_ms`, `pso_wait_ms` | pacing waits and waits for a pipeline being made | pacing waits are not work; `pso_wait` is startup/first-use compile |
| gpu wait | `gpu_wait_ms` | fence waits on the card | 0 in the old log |
| translator load | `tr_load` | busy time of the pool / (frame time x threads) | tells whether `thin_wait` is saturation (load near 1) or ordering (load low) |

`tr_load` is the decisive new counter: if `thin_wait_ms` is large while `tr_load` is low, the
wait is head-of-line / hand-off latency, not a lack of threads, and more threads will not help.

## 3. Shared state and costs on the hot path (read from code)

1. **One ready queue.** `thin.rs`: `static READY: Mutex<ReadyQueue>` plus `static WORK: Condvar`.
   Every closed list takes the mutex to enqueue; every worker takes it to dequeue and to
   hand off (`handoff` uses `try_lock`). With 8-12 workers and thousands of lists per frame
   this is a contention point and a wake-up storm (`notify_one` per list). *Rewrite:* per-worker
   deques with stealing (section 6, item 2).
2. **Submission-order waits.** The title thread resolves slots in order and sleeps in 1 ms
   steps (`wait_for_change(.., 1 ms)`): up to 1 ms of added latency per wake-up and
   head-of-line blocking behind the slowest earlier list. *Rewrite:* park/unpark with
   the recording's own wake (`moved` condvar exists), and keep `required` priority boost.
3. **Per-chunk lock.** `Recording.inner` is locked once per chunk by the worker and again by
   the waiting thread; chunks are small, so lock traffic scales with list size.
4. **Allocations.** `Vec<u64>` chunks are recycled (`give_back`); remaining per-list heap
   work is the `Arc<Recording>` and the reference vectors (`release_refs`). Per-draw
   allocations in `prepare` were not enumerated statically (the file is 16k lines): add
   an allocation counter first (section 6, item 7).
5. **Pipeline lookups.** Each draw resolves its host pipeline through maps keyed by strings
   (`pipeline_key` is a hex string; `Pending::key()`): a hash of a 32-character string per
   lookup. *Rewrite:* precomputed 128-bit key, per-thread direct-mapped cache in front.
6. **Tracing.** `tracing::info!` with fields is cheap when disabled but not free in a loop of
   thousands; per-draw macros should be compiled out or sampled.
7. **Counters themselves.** `note_hitch_us` is a relaxed `fetch_add` per call and only when
   `LARP_HITCH_MS` is not 0 (default 65): negligible.

Syscalls per frame, page-fault cost of mapping and descriptor copy volume were **not**
profiled statically and are listed as measurement tasks in the checklist (ETW / `perf`-style
sampling is the right tool, not reading code).

## 4. Thread topology

Already in the tree before this work (`larp-core/src/topology.rs`, commit `b44c36c`): detection
by `GetLogicalProcessorInformationEx` (efficiency class, L3 domains), a pure `Plan::decide`
with synthetic-topology tests (Intel 8P+16E, 7800X3D, two-CCD 16C, 7950X3D, 4C, 6C/12T,
Meteor Lake with an LP-E island), `LARP_THIN_THREADS` / `LARP_THIN_CORES` / `LARP_TOPOLOGY=0`
overrides, translators sized and pinned from it.

Added here:

* `LARP_CPU_SOFT_SETS=1` (off): `place_current_thread` uses CPU sets
  (`SetThreadSelectedCpuSets`, ids from `GetSystemCpuSetInformation`, parsed by the pure
  `cpu_set_ids`, tested) instead of `SetThreadAffinityMask`. The scheduler prefers the set but
  may leave it when those cores are busy, so a translator is never starved by a pinned title
  thread. Falls back to the hard mask if the system gives no sets. Used for the translators.
* Gaps that remain (candidates, not done): the pipeline compile workers still size from
  `available_parallelism` and a total-RAM table (section 5); `larp-hle/.../placement.rs`
  `bind_background_ecores` still uses a hard mask and its own `spare_cores` rule instead of
  `Plan.background`; dstorage inflate workers (`dstorage.rs` ~548) and mip workers
  (`mips.rs` ~1383) use `available_parallelism`. They should take `Plan.compile` /
  `Plan.storage`. Not changed because each needs the in-game memory behaviour checked.
* A work-stealing job system for recording/translation is the largest change; it is designed in
  section 6 and not built, since it cannot be validated without running the title.

## 5. Startup: why the prepared cache does not cover the runtime queue

Findings (from code and the test copy's files, read-only):

1. **`prepare-shaders --pipelines` does not make the title's pipelines.** It translates each
   shader container and runs `check_pipeline(device, name, shader, &mut stubs)`: the shader
   against a *stub* partner (`VertexStubs`, `host::stub_ps()`), once per shader (25753 for
   25985 shaders in `prepare-moonshine.log`). The runtime compiles real graphics pipelines:
   vertex+pixel (or mesh+pixel) pairs with real render-target formats, blend, depth and
   rasteriser state, and their quad-mask variants. The runtime queue is `created-pipelines.bin`
   (84058 entries listed in the log, 52 MB on disk) = every pipeline the title ever created in
   earlier runs; prepare covers a different, smaller, set (one stub per shader), so it cannot
   make the runtime's work disappear. At best it warms the driver's shader cache.
2. **Blob names change with every translation or build.** A blob's name is
   `blake3(kind, root signature, translated code, state)` (`blobs::name`), and the warm manifest
   that lets a start skip translating is keyed by an identity that includes the executable's
   hash and the translation settings (`manifest.rs` `Parts`). Any translator change (this fork
   merges upstream and rewrites translation often) changes names, so earlier blobs are never
   hit. Evidence in the test copy: `cache/pipelines/blobs/00..` hold files from 11, 12, 13 and
   14 December, only about 3% written on the 14th (25 of about 1330 in three shards), and the
   manifest on disk is `warm-manifest-v1.bin` (9 KB) although this source writes
   `warm-manifest-v2-<identity>.bin`. After the first burst of hits (~94/s, unmeasured as a
   sustained rate) the rest are cold compiles at 1-2/s.
3. **Only 8 compile workers on 28 logical processors.** `memory_cap` (`pipeline/make.rs`) maps
   total RAM 25-32 GiB to 8; `worker_limits` takes `min(logical*3/4, cap)` and the held burst
   `min(logical, cap)`. The log says `workers=8 while_held=8 logical=28 avail_phys_mb=19500`
   while `fit_to_free_ram` (1.5 GiB per worker) would have allowed 12. The in-world cap is
   `(logical/6).clamp(1,3)` = 3.
4. **Everything ever created is queued and the title is held for all of it.**
   `LARP_LAZY_PIPELINES` (off by default) would queue only the drawn history (5526 + variants)
   instead of all 84058; `waits_for_all()` makes every draw wait for its pipeline however long.
   The compile at 1-2/s with 97500 pending is therefore a many-hour queue, not a hang.
5. The compile workers run in the "bulk" state (unbound, `NORMAL` priority) while the title is
   held; the E-core offload applies after the hold. That part is as designed.

What changed (off by default, `LARP_CPU_PIPELINE_SCALE=1`): the held startup burst is sized
from the RAM free at the start and the cores (`widen_for_free_ram`: 1.5 GiB each, a seventh of
the logical processors left to the title, at most 24, 8 on AMD) instead of the total-RAM table;
on the test copy that is 12 instead of 8 (arithmetic, tested; the speed-up is *unmeasured* and
bounded by the driver compiler, which may not scale linearly). The steady in-world count is
unchanged.

Not changed, recommended next (needs a run to judge):

* Make `prepare` run the same real-pipeline creation as `listed()` for the drawn history, so
  blobs exist before play (a `prepare --pipelines=drawn` that calls the runtime's
  `Pending::make` path with the manifest and blob writer on). That is the real fix for "prepared
  but still compiling": it moves 5.5k-20k real compiles out of the title's hold.
* Make the hold drawn-only by default (`LARP_LAZY_PIPELINES=1` semantics) and compile the rest
  in the background with a base-PSO fallback, as quad variants already do.
* Key blobs by translator-output identity only when the translator output is unchanged; today
  that already holds (name hashes the code), so the loss is the *manifest* (identity includes
  the exe hash), which only saves the re-translation, not the compile. Keeping the manifest
  across exe builds that did not change translation would save the translate step; it needs a
  translator-version component in place of the exe hash and is unsafe without tests.
* The per-sample test: run the title twice on the same build and compare `pipelines: ... queued`
  and the `being_made` curve (checklist item C1).

## 6. Ranked rewrites (by expected payoff, all unmeasured)

| # | Rewrite | Targets | Expected payoff | Risk | Status |
|---|---|---|---|---|---|
| 1 | Prepare real pipelines/blobs; drawn-only hold | startup hold (hours at cold) | removes the hold on a warm install | medium | designed, not built |
| 2 | Per-worker deques + stealing; targeted wake-ups instead of one `Mutex<VecDeque>`+`Condvar` | `thin_wait_ms` | removes lock contention and wake storms; helps if `tr_load` is high | high | designed |
| 3 | Event-driven submit wait (no 1 ms polling), complete-in-order scan | `thin_wait_ms` stalls of 0.6-1.6 s need the cause found first (trace with `LARP_THIN_TRACE_MS`) | medium | designed |
| 4 | Pipeline lookup by precomputed 128-bit key + thread-local direct-mapped cache | `prep_ms` | proportional to draws | low | designed |
| 5 | Per-frame bump arena for per-draw temporaries; SoA for draw state | `prep_ms`, allocator pressure | medium | high (host.rs is 16k lines) | designed |
| 6 | Redundant-barrier elimination / batching in `barriers.rs` | `prep_ms`, GPU | depends on counts: add counters | medium | counters first |
| 7 | Allocation and lookup counters in `prepare` | evidence for 4, 5, 6 | none directly | none | checklist item |
| 8 | Topology-sized compile/storage/mip workers (`Plan.compile/storage`) | startup, streaming | small | low | gap listed in section 4 |
| 9 | Descriptor copy minimisation (copy ranges rather than per-slot) | `prep_ms` | unknown without volume counters | medium | needs counters |

Why the core of 2-5 is not built here: the session cannot run the title, `host.rs` is a
16,000-line file edited concurrently by other sessions, and the old log's dominant stage
(`prep_ms`) is not attributable to a function from code alone. Building a lock-free queue
on a guess would be an unmeasured behaviour change in the one path whose failure is a hang
or corrupt frame. The counters added here (and the checklist) are what decides which of 2-6
to build, with a run that takes about ten minutes.

## 7. Switches added

| Switch | Default | Effect |
|---|---|---|
| `LARP_CPU_SOFT_SETS=1` | off | translators placed by CPU sets (soft) instead of a hard affinity mask |
| `LARP_CPU_PIPELINE_SCALE=1` | off | startup compile burst sized from free RAM and cores |
| `LARP_BENCH_LOG=<path>` | off | now also writes `<path>.cpu.csv` (columns in `host/cpustats.rs`) |

`LARP_CPU_*` variables are excluded from the pipeline manifest identity (they change no
pipeline description), so toggling them does not invalidate the warm manifest.

## 8. Status (resume here after a restart)

Done (pushed): plan and findings (sections 1-6), `LARP_CPU_PIPELINE_SCALE`, `LARP_CPU_SOFT_SETS`,
`<bench>.cpu.csv` counters, checklist C0-C6.

Use now for startup, no code needed (existing switch, unmeasured): `LARP_LAZY_PIPELINES=1` in
`env.ps1` queues only the drawn history (about 5.5k plus variants) instead of 84k, plus
`LARP_CPU_PIPELINE_SCALE=1` for 12 instead of 8 workers.

Next, in order: (1) `prepare` makes the real drawn-history pipelines and blobs (§5); (2) per-worker
deques with stealing in `list/thin.rs` behind `LARP_CPU_STEAL=1`, event-driven submit wait; (3) lookup
cache and arena in `host.rs` prepare after `.cpu.csv` evidence (C0); (4) `Plan.compile/storage` for
pipeline, dstorage and mip workers.

## 9. PSO dedup by key (handed over by upstream-rewrite)

Read from `pipeline/make.rs`: title pipelines with equal keys already share one `Pending` (`SHARED`,
key = blake3 of stage/container hashes plus all graphics state). What is not shared: different
title keys whose *host* description is identical (state the host ignores, replacement shaders with
the same bytes: the log shows distinct hashes with equal blake3). Their blob name is equal, so a
blob-only warm is already skipped for the second (`blobs::unless_on_disk`), but a *kept* (drawn)
pipeline makes its own host PSO again from the blob. A name-keyed share would save that host PSO
and its load. How many it saves is unknown: `LARP_CPU_DEDUP_STATS=1` (counting only) adds
`pso_names` and `pso_dups` to `.cpu.csv`. If `pso_dups` is a large fraction of the drawn set,
build the share (a `HashMap<name, Arc<HostPipeline>>` consulted in `Pending::make`, dropped with
the last user); otherwise leave it. Checklist item C7.

## 10. Correction and new counters

§3 items 1-2 described the thin path from the older tree. The tree now (v0.7.3 merge) submits a
batch with `required` marking, claims the largest queued recording inline, steals queued ones
before sleeping, and waits on the target recording's own condvar (5 ms timeout), not 1 ms polling.
What remains from §3 is the single `READY` mutex plus O(n) position scans (`claim`, the steal
loop) and per-list wake-ups. The `.cpu.csv` now has `ready_contended`, `ready_wait_ms`,
`ready_peak`, `inline_lists`, `inline_ms` to say whether the shared lock is a problem at all: if
`ready_wait_ms` per frame is small against `thin_wait_ms`, sharding the queue (a stealing pool)
would not help and the time is in translation itself. A stealing pool is deliberately not built
before that evidence (C0): its scheduling rules (`required` promotion, `handoff`, largest-first,
`claim`) are coupled to the one queue and a wrong change hangs the submission.

## 11. #2420 (CPU regression on 4C/8T, v0.7.3), static reading only

On 8 logical processors `subrender::default_workers` gives `(8/2).clamp(6, most)` = 6 title recording
workers, and the topology plan gives `(8/2).clamp(2, 8)` = 4 translators, unpinned (no spare cores):
10 recording threads plus the title's own threads on 4 physical cores. Candidates, in order of
test cost: `LARP_SUBRENDER_WORKERS=5` (the built-in count, off the added workers), `LARP_THIN_THREADS=2`
or `3`, `LARP_TOPOLOGY=0`, `LARP_THIN_PRIORITY=0`. Do not change defaults without the reporter's
`.cpu.csv` (`tr_load` low = too many translators). Checklist C8.
