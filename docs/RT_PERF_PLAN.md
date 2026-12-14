# Ray-tracing performance plan

Owner: the RT session (`crates/larp-gpu/src/{bvh,rt,rtdiag,rtsched,rr,shadow}*`, `crates/larp-shader/src/bvh.rs`).
Everything below is **unmeasured**: no in-game runs were available. Each change is behind an off-by-default
`LARP_RT_*` switch until the A/B in `PERF_TEST_CHECKLIST.md` passes.

## 1. How the title reaches us

`xboxbvhbuilder.dll` is never asked to build. `bvh.rs` hooks the title's imports of it: the prebuild call is
answered with the host device's sizes (`rt::prebuild`), `BuildRaytracingAccelerationStructureBatched2X`
becomes `rt::built`, rehydrate becomes `rt::rehydrated`, copy becomes `rt::copied`; only the constructor,
destructor and `Set64BitMortonCodes` of the DLL run. The title's structure memory is the layer's card buffers.
Consequence: **the title owns cadence.** It decides what to build, refit or copy each frame; the layer sees
`built(list, count, descs)` calls and records them on the title's list. So the layer can (a) make each call
cheaper, (b) drop calls whose result is already on the card, (c) never change what the title thinks it asked.

Per call (`rt::built` -> `record_jobs`): one size query per job (`size_job`), placement, optional decode
passes (packed indices, quantised positions), a 64-byte-per-instance conversion dispatch for each TLAS,
position copies for the shadow/RR passes (`write_copies`), then `BuildRaytracingAccelerationStructure` per
job with UAV barriers between builds (`between_builds`).

## 2. Where RT time goes (cost model, RTX 5070 Ti, 16 GB)

Order-of-magnitude reasoning, not measurements. Replace with the `rt_*` columns once run.

| Stage | Scales with | Why it matters | Existing | Lever |
| --- | --- | --- | --- | --- |
| TLAS build | instance count N (O(N log N) on the GPU, ~linear in practice) | Rebuilt or refitted every frame by the title even when nothing moved | TLAS promoted to PREFER_FAST_TRACE (`fast_trace_flags`) | skip identical builds (`LARP_RT_TLAS_SKIP`), cadence by churn |
| BLAS build/refit | triangles of rebuilt/updated geometry (skinned, vegetation, streamed) | The part that scales with animation, not camera | compaction, in-place refit, slab leases | repeat-build evidence (`rt_blas_repeat`), then reuse |
| Instance conversion dispatch | N | small, but one dispatch + barrier per TLAS call | `InstanceBatch` shares pipeline | fold into skip (no TLAS, no dispatch) |
| Decode passes | indices/vertices of newly seen geometry | one-off per BLAS | `LastDecode` dedups adjacent identical source | none needed |
| Ray-gen (shadows, reflections, GI) | render pixels x rays x traversal cost | Dominant on GPU; the translated shaders run the title's own dispatch | `shadow.rs` copies for positions | SER/binning (needs shader work), flags |
| Denoise / RR | render resolution | fixed per frame | RR present | not changed |
| CPU recording | jobs/frame | `rt_us` column; one lock round trip per job | batching of barriers | skip also removes these |

Reasoning for ranking: on Ada/Blackwell a static-camera frame still pays TLAS build + its conversion
dispatch + barriers; the title issues them unconditionally. Where the scene is largely static (parked, menus,
idle cutscenes, distant sky-only TLAS passes) the skip is the cheapest possible win with no quality change.
Moving objects defeat it frame to frame, which is why the counters (changed share) come first.

## 3. Ranked rewrites

1. **TLAS skip when nothing changed** (implemented, `LARP_RT_TLAS_SKIP=1`, `LARP_RT_TLAS_SKIP_MAX=n`, default 30).
   A title top-level build is not recorded when its 64-byte instance descriptions (read as the title wrote
   them: what a build reads) are byte-identical to the standing structure's build, no referenced bottom level
   was written, replaced or dropped since (per-address epochs bumped in `Recordings::put` and `gone`), and the
   standing generation is still the one that build made. Never skipped when the title asks for a compacted size
   in the same call; forced real build every `n` skips. Tests: `rtsched::tests`.
2. **Churn and repeat counters** (always on, cheap): `rt_inst`, `rt_inst_changed`, `rt_tlas_asked`,
   `rt_tlas_skipped`, `rt_blas_repeat` in `LARP_BENCH_LOG`. They decide 3 and 4.
3. **Refit/rebuild cadence by churn** (policy `rtsched::refit_budget`, tested, not wired): the title's cadence
   is kept until `rt_inst_changed / rt_inst` shows where refits degrade the tree. Wiring needs `placed()` to
   size for a full build when an update is promoted (otherwise `C_LARGER` discards the structure).
