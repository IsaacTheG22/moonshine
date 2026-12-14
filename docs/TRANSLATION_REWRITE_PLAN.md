# Translation layer rewrite plan

Owner: the `upstream-rewrite` session. Status lives in `docs/TRANSLATION_REWRITE_STATUS.md`; in-game
evidence requests live in `docs/PERF_TEST_CHECKLIST.md` (section "Translation rewrite").

Ground rules for everything below:

1. **Nothing here claims a speed-up.** Every efficiency item is labelled *unmeasured* until a
   `LARP_BENCH_LOG` before/after pair exists (`docs/BENCHMARK.md`). The work is: make the cost
   observable (counters), make the design cheaper by construction, and make each change switchable.
2. **Every big change is behind a switch until proven.** Environment variable first
   (`LARP_<AREA>=0|1`), F10 setting only after in-game evidence and only by the menu owner. The
   default of a risky change stays *off* (or the old behaviour) until the evidence in the checklist
   is in. A change that cannot be switched is split until it can.
3. **No game data in the repo.** Test programs are assembled from text (`gfx10::sp3`), generated, or
   fuzzed. The user's local binary may be analysed statically with throw-away tools kept outside the
   tree; only derived *rules* (never bytes of the title) go in.
4. Branding and ownership as in the repo: program `moonshine.exe`, `MOONSHINE_*` build variables,
   `LARP_*` runtime switches kept; NVIDIA RTX is the target; Intel and AMD CPUs.

## 0. What is there (survey)

### 0.1 Pipeline of one shader

`crates/larp-shader` takes the console's DXBC container ([`dxbc`]), reads its `DXIL` part and the
zlib-compressed **GFX10 (RDNA) machine code** that rides beside the bitcode, and builds a host
shader from the machine code:

```
GFX10 words --gfx10::{opcodes,fields,sp3}--> Instruction
            --ir::Program (1:1 SSA, SCC/M0/EXEC explicit, phis at joins)-->
            --structure (CFG -> structured if/loop, exec-mask regions)-->
            --emit::lower  (17.3k lines: per-opcode lowering, wave/lane model, resources)-->
            --emit::bitcode (+ opt, loops, pairs: own DXIL bitcode writer and optimiser)-->
            --emit::container + validator--> DXBC container with DXIL, signed on load
```

Lowering variants are *tried in order* (`emit/mod.rs` "form tried"): general form first, then forms
chosen by program rules. `native.rs` (HwStage, root parameters, used resources) and `resource.rs`
(2.5k lines: descriptors, structured views, counters) describe the resource model; `io.rs` the
inputs/outputs; `spill.rs` scalar spills parked in VGPR lanes; `bvh.rs`/`emit/rayquery.rs` the RT
acceleration-structure and ray-query lowering.

The translator emits **DXIL directly**, not HLSL. Consequence for validation: there is no textual
HLSL to diff; the comparable artefacts are the `ir::Program` (reference semantics), the
`bitcode::Module` (emitted SSA, with an in-tree constant evaluator `eval_integer` in `bitcode/opt.rs`)
and the container bytes (checked by `emit::validator`).

### 0.2 Per-program special cases (`emit/by_hash/*`)

The module comment says it: a rule by hash is *a symptom of a translator gap* ("what many programs
need is a rule of the translation itself"). Inventory (entries, counted from the tables; the code
tables carry long derivation comments, which are the real spec of each gap):

| table | entries (approx.) | what an entry means | gap it papers over |
| --- | --- | --- | --- |
| `CODE` (`code.rs`) + `DEFRAG_SCAN`, `FOG_TILE_BOUNDS`, `FOG_TILE_GUARD` | ~117 stretches | GFX10 words swapped for other GFX10 words, on 32-lane hosts or all hosts | wave64 console code that has no direct wave32 form: cross-lane (`readlane`, `ds_swizzle`, DPP, `mbcnt`) over 64 lanes; LDS use that exceeds the allocation; loops whose bound is read from lanes |
| `LDS_BYTES` | 2 | LDS size for replaced code | LDS allocation model |
| `Rules`/`TABLE` (`rules.rs`) | 11 | lowering differently for one program | form selection (see section 1.4) |
| `WHOLE` | ~46 | whole-program form (e.g. lane pairs, half-wave) | wave-size mapping |
| `IDLE_LDS_READS` | ~32 | LDS reads known idle | dead-LDS analysis |
| `ALIKE`, `HALF_WAVE_LDS`, `BATCHED_LANE_READS`, `COUNTED_VIEWS`, `CHOSEN_SAMPLERS`, `OWN_BARRIERS`, `ORDERED_VIEWS`, `EXCHANGED_ADDS`, `STRIPPED_GONE`, `BOUNDED_SCALAR_READS`, `ROUNDED_POINT_SAMPLES` | ~150 total | "the list says for which programs an analysis that is general is on" | analyses written general but gated by hash because they were only validated on one program |

Two observations drive the plan:

* Many *lists* are not exceptions at all: the analysis is general and the list is a **validation
  allow-list** (nobody could prove it safe everywhere). A corpus-free validator (section 1.1) converts
  these from "allow-list" to "on, with a checked precondition and a runtime-visible refusal".
* The ~117 `CODE` stretches are real exceptions: they encode a missing *wave-semantics* feature. The
  fix is in the lowering of wave ops, not more stretches (section 1.3).

### 0.3 Command lists and submission (`crates/larp-gpu`)

* `list/thin.rs` (2.8k lines): the title's deferred command lists are *written down* on the title's
  threads and *translated* to D3D12 calls by a pool of translator threads (`larp-list-N`), each
  recording slice-by-slice (`run_slice`), with a ready queue under one mutex + condvar (`READY`,
  `WORK`) and table shards (`SHARD`, `MOST_THREADS`). Pool size today: `LARP_THIN_THREADS`, else
  `logical/2` clamped 2..8 (6C/12T measured by the previous author), else `LARP_SMT_OFF_TUNING`
  via `cpucores.rs` (an opt-in port).
