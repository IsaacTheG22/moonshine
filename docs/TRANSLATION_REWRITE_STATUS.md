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

## In progress

- Differential comparison of the interpreter against the emitted module (M1.3) needs a module interpreter: not started.

## Not started

Wiring `rtpolicy` into `rt.rs` behind `LARP_RT_REFIT` / `LARP_RT_SCHED` / `LARP_RT_BLAS_DEDUP`; the list of v0.7.2-era ports still to hand-check is in `UPSTREAM.md`.


M1.1 coverage table over all opcode names, M1.4 wave-pair differential, M1.6 by_hash allow-lists to checked preconditions, M1.7 `WaveModel`, section 2 efficiency items, M3.3 job system, M3.2b-d compile/storage/placement wiring.

## Blocked on in-game evidence

See `PERF_TEST_CHECKLIST.md`, section "Translation rewrite": topology A/B (`LARP_TOPOLOGY=0`), the 16x16 shadow-block screenshots, the water outline capture.
