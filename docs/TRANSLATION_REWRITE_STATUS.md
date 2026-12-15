# Translation rewrite: status

Updated as work lands. Plan: `TRANSLATION_REWRITE_PLAN.md`. "Unmeasured" means built and unit-tested, never run in the game.

## Done

- **Upstream v0.7.2 merged** (see `UPSTREAM.md` for the exact commit and what was not re-applied).
- **Plan written** (this folder).
- **M3.1 topology module** `crates/larp-core/src/topology.rs`: parses core/cache records, decides hot/background masks and translator/compile/storage counts. 13 tests over synthetic hosts (Intel 8P+16E, 8P+12E without SMT, Meteor Lake with three classes, 7800X3D, 16C two-CCD, 7950X3D with either chiplet first, 6C/12T, 4C, unknown hosts, overrides, record parsing). On this PC the plan is Hybrid, hot = P-cores with SMT (`0xffff`), background = the 12 E-cores (`0x0fff0000`), 12 translators.
- **M3.2a translators from the plan** (`list/thin.rs`): count and affinity come from the plan; `LARP_TOPOLOGY=0` restores the old sizing; `LARP_THIN_THREADS` and `LARP_THIN_CORES` still win. Unmeasured.
- **Counters**: `tr_threads`, `tr_busy_ms`, `tr_lists` appended to `LARP_BENCH_LOG`.
- **M1.2 (part) reference interpreter** `crates/larp-shader/tests/refexec.rs`: scalar ALU with SCC semantics, branches, EXEC and saveexec, VALU int/f32, compares to lane masks, `v_cndmask`, `readfirstlane` (empty-EXEC rule), 11 tests. Test-only, outside the translator's cache key.

- **RT policies** `larp-core::rtpolicy` (refit vs rebuild, build scheduling under a budget with a starvation bound, BLAS sharing key): pure, 6 tests, **not wired** to `rt.rs` yet (plan 7.1 RT1/RT2/RT4).
- Full workspace: `cargo check --workspace --tests` warning-free, `cargo test --workspace` 1984 passed, 0 failed (on the merge branch at push time).

- **v0.7.3 merged** (15e06c5). **Promoted bindings default OFF**; each kind can be enabled alone (`LARP_PROMOTE_CBVS|SRVS|TABLE_SRVS|TABLE_UAVS|SAMPLERS=1`) to bisect vodka #2171; tests pin it. Bisect steps in the checklist.
- Scope (coordinator): cpu-perf owns thread pools/thin.rs, rt-perf owns RT. I own the translator, validation harness, by_hash, Series-X parity, upstream merges, shader/PSO dedup.

- **M1.6 inventory** `docs/BY_HASH_INVENTORY.md`: 283 hash-keyed entries over 15 tables, each with the class of general fix. `CODE` (82 patches), `WHOLE` (40), `PROFILES` (53), `CHOSEN_SAMPLERS` (40) and `IDLE_LDS_READS` (32) are the bulk; the wave32/64 hazards are `HALF_WAVE_LDS`, `BATCHED_LANE_READS`, `OWN_BARRIERS`.

- **Shader dedup survey**: `pipeline.rs::shared_shader` already dedups containers by full blake3 and counts `KEPT` (count, bytes); so shader dedup is not a gap. Pipelines carry a `key` (`pipeline/make.rs`); whether equal keys share one host PSO is pipeline scheduling, now cpu-perf's: hand over, not mine.

- **M1 fuzz (IR level)** `larp-shader/tests/ir_fuzz.rs`: 2000 random scalar programs with if/else diamonds, wave32+64, built to SSA; checks single definition, defined reads, phi arity, pred/succ agreement. Passes. No DXIL module interpreter exists (would be needed to compare emitted code with `refexec`); that is the large remaining piece of M1.3. Next cheap step: an SSA evaluator over IR for the scalar subset, compared with `refexec::Wave` on the same random programs (checks `ir::build` + later passes preserve semantics).

- **vodka #2067** (`structure.rs` `Bools::mk` index 0xEFFFFFFF): chain links outside the table now set `overflow` (translation fails, caller falls back) instead of panicking; test `chain_tests`. Root cause (a corrupted link after allocation failures) not reproduced; the guard is defensive.
- **#2379** (prepare-shaders cache mismatch): `prepare.rs` already calls `settings::prepare_screen_effects` (v0.7.2), so screen-effect settings enter the key; no other mismatch found statically. Needs a game run to confirm (compare cache dir and `prepare_mode` logs).
- #2404/#2396/#2429/#2370 are in the black-block family: bisect per kind (checklist).

- **Translation-validity harness** `larp-shader/src/emit/validity_tests.rs`: 120 random console compute programs (VALU, compares, selects, `s_and_saveexec` regions) x wave32/wave64 hosts through the whole translator: no panic, byte-identical on a second run, passes `dxil.dll` validation when found (`LARP_DXIL` or Windows SDK). `VALIDITY_WHY=1` prints refusals. By_hash per-hash inventory done (286 rows).

- **Scalar SSA evaluator** (`tests/refexec.rs`, `ssa::evaluate`): walks the IR, runs each instruction through the reference `Wave::step` with the values the IR says it reads, follows phis and branches; 1500 random scalar programs x wave32/64 agree with a straight run of the machine words on s0..s7 and SCC. Covers `ir::build` SSA construction only (not the emitted DXIL).

- **Golden emission** (`validity_tests::golden`): first-lane read with all lanes on = one `waveReadLaneFirst`, no ballot; behind a partial EXEC = ballot + lane index, on wave32 and wave64 hosts. Quad swizzle (DPP) and derivative goldens are NOT written: my hand-made DPP words did not decode to what I meant (one gave `barrier`+`waveGetLaneIndex` on wave32 only); needs correct DPP/`v_readlane` encoders first.

## Next (resume here)
1. Shader validation harness: module interpreter for differential tests (M1.3), then wave-pair differential (M1.4).
2. by_hash inventory to general fixes (M1.6), each behind a switch.
3. Series-X parity checklist (plan section 4).
4. origin/main `larp-hle` build break (fov.rs `menu_slider_column`) is the coordinator's.

## In progress

- Differential comparison of the interpreter against the emitted module (M1.3) needs a module interpreter: not started.

## Not started

Wiring `rtpolicy` into `rt.rs` behind `LARP_RT_REFIT` / `LARP_RT_SCHED` / `LARP_RT_BLAS_DEDUP`; the list of v0.7.2-era ports still to hand-check is in `UPSTREAM.md`.


M1.1 coverage table over all opcode names, M1.4 wave-pair differential, M1.6 by_hash allow-lists to checked preconditions, M1.7 `WaveModel`, section 2 efficiency items, M3.3 job system, M3.2b-d compile/storage/placement wiring.

## Blocked on in-game evidence

See `PERF_TEST_CHECKLIST.md`, section "Translation rewrite": topology A/B (`LARP_TOPOLOGY=0`), the 16x16 shadow-block screenshots, the water outline capture.