* `passrec.rs` (pass recording), `barriers.rs` (resource-state tracking and batched barriers),
  `descriptor/*` (host descriptor heaps, staging, ring), `pipeline/*` (PSO creation `make.rs`,
  disk cache `blobs.rs`, warm manifest `manifest.rs`, quad preload), `host/*` (device, queues,
  fences, submit `sendprep.rs`), `bvh.rs`/`rt.rs` (acceleration structures).
* Threading outside `larp-gpu`: `larp-loader/src/threads.rs` (title thread creation),
  `larp-hle/src/modules/placement.rs` (maps the console's 8 processors to the host's fastest-class
  cores with `SetThreadAffinityMask` interception, `LARP_CORES`, `LARP_FAST_MIN_PROCESSORS`,
  background E-core binding), `pipeline::worker_builder` (compile workers), `dstorage` workers,
  `apu` workers. Each of these chooses its own count and mask from its own reading of the
  topology. **There is no single owner of "how many threads, where".**

### 0.4 Known visual bugs (from `docs/KNOWN_BUGS.md`)

RT local-shadow black blocks on a 16x16 tile grid (#1601 #1553 #1487 #1757, larp #2806), sun-shadow
blocky tiles (#1506...#4979), water neon outlines/aliasing (#1716 #1471, #1816 #2128 #925 #5320),
halos/fringing (#1596), night/reflection black artefacts (#1723 #1572, larp #433...), clouds
(#1713 #1627), RTX 50 block corruption from wave64 `readfirstlane` with empty EXEC (#5793).
The common ingredient of the 16x16 grid bugs is **lane/tile granularity**: 16x16 = 256 = 4 console
waves of 64; on a 32-lane host a tile spans 8 warps and any *wave-wide* value (a `readfirstlane`,
a ballot, an atomic counter claimed by "the first lane") now exists once per 32 lanes, not once per
64. A tile-wide decision made by lane 0 of 64 is then made by two lanes that may disagree.

---

## 1. Shader translation correctness

Goal: "every shader properly translated" becomes a **checkable property** rather than a belief.

### 1.1 Corpus-free validation harness (M1.1 .. M1.5)

Principle: three independent artefacts per test program, compared on generated inputs.

1. **Reference**: a GFX10 *semantic interpreter* over the decoded instruction list (done in part:
   `crates/larp-shader/tests/refexec.rs`, an integration test so it is never part of the translator's
   identity / cache key; it uses only the public `gfx10::decode` and `Instruction::fields`). It models: 64 or 32 lanes with EXEC, SGPR/VGPR/SCC/VCC/M0, LDS array,
   a flat memory for buffer ops, f32/f16/i32 ALU with the console's rounding and denorm modes
   (MODE register fields tracked as state), `s_*` scalar ALU, `v_*` ALU, cross-lane ops, `ds_*`.
   It is *the spec*; its own correctness is established against the instruction tables in
   `gfx10::opcodes` (every opcode handled or listed as `unmodelled`, and the list is a test
   expectation so that adding an opcode to the translator without modelling it fails CI).
2. **Emitted**: the lowered `bitcode::Module` evaluated by a small SSA interpreter (new, to live beside it in `tests/`): the module has a closed instruction set (the writer's own), so
   the interpreter is bounded: arithmetic, select, phi, loads/stores to modelled resources, the wave
   intrinsics (as 32-lane warp semantics: `WaveReadLaneAt`, `WaveActiveBallot`, `WaveGetLaneIndex`, quad ops).
3. **Generated programs**: a program generator (`proptest`-free: a seeded xorshift so that CI is
   deterministic and failures print a seed) that emits machine words from a grammar: straight-line ALU,
   divergent if/else with EXEC masks, loops with data-dependent trip counts, LDS producer/consumer
   with barriers, cross-lane ops, 16-bit and packed math, `buffer_load/store` and image samples
   against a modelled resource table. `gfx10::sp3` is a *disassembler* only, so the generator uses a
   small encoder (SOP1/SOP2/SOPC/SOPP/VOP1/VOP2/VOPC/VOP3; already started in
   `tests/refexec.rs`, whose `encoders_name_what_they_mean` test checks every encoder against the
   decoder's opcode names). No title bytes are involved.

Differential test = run (1) with 64 lanes **and** 32+32 lanes (two warps with a shared LDS)
against (2) in 32-lane mode; compare the observable state (stores, LDS, final VGPR outputs).
Mismatch prints seed + the sp3 text + both traces.

Milestones (each independently mergeable, each adds tests only until M1.4):

| id | deliverable | exit criterion |
| --- | --- | --- |
| M1.1 | opcode coverage table: for every opcode in `gfx10::opcodes`, `modelled` / `unmodelled` / `not-lowered`, generated and asserted in a test | table committed; unmodelled list is the todo list |
| M1.2 | `refexec` scalar ALU + VALU int/f32 + EXEC/branch + SCC; golden tests per opcode from the ISA doc semantics | all modelled opcodes have >= 1 unit test with edge operands (0, -0, denorm, inf, NaN, INT_MIN, shifts >= 32) |
| M1.3 | `bitcode::Module` interpreter, differential run on generated straight-line + branching programs | 10k seeded programs/min in CI, zero mismatches or each mismatch has an entry in `KNOWN_DIFFS` with a bug id |
| M1.4 | LDS/barrier/cross-lane + wave64-on-wave32 differential: the point of the harness | each `CODE` stretch family has a generated program that exercises the same cross-lane pattern; the harness passes with the *general* lowering and the stretch removed (section 1.3) |
| M1.5 | resource ops: sampling (cube/array/shadow/offset/LOD bias), buffer, descriptor indexing (nonuniform) against a software sampler | the sampler model is the *spec as the title used it* and documented per feature in section 4 |

Risk: the reference interpreter can be wrong in the same way as the translator (same misreading of the
ISA). Mitigation: derive the reference *semantics* from the opcode table fields (not from the lowering
code), keep the two code paths disjoint, and write golden values by hand from the published RDNA
ISA text for the opcodes involved in each known bug.

Rollback: harness is test-only; nothing ships.

### 1.2 Special-case inventory -> general fixes (M1.6 ..)

For each `by_hash` table: write the *predicate the table encodes* (the comments already derive it)
as a function of the IR, run it over a generated corpus to show it holds on the generated shapes,
and make the table an **assertion** rather than a switch:

* *Allow-list tables* (`ALIKE`, `COUNTED_VIEWS`, ...): add `analysis::check_precondition(program)`;
  if it holds the form is applied for every program, else refused with a log line naming the failed
  precondition. The table survives one release as `LARP_BYHASH_ONLY=1` (old behaviour) so a
  regression is a one-variable A/B, then is deleted. Each conversion changes the translation of
  programs not in the list, so it is gated: `LARP_TRANSLATE_GENERAL=0|1`, **default 0**, and the
  flag is part of the translation cache key so a toggle never serves a stale cache entry.
* *Code stretches*: section 1.3.
* Order: first the lists whose analyses are already phrased as general (`IDLE_LDS_READS`,
  `STRIPPED_GONE`, `BATCHED_LANE_READS`), last `OWN_BARRIERS` / `CODE`.

Deliverable per table: a doc comment "precondition", the checker, a test that feeds a generated
program that satisfies it and one that violates it, and the `LARP_TRANSLATE_GENERAL` hook.

### 1.3 Wave32 vs wave64 semantics on 32-lane NVIDIA warps (M1.7 ..)

Consoles run 64-lane waves (or 32 for some stages); NVIDIA warps are 32. The translator maps a
console wave to *either* a 32-lane warp (`half-wave` forms) *or* two warps cooperating through LDS
(`pairs`, `LanePairs`, `emit/wave.rs`, `emit/bitcode/pairs.rs`). Correctness hazards, each a test
family in M1.4:

1. **Wave-wide uniform reads** (`v_readfirstlane_b32`, `s_ff1`, `ballot`, `exec == 0` tests): with 64
   lanes mapped to two warps, "the first active lane of the wave" must be *the same lane for both
   halves*; if low-half EXEC is zero, first lane is in the high warp. The empty-EXEC case is the
   #5793 Blackwell block corruption (`readfirstlane` with empty EXEC returns lane 0's stale value
   on the console but an unspecified lane on the host). Rule: the translated `readfirstlane` is
   `select(any_active, value_of_first_active_lane, previous_sgpr)` in both halves, exchanged through
   one LDS word per wave, never a bare `WaveReadLaneFirst` that is undefined with no active lane.
2. **Per-wave atomics** ("first lane adds the popcount"): two warps must add *once per console wave*
   when the title assumes one atomic per wave (it affects append counters: the `CS_CollectTriangles`
   comment documents exactly this and notes the order changes). Test: counters total identical,
   slot assignment may permute; assert on the multiset.
3. **`ds_swizzle` / DPP / `v_permlane`** across the 32-lane boundary: lane `l+32` is in the other warp.
4. **Derivatives and quads**: quad = 4 adjacent lanes; both layouts keep quads inside a warp. Test that
   `ddx/ddy` on a 64-lane wave mapped to two warps equal the interpreter's quad model for helper lanes
   (helper lanes after `s_wqm`/discard must keep running for derivatives).
5. **LDS size and addressing**: a 1024-thread group = 16 console waves = 32 warps; LDS offsets are per
   workgroup so it is the same, but `ds_*_b64`/`b96`/`b128` alignment and bank behaviour differ; the
   `LDS_BYTES` table exists because the title's allocation is smaller than what the replaced code
   uses (`half-wave` forms keep both halves' data). Plan: compute the LDS requirement in the lowering
   (`required_lds(program, form)`) and size the group's shared memory from it, retiring `LDS_BYTES`.
6. **EXEC-mask regions and phis** (structure.rs): a loop whose back-edge depends on a wave-wide
   condition (`s_cbranch_execnz`) must be a *warp-uniform* condition on both halves (all-reduce across
   the two warps through LDS + barrier, or the 64-lane form).

Implementation steps (each `LARP_WAVE_GENERAL=1`, default off until the evidence list passes):

* S1: one `WaveModel` struct in `emit/wave.rs` describing "console wave -> host warps" (1:1, 1:2,
  half) and *every* wave op lowering asks it, replacing the per-op ad-hoc checks. Mechanical.
* S2: `readfirstlane`/ballot/any/all via the model with the empty-EXEC rule above.
* S3: per-wave atomics via the model.
* S4: remove `CODE` stretches family by family, each family guarded by the differential test that
  covers it, and keep the old stretch table reachable with `LARP_WAVE_GENERAL=0`.

### 1.4 The feature checklist (translator-level)

Each bullet has: a spec test in `refexec`, an emitted-code review item, and a row in section 4.

* **Derivative / quad ops**: `ddx/ddy` fine vs coarse, `v_interp_*`, `s_wqm_b64`, helper lanes and `discard`.
* **LDS/GDS**: `ds_*` atomics return values, `ds_add_rtn` ordering, GDS (`ds_gws_*`, `gds` bit) -
  the title may use GDS counters for append buffers: map to UAV counters, test the sequence.
* **Bindless / descriptor heap indexing**: `ResourceDescriptorHeap[i]` with `NonUniformResourceIndex`
  where `i` is divergent: wave-uniform detection (`emit/shader/nonuniform.rs` upstream) must be sound:
  an index derived from a VGPR is nonuniform *unless proven uniform*; a missing `NonUniform` annotation
  on NVIDIA produces the first-lane-wins texture on a whole warp (the "tile" artefact family). Test:
  generated divergent index programs; assert `NonUniformResourceIndex` present on every dynamic
  index whose provenance includes a lane-varying value.
* **f16 / packed math** (`f16native.rs`, `halves.rs`): `v_pk_*`, `v_fma_mix`, opsel, clamp; native f16 on
  Turing+ vs emulated; double rounding in `fma16` (known issue: "fma16 double rounding", larp #6671 list).
* **Denorm / NaN / saturation / rounding**: MODE.denorm per type and MODE.round tracked as program
  state (`LARP_HOST_FLOAT` bits exist; the invalid-value masking bug `& 0b111` in `host_float_bits`
  must resolve invalid values to 0 with a warning - tracked in `BUG_HANDOFF_upstream-rewrite.md`).
  `legacy_mul` (0 * inf = 0): transitive finiteness analysis (ported in #1795) must be proven by
  the harness: generated programs with inf/NaN inputs, compare.
* **Cube / array coordinates**: `v_cubeid/sc/tc/ma` and `image_sample_*_cube`, face selection ties.
* **MSAA**: `image_load_mip`, sample index, `image_get_resinfo` on multisampled resources, resolve.
* **Shadow compare**: `image_sample_c*`: depth compare operator, border, 16-bit depth precision; and the
  *sun-shadow min/max mip* read at the texel the console rounds to (#1246 shape): point-sample rounding
  (`ROUNDED_POINT_SAMPLES`) is a general feature: console rounds texel centres differently from D3D for
  point filtering at certain LODs.
* **Sample-offset semantics**: offsets are 6-bit signed in the console and applied before filtering at
  the sampled mip; D3D's constant offsets are 4-bit immediate -> dynamic offsets need `SampleGrad`
  with computed gradient shifts or a manual gather.
* **UAV coherence**: `glc/slc/dlc`, `buffer_wbinvl1`, `s_waitcnt vmcnt` as ordering points between a
  write by one wave and a read by another (RT acceleration data, shadow atlas feedback). D3D12 UAV
  writes need `globallycoherent` and `DeviceMemoryBarrier` pairs; the lowering must emit them where
  the title relied on `glc`. Test in M1.4 with two-warp producer/consumer programs.

### 1.5 Known visual bugs, attack order (M1.8 ..)

Each has a hypothesis, the *single measurement/log* that confirms it, and the fix location. None is
claimed fixed until the in-game test in `PERF_TEST_CHECKLIST.md` passes.

1. **RT local-shadow black blocks on the 16x16 tile grid** (#1601 #1553 #1487 #1757; larp #2806).
   Hypothesis A (translator): a tile-wide value claimed through a wave-wide first-lane operation
   (1.3 items 1-2) is made per warp (32) not per wave (64) -> two warps of one tile disagree.
   Hypothesis B (resource): the tile's shadow-atlas entry is broadcast from the allocating lane (the
   #1614 fix, ported) - if the entry index crosses a 32-lane boundary the broadcast needs the pair
   exchange. Hypothesis C (precision): constant-cost mask in the local-shadow pass (larp #2806 root
   cause). Evidence: `LARP_DEBUG_RT_SHADOW` capture of one frame; the grid *aligned to 16 px* in the
   screenshot and independent of resolution scale => A/B; aligned to the *render* grid => C.
   Work: (i) reproduce the lane pattern in M1.4 with a generated program mirroring the pass
   structure (not its code); (ii) implement the `WaveModel` pair broadcast (S2) for the tile
   classify and local-shadow-tile programs; (iii) switch with `LARP_WAVE_GENERAL`.
2. **Water neon outlines / aliasing / fringes** (#1716 #1471; larp #1816 #2128 #925 #5320): outlines at
   shorelines = a reflection/refraction sample taken at the object/water edge with the *wrong depth
   compare* or an *uninitialised alias-pool tile* (#5320 fixed by alias-pool zeroing, check that it
   is in tree). Work: audit `draw/water.rs`-adjacent state (upstream added `draw/water.rs`), the
   zero-on-discard path in the alias pool (`aliaspool`/`ownedslab`), and the shadow-compare + sample
   offset items of 1.4. Evidence: a capture where the outline colour equals a texel of a *previous*
   frame's different resource => alias reuse; equals the neighbouring valid texel => offset/clamp.
3. **Halos / fringing** (#1596 ported earlier: colour fringes around objects seen against water):
   upscaler input (reactive mask) vs translator (premultiplied alpha handling). Out of translator
   scope unless the compare shows a per-lane mismatch; handed to stability-perf.
4. **Night / reflection black artefacts** (#1723 #1572; larp #433 #1938 ...): black = descriptor
   slot clamped (larp #2085: view slots past 606,782 clamped to null) or a heap-bound read. Work:
   `descriptor/*` limit audit; log (rate-limited) every *clamped slot* with the shader hash that
   issued it - that log line is the evidence. This is a counter, added in section 2.5.
5. **Clouds** (#1713 #1627): blocky clouds = thick-3D depth-slab mip chain (#1628 / #991 ported
   earlier, in `larp-formats`; verify it survived the v0.7.2 merge: *yes if* `texture.rs` is
   upstream's and the slab tests pass) plus volume sampling precision (trilinear on 3D with
   `SampleLevel` vs console's LOD selection). Work: test `image_sample_l` on 3D vs software model.

---

## 2. Efficiency

All *unmeasured*; each item lists the counter that will measure it and the switch.

### 2.1 Translation / compile pipeline

* **Cache key audit** (`shader_cache`, `pipeline/blobs.rs`, `manifest.rs`): key = BLAKE3 of
  container + translator sources identity (`larp_shader::sources()`) + rules that apply to the program
  + driver/adapter id (#1057 ported) + every `LARP_*` switch that changes lowering. Add a test that
  *enumerates the switches* read by `larp-shader` (`std::env::var` greps are brittle: introduce
  `emit::switches::Switches` as the only reader, hashed into the key) so a new switch cannot forget
  the key. Counter: `shader_cache_miss_by_reason` (new container / sources changed / switch changed /
  driver changed).
* **Shader hash dedup**: identical `DXIL` parts across containers share a translation (keyed `~code`
  hash, as the by_hash module already notes); dedup before queueing compile work. Counter:
  `translations_deduped`.
* **Async compile and PSO library**: translation (CPU, ours) and `CreateGraphicsPipelineState`/`PSO
  library` (driver) are separate stages; the driver stage is the one that BSODs on RTX 50 under parallel
  load (vodka #1739). Policy: translation parallelism = topology plan `compile` workers (section 3);
  driver-compile parallelism **capped separately** (default 2 while the title runs, more at the launcher's
  "prepare shaders" phase when nothing else runs), `LARP_PSO_COMPILE_THREADS` override. Counter:
  `pso_compile_in_flight_max`, `pso_wait_ms`.
* **Less recompilation**: translation forms are *tried in order*; a failed form re-lowers from scratch.
  Upstream #1758 (lane analysis reuse across retries) removes one repeated analysis; extend: keep the
  `Program` + structure result across forms (immutable) and re-run only `lower`. Counter:
  `forms_tried_per_program` histogram in `translate` tool output.

### 2.2 Command-list translation cost (CPU, recording threads)

* **Batching**: calls recorded per slice (`run_slice`) already; target the *per-draw* overheads:
  descriptor table binds, root constant updates, redundant state sets. Plan: a per-list *state cache*
  (current PSO, root signature, root-parameter shadow, bound tables) that elides identical sets
  (counter `redundant_sets_elided`, `sets_issued`).
* **Fewer barriers**: `barriers.rs` tracks states per subresource; upstream rewrote ~700 lines in
  0.7.2. Plan: (a) split-barrier begin/end pairs only where a pass boundary separates producer and
  consumer; (b) merge adjacent transitions of one resource into a single `ResourceBarrier` call batch
  per pass; (c) UAV barrier reuse across RT batch splits (#1330 shape: *reuse*, which was ported).
  Counters: `barriers_per_frame`, `barrier_calls_per_frame`, `uav_barriers`.
* **Descriptor staging**: `descriptor/stage.rs` copies into the GPU-visible ring each draw. Plan:
  cache by *content hash of the table* so a draw reusing the previous table (very common in a pass)
  binds the same GPU handle (#1742 "descriptor list use on each host pipeline", ported). Counter:
  `descriptor_copies`, `descriptor_table_reuse`.
* **Avoiding per-draw allocations/locks**: allocation audit with a counting global allocator wrapper
  in `diagnostics` builds, attributed per recording thread; target: zero heap allocations in the draw
  path after warm-up (use per-list bump arenas). Locks: the `READY/WORK` pair is one mutex+condvar for
  every translator; with more translators (section 3) that is the first contended lock. Replace with
  a work-stealing deque pool (3.3). Counters: `list_ready_lock_wait_ns`, `recording_allocs`.

### 2.3 GPU-side cost of emitted code

* The emitter's own optimiser (`bitcode/opt.rs` 10k+ lines: GVN-like, loop opts) matters because the
  driver recompiles to SASS anyway; the highest-value reductions are those the driver cannot do:
  (i) *lane-pair exchanges through LDS* where a warp-local form exists, (ii) EXEC-mask materialisation
  (a 64-bit mask per branch in wave64-as-two-warps), (iii) redundant `NonUniformResourceIndex` on
  provably uniform indices (it forces a waterfall loop), (iv) 16-bit math kept 16-bit.
  Measure statically: instruction count of the emitted module per pass (`translate` tool prints it),
  waterfall count, LDS bytes, `dxil` size. Add these to the `translate` summary and a regression test
  that fails when a fixed set of generated programs grows past a recorded budget.
* RT: acceleration-structure rebuild policy (rt.rs, bvh.rs) already instrumented by `LARP_BENCH_LOG`
  (`rt_tlas`, `rt_blas`, `rt_upd`, `rt_us`).

### 2.4 Translation cost counters (measurement first)

New cheap counters (relaxed atomics, exported in `LARP_BENCH_LOG` as extra columns, see 2.6) and in
the once-a-second `info` line: `lists_translated`, `list_slices`, `translator_busy_ns` (per thread),
`translator_idle_ns`, `ready_queue_len_max`, `draws`, `redundant_sets_elided`, `barriers`,
`descriptor_copies`, `pso_wait_ms`, `shader_cache_hits/misses`, `translations_in_flight`.

### 2.5 Descriptor-clamp telemetry

Rate-limited warn naming the issuing shader hash for every descriptor index that is clamped to the
null descriptor (evidence for the black-texture family, 1.5 item 4). Zero cost unless it triggers.

### 2.6 `LARP_BENCH_LOG` fields (additive, appended at the end so `scripts/bench.ps1` keeps working)

`translators`, `translators_busy_pct`, `ready_max`, `pso_wait_ms`, `barriers`, `descr_copies`,
`topology_shape`, `hot_cpus`, `bg_cpus` (the last three are constant per run and printed once in the
header comment row). The analyzer script ignores unknown trailing columns today (verify at M2.1).

---

## 3. Hardware-adaptive threading

### 3.1 One owner: `larp_core::topology`

New module (`crates/larp-core/src/topology.rs`, pure + Windows reader). It parses
`GetLogicalProcessorInformationEx` core and cache records into a `Topology` (cores with efficiency
class and logical-processor masks; caches with level/size/mask) and `Plan::decide(&Topology,
Overrides) -> Plan`:

| output | meaning |
| --- | --- |
| `hot` / `hot_primary` | fastest efficiency class under the largest L3 domain (V-Cache CCD, or the only one); all logical processors / first processor of each core |
| `background` | every other usable processor: slower classes, or fast cores under another L3 domain; the slowest class is excluded when >= 3 classes exist (LP-E island) |
| `translators`, `translator_mask` | list-translator threads: on `background` when it has >= 4 processors, one per processor up to 12; else half the logical processors clamped 2..8, unpinned |
| `compile`, `storage` | shader-compile and storage worker counts, same split |

Rules and their reasoning are in the module doc. They deliberately **reduce to the previous
sizing** where the previous sizing was measured (6C/12T -> 6; 8C/16T single CCD -> 8, unpinned) and
only differ where a separate pool exists (hybrid, multi-CCD), where upstream's own change
(#1035: cap 12; "keep translators off the title's CCD on symmetric multi-CCD") points the same way.
Synthetic-topology unit tests: Intel 8P+16E, Core Ultra 8P+12E (no SMT), 6P+4E / 6P+2E thresholds,
Meteor Lake 3-class, AMD 7800X3D (8C/16T), 16C 2-CCD, 7950X3D with the V-Cache CCD numbered first or
second, 6C/12T, 4C, unknown host (counts 2..64), overrides, record parsing incl. other groups and
junk. All pure; no system calls.

Switches: `LARP_TOPOLOGY=0` -> old sizing (kill switch). `LARP_THIN_THREADS=<n>` and
`LARP_THIN_CORES=all|fast` keep their meaning. `LARP_CORES` (title placement) is untouched.
`LARP_SMT_OFF_TUNING` becomes redundant (the plan already ignores SMT siblings for the pinned pools) and is read only
when `LARP_TOPOLOGY=0`.

### 3.2 Wiring (staged, each switchable)

1. **Translators** (`list/thin.rs::configured_threads` and `start`): count and affinity from the plan.
   Pinning uses `SetThreadAffinityMask` on the translator thread (group 0), never on title threads.
   Unpinned when the plan says so. *Unmeasured.*
2. **Compile workers** (`pipeline/make.rs` `gameplay_cap`, `worker_builder`): count from `plan.compile`
   while the title is running; the idle-time count (prepare phase) stays larger. The existing
   RAM-guard throttles stay in force (min wins).
3. **Storage workers** (`dstorage`, `apu` workers): `plan.storage`.
4. **Title placement** (`placement.rs`): `better()` and the topology module compute the same thing
   (fastest class, largest L3). Plan: `placement` consumes `Plan.hot`, deleting its own parser, but
   **only after** its tests are ported to the topology tests (they encode real hosts). Until then it is
   unchanged. Done last because it is the riskiest (it intercepts the title's own affinity calls).
5. **Render/submission threads** (`host::frame_thread`, present/submit): `hot_primary`, one thread per
   physical core, never on an SMT sibling of another latency-critical thread.

### 3.3 Job system (M3.x)

Replace `READY` mutex+condvar queue with a small work-stealing pool (`larp_core::jobs`): per-worker
Chase-Lev deque (bounded ring, owner push/pop, thieves steal), a global injector for foreign
producers (the title's threads), parking with a futex-like `park/unpark` and a spin budget measured in
iterations (not time) so behaviour is deterministic in tests. Job kinds: *list slice*
(recording translation), *compile*, *storage*, each with a priority class; workers prefer their own
class and steal across classes only from a larger class when idle ("background work never steals the
translators' queue; translators may help compile when the list queue is empty"). Why only now: with
12 translators the single mutex+condvar becomes the contended resource; the counter
`list_ready_lock_wait_ns` (2.2) decides whether this ships: if it stays near zero, the job system stays
a library with tests and the old queue remains. Unit tests (deterministic, single-threaded
`step()` mode): FIFO per producer, steal order, no lost wakeups (model-checked with a seeded
interleaving driver), shutdown drains.

### 3.4 Evaluation without measuring now

Counters in 2.4 + the `topology:` startup line + bench columns. Test to run in game is queued in the
checklist: the same 3-minute route with `LARP_TOPOLOGY=0` and default, comparing `frame_ms`
percentiles and `translators_busy_pct`.

---

## 4. Series X parity checklist

Legend: **E** exact (same semantics on this GPU), **A** approximation (named), **G** gap (behaviour
differs or unknown), **?** needs in-game evidence. The title is a 4K/RT game on Series X (RDNA2: 52 CU, 64-lane waves,
ray accelerators, VRS tier 2, mesh shaders, sampler feedback, DirectStorage).

| feature / state | how handled | status |
| --- | --- | --- |
| Wave size 64 compute/pixel | two 32-lane warps with LDS exchange (`pairs`) or half-wave forms; `CODE` stretches for the residue | A (1.3) |
| Wave size 32 shaders | native warp | E |
| EXEC-mask divergence | structurizer -> structured control flow, phi | E (tests M1.3) |
| Quad ops / derivatives | native `ddx/ddy` | E/? (helper lanes) |
| LDS (64 KiB) | groupshared; `LDS_BYTES` fixups | A -> replace (1.3.5) |
| GDS counters | UAV counter buffers | A/? |
| f16 packed math | native f16 where driver exposes; emulated otherwise | A (fma16 double rounding) |
| Denorm / rounding mode | `LARP_HOST_FLOAT` state, default 0 | A |
| `v_mul_legacy` (0*inf=0) | finite-ness analysis, else explicit select | A -> proven by M1.3 |
| Texture formats (BC, tiled/swizzled layouts) | `larp-formats` detile (addrlib) | E (tests), thick-3D slab chain E after #1628 |
| Sampler: point rounding, LOD bias, anisotropy | host sampler + `ROUNDED_POINT_SAMPLES`, secondary LOD bias (#1099) | A |
| Sampler: shadow compare / border / offsets | D3D comparison sampler; offsets via shift | A (1.4) |
| Cube maps, array, 3D | native | E/? |
| MSAA (4x/8x) + resolve | D3D12 MSAA; custom resolve for HDR | E/? |
| Depth: reversed-Z, 24/32 bit, HTILE | D32F, no HTILE | A (no compression, same results) |
| VRS tier 2 | not replicated (always full rate) or `LARP_*` shading rate | G (fidelity) |
| Mesh/amplification shaders | D3D12 mesh shaders (SM 6.5); meshlet counts `meshcounts.rs` | E |
| Primitive/ordered output ordering | ordered views (`ORDERED_VIEWS` list) | A |
| Ray tracing (inline RayQuery, BVH build) | host acceleration structures from console BVH data (`bvh.rs`), inline ray query lowering | A (BLAS rebuild policy) |
| RT shadows / reflections / GI | title's shaders over host AS | A (wave-wide tile logic 1.5) |
| Indirect draws / `ExecuteIndirect` / counters | D3D12 indirect, guarded (`indirect.rs`) | E/? |
| UAV coherence (glc/slc) | UAV barriers + `globallycoherent` | A (1.4) |
| Async compute queue | host compute queue + fences | E |
| ESRAM-less / unified memory | committed + placed resources, residency manager (`cardmem`) | A (budgeting) |
| Alias memory (placed overlap) | alias pool, zero-on-discard | A (water/shadow bug family) |
| Sampler feedback / streaming | title-side + our stream budget | A |
| DirectStorage + zlib | `dstorage` HLE with host inflate | E |
| HDR10/scRGB output, tonemap | host swapchain; title writes PQ | E/? |
| Upscaling / FG (DLSS SR/RR/FG, FSR, XeSS) | layer-side, not on console | extra |
| Audio, input, saves | HLE modules | out of scope here |

"A" rows each get either an exactness test (M1.5) or a line in `docs/KNOWN_BUGS.md` pointing at the
evidence needed.

---

## 5. Execution order (value / risk)

1. **Topology module + tests** (self-contained, pure) - M3.1. Then wire translators behind
   `LARP_TOPOLOGY` - M3.2a. *Counters in 2.4 that are one-line* ride with it.
2. **Opcode coverage table + reference ALU interpreter** - M1.1/M1.2 (test-only, zero runtime risk).
3. **Module interpreter + generated differential tests** - M1.3.
4. **Wave model refactor behind `LARP_WAVE_GENERAL`** - M1.7 (S1, S2 first because #5793 and the
   16x16 family hinge on it).
5. **`by_hash` allow-lists -> checked preconditions** - M1.6, behind `LARP_TRANSLATE_GENERAL`.
6. **Compile/storage pools from the plan** - M3.2b/c.
7. **Cache-key switch registry + dedup counters** - 2.1.
8. **State cache / barrier merge / descriptor reuse** - 2.2, each its own switch.
9. **Job system** - only if the lock-wait counter says so.
10. **`placement.rs` onto the topology module** - last.

Rollback story: every step above has a kill switch (listed per item) that restores the previous
code path, and every translation-affecting switch is hashed into the translation cache key, so
flipping it never serves a stale shader. The `translate` tool grows `--general` / `--no-general`
flags so two builds of the same container can be diffed offline (instruction counts, forms, LDS) on
the user's machine without launching the title.

## 6. Evidence needed from the user (queued in PERF_TEST_CHECKLIST.md)

See the checklist section "Translation rewrite": topology A/B, wave-general A/B on the 16x16 shadow
tiles, descriptor-clamp log, water outline capture. Each lists the exact steps and what to send back.

---

## 7. Added priorities (from the user, relayed by the coordinator)

Base stays `skuza-oss/vodka`. `larpcity/larp` is a source of ideas; individual small fixes are cherry-picked
only after checking they do not regress vodka's translation or visuals, each logged in `UPSTREAM.md`.
Targets: ray tracing costs far less *because the translation is better*, 30-60 fps stable (target 40 fps
with full RT on an RTX 5070 Ti, 16 GB), low VRAM and RAM, "as good as an official port". No quality
setting is lowered to get there. All of it unmeasured until the bench pair exists; counters first.

### 7.1 Workstream RT: acceleration structures and ray work

Where the cost is (to be confirmed by the `rt_*` bench columns already in `LARP_BENCH_LOG`: `rt_tlas`,
`rt_blas`, `rt_upd`, `rt_us`): host-side recording of BLAS/TLAS builds from the console's BVH data
(`bvh.rs`, `rt.rs`), GPU time of builds, and ray work in the translated shaders.

| id | item | design | switch | counter / test |
| --- | --- | --- | --- | --- |
| RT1 | Refit vs rebuild | A BLAS whose vertices moved but whose topology did not (skinned meshes, foliage) is *refitted* (`PERFORM_UPDATE`, needs `ALLOW_UPDATE` at first build) instead of rebuilt; rebuild every N refits or when a deformation metric (AABB growth ratio from the previous build) passes a bound. Today's policy is read from the title's flags; the plan adds a per-BLAS history (`last_build_frame`, `refits_since_build`, `aabb_volume`). | `LARP_RT_REFIT=0\|1` (default 0 until A/B) | unit tests of the policy as a pure function over a synthetic history; counters `rt_refit`, `rt_rebuild` |
| RT2 | Build scheduling | Spread BLAS builds over frames under a per-frame GPU budget (microseconds, from `rt_us` history); builds not needed by this frame's TLAS instances (not in view, not in any ray's reach by distance class) are deferred. TLAS rebuilt only when an instance transform or the instance set changed (hash of the instance array), else the previous TLAS is reused. | `LARP_RT_SCHED=0\|1` | pure scheduler tests: budget respected, starvation bound (a deferred build waits at most K frames), deterministic order |
| RT3 | Build batching | One `BuildRaytracingAccelerationStructure` list per batch with UAV barriers only between dependent builds (BLAS->TLAS), scratch from one ring, inline scratch addresses (the ported #1692/#1330/#1464 shapes). | existing opt-outs + `LARP_RT_BATCH=0` | barrier count per frame; scratch bytes high-water mark |
| RT4 | Duplicate BLAS | Identical geometry (same vertex/index buffer ranges, same flags) shares one BLAS across instances and across frames, keyed by a content hash of the build inputs, with eviction by LRU on a memory budget. Saves both build time and BLAS VRAM. | `LARP_RT_BLAS_DEDUP=0\|1` | hit/miss counters; test of the key function (equal inputs equal key, one differing vertex differs) |
| RT5 | Compaction | BLAS compaction after first build (`COMPACTION` flag, query compacted size, copy) for static geometry: typically halves BLAS VRAM. Done lazily on idle frames. | `LARP_RT_COMPACT=0\|1` | VRAM delta in bench log; correctness is the D3D12 contract |
| RT6 | Ray work in translated shaders | Inline ray queries: ensure `RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH` for shadow rays, `SKIP_PROCEDURAL`/`FORCE_OPAQUE` where the console flags allow, early-out `TMax` from the shader's own bound, no committed-triangle getters outside a hit branch (known upstream PR shape). Pure translator change, checked by the module-level tests in 1.1. | `LARP_RT_FLAGS=0\|1` (part of the cache key) | emitted-instruction budget test over generated ray-query programs |
| RT7 | Denoise cost | Local-shadow and reflection denoise passes read half-resolution history where the title's own pass already does; the translation must not add copies: audit the copy/barrier count of the RT pass range with the state cache (2.2). | none (audit) | `barriers` and copy counters per pass |

Order: RT3 (mechanical, already partly ported), RT2 policy + tests, RT1 policy + tests, RT4 key + tests,
RT6, RT5, RT7. Rollback: each switch off restores the code path of v0.7.2.

### 7.2 Workstream MEM: low VRAM and RAM through the translation layer

| id | item | design | switch | counter / test |
| --- | --- | --- | --- | --- |
| M1 | Shader and PSO dedup | Dedup translations by `~code` hash and PSOs by (root signature, shader hashes, state hash) so identical programs from different containers share one PSO; free CPU-side DXIL once the PSO is created and the disk cache holds it. | `LARP_PSO_DEDUP=0\|1` | `pso_deduped`, RAM trend |
| M2 | Descriptor pooling | Host descriptor heaps sized from live use with a free-list; staging ring reused across frames; table content-hash reuse (2.2). | on | `descriptor_copies`, heap sizes |
| M3 | Buffer / upload-heap reuse | One ring of upload memory per queue with fence-tracked reuse instead of per-copy allocations; reuse freed slab ranges for uploaded buffer objects (ported #1441 shape); coalesce returned heap ranges (#1607 shape). | existing `LARP_UPLOADED_SLAB_REUSE` | allocation count, upload bytes per frame |
| M4 | Duplicate copies | Skip CPU texture copies after level zero is complete (#1703), filter stale vertex/index copies (#1737), avoid mirror copies of data the title re-sends unchanged (content hash on small buffers). | per item | `copies_skipped` |
| M5 | Aliasing and residency | Placed resources in the alias pool with zero-on-discard (bug family 1.5), residency priorities per pool, evict least-recently-used texture mips first (paging); never evict a resource referenced by a pending list. | existing cardmem switches | `LARP_MEM_LOG`, growth watch |
| M6 | Texture paging | Keep a mip tail resident, stream higher mips on demand within the budget (the title requests; our layer decides what stays), lowering the *resident* set not the title's quality setting. | existing streaming budget | `vram_used_mb` trend |
| M7 | RAM | Release translated shader IR/DXIL after PSO creation; drop duplicate decompressed texture sources after upload; bounded caches with explicit byte caps and eviction logged. | per cache | `ram_private_mb` trend |

### 7.3 Stable frame pacing

Frame-time stability comes from removing *stalls* more than from raising the mean: the existing
`LARP_STALL_TRACE`, `hitch:` breakdown and the `tr_*` counters locate them. Plan items that serve it:
compile off the frame path (section 2.1), builds under a budget (RT2), no allocation on the draw path
(2.2), translators off the title's cores (3.1). The pacing target (30/40/60 by hardware) is the existing
frame clock in `frame.rs`; nothing here changes it.

## 8. Scope change (coordinator, after v0.7.3)
- cpu-perf owns thread pools/topology, `list/thin.rs`, submission, descriptors and pipeline scheduling. rt-perf owns `bvh.rs`, `rt.rs`, rr and shadow. Sections 3 and 7 (RT) of this plan are handed to them; `larp-core/topology.rs` and `rtpolicy.rs` are inputs for them, not mine to wire.
- I keep: shader translator (larp-shader emit, by_hash replaced by general fixes, validation harness), the Series-X parity checklist, upstream merges, and translation-side VRAM/RAM items (shader/PSO dedup).
- Black-block link: vodka #2171 (v0.7.2, NVIDIA) goes away with `LARP_PROMOTE_BINDINGS=0`, now the default. It may share a cause with the RT-shadow tile blocks (#1601 family). Next: find the failing promotion in the pass (bisect by promoted kind: CBV, SRV, table SRV, sampler, table UAV, packed shift) so it can be re-enabled per pass.