4. **BLAS reuse by geometry hash**: needs a vertex-data hash; the CPU cannot read GPU-written skinned
   vertices, so the hash must be a GPU pass whose result gates the build with indirect dispatch (D3D12 has no
   predicated builds: the gate would be on the title's list). Blocked on 2's `rt_blas_repeat` showing the title
   really rebuilds identical geometry.
5. **Scratch/result pooling**: `Lease`/`Slab` already pool oversized and rehydrated results; the title's
   scratch is the title's own memory. Remaining pooled item is the decode buffer (`buffer(decoded, ...)`
   allocated per call): a ring would remove an allocation per call. Small VRAM win, not attempted.
6. **Async compute BLAS/TLAS**: D3D12 allows builds on a compute queue, but the builds are recorded inside
   the title's direct list at the title's position with UAV ordering against its own shaders; moving them needs
   the dependency graph the layer does not have for title-written inputs. Not attempted; evidence first.
7. **Ray gen coherence (SER, binning)**: NVAPI SER (`NvHitObject`) requires the translated DXR shaders to be
   emitted with hit objects; the translator (`larp-shader/src/emit`) emits ray queries inline. Belongs with the
   translation rewrite; recorded in `TRANSLATION_REWRITE_PLAN.md` as a candidate, not done here.
8. **Traversal flags**: shadow rays that only need occlusion should use `RAY_FLAG_ACCEPT_FIRST_HIT_AND_END_SEARCH`
   and `SKIP_CLOSEST_HIT`; the title's shaders already choose them. Not forced by the layer: would change
   results for any shader that reads the hit.

## 4. Visual-correctness items (not fixed here)

- 16x16 local-shadow blocks (#1601 family, vodka #2122): `docs/KNOWN_BUGS.md` and the checklist say the block
  grid is a screen tile grid in render pixels, not RT geometry. Nothing in the build path changes with it; the
  next evidence is the screenshot trio in the checklist ("Queued", item 1) and `LARP_DEBUG_RT_SHADOW=1`.
- v0.7.2 black rectangles (vodka #2171): `LARP_PROMOTE_BINDINGS=0` fixes it; owned by upstream-rewrite
  (translation), A/B already queued in the checklist. Not touched here.
- Reflection smearing/night blur: history reset is a denoise/RR concern; no code change without a capture.

## 5. How to judge

Run the A/B in `PERF_TEST_CHECKLIST.md` ("RT scheduler"). Evidence order: counters first (`rt_tlas_skipped /
rt_tlas_asked`, changed share), then `p99_ms` and `rt_us`, then screenshots for identical shadows.

## 6. Status (resume here)

Done, wired, off by default (unmeasured): TLAS skip (`LARP_RT_TLAS_SKIP`), build-scratch pool (`LARP_RT_SCRATCH_POOL=1`; `rtpool.rs`, returns a buffer only via `host::retire` after the list reset; covers the layer's own scratch of rehydrate calls only, since decoded/instance buffers end in a shader-resource state and the title's scratch is the title's), counters (`rt_inst`, `rt_inst_changed`, `rt_tlas_asked`, `rt_tlas_skipped`, `rt_blas_repeat`).

Done as tested pure functions, NOT wired (no switch exists yet), in `rtpolicy.rs`: `rebuild_due` (cadence by churn; wiring needs full-size placement for a promoted update, `placed`/`C_LARGER`), `cull` + `probe_of` (instance culling by pass reach; wiring needs the pass range from the title's dispatch and a per-BLAS radius, neither known to the layer), `ray_flags` (flag table; the layer does not emit the title's ray flags: it needs the translator, `larp-shader/src/emit`, and a per-pass classification).

BLAS cache keyed by CPU hash: not done. Vertex and index contents are CPU-visible only for static geometry the title wrote; skinned data is GPU-written. `rt_blas_repeat` (same layout rebuilt in full) is the evidence counter; a content hash is only worth writing if it is large.

Next: baseline counters decide. If `rt_blas_repeat` is high, write the content hash for CPU-visible sources and count the rest. Otherwise wire cadence, then culling, once their inputs exist.

## 7. Third-pass reports routed here (no code change; evidence needed)

- #2435 (openNR GPU hang 0x887A0006 on RTX 4090, NR off by default): NR path is `dlss/nr*`, not RT builds. Needs the log around the hang and whether `LARP_RT=off` still hangs; check NR scratch/barriers then.
- #2383 (blocky reflections, smearing): same family as section 4; needs a screenshot with `LARP_RT_TLAS_SKIP` unset and `LARP_PROMOTE_BINDINGS` A/B.
- #2363 (recurring DLSS FG / RR warnings): the report's log lines are needed to say if it is noise. RR warns only after consecutive NGX refusals (`rr.rs:440`) and per-frame `dlss.rs` upscaler-validate lines are opt-in (`LARP_UPSCALER_VALIDATE`); FG warnings are mostly said-once. Ask for the exact text.
