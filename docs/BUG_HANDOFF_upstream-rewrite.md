# Hand-off to upstream-rewrite (translation layer)

Full context in `docs/KNOWN_BUGS.md`. Links are `larpcity/larp` unless marked `vodka` (`skuza-oss/vodka`). Tracker was mass-closed on 2026-12-13, so "closed" is not "fixed".

- #4979 (PR #5255) dark squares in sunlight: `CS_ShadowTileClassify` atlas test rejects tiles on 32-lane hosts. Hypothesis: mip/atlas compare translated wrong.
- #1506 #391 #1539 #1395 #4216, vodka #2122: blocky 16x16 sun-shadow tiles/flicker; gone when the PSO cache is bypassed (#1554). Hypothesis: stale cached translation or replace-shader mismatch on wave32.
- #2806: blocky local-light shadows at `rt_local_shadows` medium+. Hypothesis: constant-cost mask precision.
- #6708 #6726 (#4653) #2935: RT reflection smear and scene blur on camera move, reproduces with upscaler and FG off. Hypothesis: reflection history not invalidated on motion.
- #5320 (fixed by #6271 alias-pool zeroing), #925, #2128, #1816: water tile grid/fringes. Our tree reverted the water-reflection gate port (`727079f`); check the zero-on-discard fix.
- #2085: phone black, view slots past 606,782 clamped to null. Hypothesis: descriptor slot clamp; check descriptor/* limits and the ended-view sweep (#2640).
- #5793: RTX 50 block corruption from wave64 `readfirstlane` with empty EXEC. Hypothesis: Blackwell wave-size assumption.
- #2989: `0x80000003` +0x8f67e7, title frame batch-context pool empty. Hypothesis: a submit path keeps all 3 contexts under backpressure.
- #2898 #2695 #3871: deterministic Prestream crashes at fixed missions (`+0x3de5cea`, tile heap 2247/2600 MB). Hypothesis: tile heap near limit; dstorage zlib error in #3871.
- #4350: CS thread-group products wrap u32 and clear the tag-13 gate. Use checked multiply.
- #6654: shader cache writer drops translations when its queue is full, so warm starts re-translate. Hypothesis: unbounded-send or block instead of drop.
- #6597 (PR #5506): `LARP_HOST_FLOAT` numeric values above 7 are masked with `& 0b111` in `crates/larp-shader/src/emit/lower.rs` (`host_float_bits`); invalid values should resolve to 0 with a warning. Our tree already defaults unset to 0.
- #6524: explicit cross-queue writes on held shadow copies unordered (barriers).
- #6750 #6751 #6752 #6744 #6707 #6671 #4184: shader-translation perf/correctness PRs: guard committed-triangle getters behind a hit branch; DXIL size; ITE cache; fma16 double rounding.
- #2443 #915: keep every mesh-stage pipeline resident (~25k) removed all in-play waits in a 32 GB test.
- vodka #1741 #1142 #1739: pipelines compile slowly or stall at the last 3; BSOD 0xBE while the second 40k batch compiles.
- vodka #977: stretched geometry and see-through terrain on 0.6.x (0.5.5 clean).

## PRIORITY (found in the second pass): black squares on NVIDIA since v0.7.2
vodka #2171 #2148 #2145 #2142 #2135 #2122 #2173 #2167 #2166 #2177 #2021 #2093: black rectangular blocks over the whole picture on RTX 40-series, DLSS + FG, any DLSS mode. #2171 shows `LARP_PROMOTE_BINDINGS=0` removes them (logs attached there). Our tree contains the promoted-bindings commit `60e4ffd` and defaults it ON (`lower.rs` `promote_bindings_enabled`). Suggest: A/B in game, then default off or per-pass off. The variable is in the shader cache key list (`larp-shader/src/lib.rs:171`).
Also vodka #2067: panic at `structure.rs:311` (`Bools::mk`, `self.nodes[cur]`, index 0xEFFFFFFF) after `0x8007000E` pipeline refusals while ~90k pipelines compile.
