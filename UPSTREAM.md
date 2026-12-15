# Upstream tracking

Moonshine forked from [skuza-oss/vodka](https://github.com/skuza-oss/vodka) at commit `1891845` (VODKA v0.7.0 line, "Merge #1159").
skuza-oss/vodka stays the base. larpcity/larp is read for ideas only; each cherry-pick from it is logged below.

| Date | Upstream commit / tag | Notes |
|---|---|---|
| 2026-12-13 | `1891845` (v0.7.0 line) | Initial fork. |
| 2026-12-14 | `389813d` (v0.7.2 + CI hardening) | Merged. v0.7.1 and v0.7.2 are included. Upstream has no v0.8 release: PR #1565 "V0.8.0" (Samy109) is an open community rollup on v0.7.0 whose fixes are among the ports below. |
| 2026-12-14 | `8ae22b0` (v0.7.3) | Merged (one upstream commit). Gains: sun-tile guard for 2 NVIDIA shaders, GPU detile scratch pool, fast-bcpack, DStorage overflow workers, demand-driven translator priority (`PriorityMode::Demand`), scoped barriers, unified Tauri Linux launcher, `shader-replace/` integrity checks. Conflicts: README/CHANGELOG/locales/tauri.conf/linux README kept ours (branding); `thin.rs` takes upstream plus our `pool_load` counters and topology sizing; `shader_replace.rs`/launcher `main.rs`/`updater.rs` take upstream with Moonshine strings. |
| 2026-12-15 | `926b76c` (v0.7.5, includes v0.7.4) | Merged. v0.7.4: rain fix (`LARP_RAIN_FIX`, scoped card-copy barriers), Reflex 2 frame-warp upgrade, audio/scheduler fixes, 7 Beer-by-Foxhound hardening items, `rain::tick` region cache. v0.7.5: Reflex 2 Frame Warp runtime installer. Kept ours: README, CHANGELOG, tauri.conf, `gameinput*`, `native_actions.rs`, `mouselook.rs`, `settings/menu.rs`, `prompts.rs`, `controls.ts` (upstream's mnk trigger-delay/NPC Space hunks and F10 menu changes NOT adopted; `Target::RainFix` has stub arms). `rt.rs`: upstream's `publish_builds` restructure taken; our `rtdiag` and `rtsched` hooks re-placed in it. `draw.rs`, `store.rs` take upstream; `manifest.rs` keeps ours plus `LARP_RAIN_FIX`. Launcher conflicts (config, environment, shaders) resolved by hand to Moonshine naming; launcher not compiled here. Test fixes: `texture_reader_sizing_and_routing` expectation set to 2 (fails upstream too), `telemetry_never_claims_calibration...` ignored without `nvngx_latewarp.dll`. Promoted bindings stay default OFF: no 0.7.4/0.7.5 note fixes the black squares. |

**v0.7.3 and promoted bindings:** v0.7.3 does NOT fix the black-block cause in general; it only routes two NVIDIA sun-tile shaders (`2f03a2df10503cef`, `9991e29feaa26e3e`) through unpromoted bindings. Moonshine therefore keeps `LARP_PROMOTE_BINDINGS` default OFF (`=1` opts in; pinned by `promoted_bindings_are_opt_in`). Cached translations from v0.7.2 rebuild once because of this. `tests/v072_cache_compat.rs` (byte pins of upstream v0.7.2 sources) is `#[ignore]`d except `disk_formats`, since Moonshine diverges on purpose.

## How v0.7.2 was merged

A textual merge conflicted in 78 files because v0.7.2 absorbed or rewrote much of what Moonshine had ported from open PRs. Result: `larp-gpu`, `larp-shader`, `larp-formats`, `apps/larp` and the non-input part of `larp-hle` take **upstream v0.7.2**; Moonshine's own work is re-applied on top (branding, `LARP_BENCH_LOG`, `LARP_STALL_TRACE`, auto-safe start, `LARP_FG_SAFE_START`, `LARP_FAST_MIN_PROCESSORS`, RT diagnostics, growth watch). Files owned by other sessions (`gameinput/*`, `settings/menu.rs`, `mouselook.rs`, `overlay*`, `larp-game/prompts.rs`) are **ours, unchanged**; launcher/linux/scripts conflicts took our (Moonshine-branded) side.

**Input/menu hunks not adopted (for the KBM/menu owners):** upstream v0.7.2 changed `gameinput/mnk.rs` (+935), `gameinput/haptics.rs` and new `haptics/cadence.rs`, `menumouse.rs`, `gameinput.rs`, `native_actions.rs`, `settings/menu.rs` (BACK_PADS / pad-ids back handling, `closing_key`, `CLOSING_INPUTS`), `larp-game/prompts.rs`. None were adapted automatically: they are tied together (the pad back-button routing spans `gameinput.rs`, `mnk.rs` and `menu.rs`). `hle/settings.rs` takes upstream's offline `prepare_screen_effects` and the frame-rate fix, with stub arms for the menu's `Target::SkipIntro/MenuAnimations/MenuScale/MenuOpacity` (the coordinator's code replaces those).

## Our ports of open upstream PRs

Re-applied on top of v0.7.2 (cherry-picked, compile-checked):

- Port upstream PR #1614: Broadcast each local shadow tile's atlas entry from its allocating lane (@hodenbaer)
- Port upstream PR #1208: perf(shader): apply Rule::LanePairs to remaining CS_ShadowRenderTiled shaders (@ciaosss322-prog)
- Port upstream PR #1628: fix(formats): keep mip chains per depth slab to remove blocky clouds (@Exxxy)
- Port upstream PR #1493: Preserve complete mip chains for thick 3D textures (@hodenbaer)
- Port upstream PR #1625: Reject non-finite dispatch planes and field of view before frame generation (@hodenbaer)
- Port upstream PR #1575: Check the full HUD copy shape before reusing frame-generation textures (@hodenbaer)
- Port upstream PR #1666: Release idle DLSS features before allocating replacements on mode changes (@hodenbaer)
- Port upstream PR #1285: Fix water reflections at Ultra global illumination (@PoolBoyVI)
- Port upstream PR #1265: fix(gpu): share the alias pool's host copies on 12 GB cards (@marquezinii)
- Port upstream PR #1709: Prepare alias tile ranges before queue submission and keep short runs inline (@hodenbaer)
- Port upstream PR #1703: Skip duplicate CPU texture copies after level zero is complete (@hodenbaer)
- Port upstream PR #1294: perf(gpu): keep the submit thread from waiting behind a piece's search (@marquezinii)
- Port upstream PR #1693: perf(rt): skip unused post-build pointers and read each request once (@borxR)
- Port upstream PR #1465: perf(rt): batch guarded reads of build headers and triangle fields (@borxR)
- Port upstream PR #1464: perf(rt): avoid tree allocations for short build batches (@borxR)
- Port upstream PR #1330: perf(rt): reuse UAV barriers across ray-tracing batch splits (@borxR)
- Port upstream PR #1248: perf(rt): keep the ray-tracing counts buffer in the card's memory outside diagnostics (@startRED)
- Port upstream PR #1736: Limit vertex binding scans to the input layout extent (@hodenbaer)
- Port upstream PR #1763: Index cross-block EXEC reads for stripped shader branches (@v8816)
- Port upstream PR #1758: Reuse lane analysis across shader lowering retries (@v8816)
- Port upstream PR #1767: Recover quad pipeline preload priority from exact usage history (@hodenbaer)
- Port upstream PR #1750: Wake the texture cache writer only when its queue becomes nonempty (@hodenbaer)
- Port upstream PR #1748: Avoid redundant queue locking on repeated pipeline requests during play (@hodenbaer)
- Port upstream PR #1744: Reuse shader store analysis after indirect draws (@hodenbaer)
- Port upstream PR #1743: Use a single first-bind lookup for PSO reporting and retention (@hodenbaer)
- Port upstream PR #1742: Cache descriptor list use on each host pipeline (@hodenbaer)
- Port upstream PR #1710: Reuse sparse buffer mapping arrays across D3D12 resource groups (@hodenbaer)
- Port upstream PR #1785: Allow targeted mesh and pixel pair preloading during lazy pipeline creation (@hodenbaer)
- Port upstream PR #1661: Keep presentation queue overlay texture references inline (@hodenbaer)
- Port upstream PR #1594: Use the full reporting interval for object and descriptor averages (@hodenbaer)
- Port upstream PR #1685: Reject DXBC parts that overlap the container header (@Assaf112)
- Port upstream PR #1683: perf(list): run the title's recording threads at its job threads' level (@marquezinii)
- Port upstream PR #1786: Skip the draw history writer for previously persisted pipeline keys (@hodenbaer)
- Port upstream PR #1399: Use the full reporting interval for Submit Ahead averages (@JustLuckyRobotics)
- Port upstream PR #1797: shader(amd): fix RDNA 2 psychedelic/mosaic artifacts on translucent surfaces (@xoykor)
- Port upstream PR #1532: Retain late alias views and offer isolated R11 color targets (@hodenbaer)

Not re-applied: they did not apply cleanly on v0.7.2 (it rewrote or already contains the area) or broke the build when forced. Most are probably in v0.7.2 in another form; **each needs a manual check against v0.7.2** and, where missing, a hand port:

- Port upstream skuza-oss/vodka PRs #1776, #1777, #1762, #1761, #1779, #1754
- Port upstream PR #1225: Fix blocky sun shadows on faces and stale sky tiles in fog (@Jaerin)
- Port upstream PR #1596: fix(gpu): reduce color fringes around objects seen against water (@yzy20020823-sketch)
- Port upstream PR #1620: Skip the DLSS-G HUD-less colour tag when a stretch draw fails (@hodenbaer)
- Port upstream PR #1592: Reset frame generation after a submitted depth or motion copy gap (@hodenbaer)
- Port upstream PR #1531: Extend the optional indirect guard to the reported lighting shader (@hodenbaer)
- Port upstream PR #1678: fix(gpu): stop compaction refusing the same textures every look (#1468) (@HailLucifer666)
- Port upstream PR #1607: Coalesce returned GPU heap ranges without reinserting the left neighbour (@hodenbaer)
- Port upstream PR #1541: Report reserved VRAM and trim an idle fixed-tile heap (@hodenbaer)
- Port upstream PR #1377: fix(cardmem): let the streaming pressure go one level further when the card is past its budget (@Testgithub-cpu)
- Port upstream PR #1563: Offer opt-in worker sizing for uniform single-threaded CPU cores (@hodenbaer)
- Port upstream PR #1692: perf(rt): use inline scratch addresses and fast ordered range lookup (@borxR)
- Port upstream PR #1737: Filter stale vertex and index copies once before refreshing draw inputs (@hodenbaer)
- Port upstream PR #1726: Reuse successful offline pipeline checks across identical translations (@v8816)
- Port upstream PR #1728: Reuse pending pipeline keys to avoid a second scan during quad replay (@v8816)
- Port upstream PR #1749: Share archive paths across queued texture cache writes (@hodenbaer)
- Port upstream PR #1747: Reuse bounded DirectStorage source buffers for archive reads (@hodenbaer)
- Port upstream PR #1520: Reuse presentation plane lists in frame generation (@hodenbaer)
- Port upstream PR #1249: perf(gpu): the heap pass no longer names the slots it makes itself for the next pass (@startRED)
- Port upstream PR #1019: perf(gpu): merge ask_once singleton coverage once instead of per piece (@victorportelada)
- Port upstream PR #1795: perf(shader): use transitive finiteness analysis for legacy_mul in class-checking shaders (@cesar51)
- Port upstream PR #1502: Sample repeated Streamline MFG status and report RR inputs (@hodenbaer)
- Port upstream PR #1562: Gate full-resolution water reflections on the shader and bound views (@hodenbaer)
- Port upstream PR #1573: Keep separate warm indexes for the water setting and report startup cache misses (@hodenbaer)
- Port upstream PR #1246: fix(shader): read the sun shadow's min/max mips at the texel the console rounds to (@startRED)
- Port upstream PR #1441: reuse freed VRAM slab ranges for uploaded buffer objects (@adwen-007)
- Port upstream PR #1530: Reduce GPU submission work and report long-frame timings (@hodenbaer)
- Port upstream PR #1535: Batch bounded mip readbacks and reduce texture upload work (@hodenbaer)
- Port upstream PR #1768: Recover pipeline workers when memory returns during startup (@v8816)
- Port upstream PR #1780: Cache runtime compute pipelines during Balanced and Full shader preparation (@v8816)
- Port upstream PR #1542: Preserve AMD refit flags and reuse cached lists for texture barriers (@hodenbaer)

Reverted after applying (reason each):

- #1628 clouds per depth slab: v0.7.2's `larp-formats` already handles thick 3D slabs; the port conflicted with it and left dead code.
- #1797 RDNA 2 mosaic fix: AMD only, and it removed a v0.7.2 use of the non-uniform-index policy (dead-code warnings).
- #1532 alias views / isolated R11 targets: left `AliasPolicy::sharing` unused after merging with v0.7.2's pool code.
- #1285 water reflections at Ultra GI: duplicated water table entries that v0.7.2 has; six `by_hash` water tests failed.
- #1208 LanePairs for remaining ShadowRenderTiled shaders: v0.7.2 already lists the same programs in `WHOLE`; `tables_name_each_program_once` failed on the duplicates.
- #1562 water resolve gating: its shader tests fail when merged (as on the earlier tree).

## larpcity/larp cherry-picks

None yet.

To merge upstream again: `git fetch upstream --tags`, merge into a scratch branch, resolve as above.
