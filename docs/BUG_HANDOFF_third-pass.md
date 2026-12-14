# Handoff: newest vodka issues (#2359 to #2437, v0.7.3), by owner

Source rows: `docs/KNOWN_BUGS.md`, section "Third pass". All static analysis; nothing was run in game. NVIDIA, Windows only.
Upstream issue numbers are skuza-oss/vodka.

## Visual stability and performance (stability-perf)
- **v0.7.3 slower than v0.7.2/v0.7.1**: #2380 (FPS regressed since v0.7.2), #2381 (frame time on a fixed cell, RTX 4080 SUPER 1440p, FG off), #2405 (stutter and plastic textures, RTX 4050 Laptop 6 GB), #2406 (every version after v0.6.3 worse), #2421 (stutters 0.7.1 to 0.7.3), #2371 (Vice City stutter, 5070 Ti). Diff v0.7.2..v0.7.3 for streaming/pool/mips hot paths first; our tree contains that merge.
- **VRAM creep and stalls**: #2359 (6 GB creep persists), #2378 (170-340 ms `gpu_wait_ms` stalls and +408 MB geometry at the gas station). The `health:` log line (every 5 min, `growth.rs`) dates the creep in a long session.
- **#2403** wants the CPU worker RAM limit switchable off: a design decision (the limit protects the commit limit).
- **Crashes without logs**: #2399, #2431, #2361, #2366, #2393, #2390, #2389, #2395. The launcher "Prepare report" button zips the logs; ask reporters to attach it.

## CPU performance (cpu-perf)
- **#2420**: CPU-side regression on older 4C/8T hardware in v0.7.3 (reporter gives observations and patches). Check the sub-render worker default (`apps/larp/src/subrender.rs`, `default_workers`) and translator thread priority (#2091).

## Ray tracing / NR (rt-perf)
- **#2435**: GPU hang 0x887A0006 (nvlddmkm 153) with openNR on RTX 4090 in cinematic/underwater passes. Neural rendering is off by default. Look at NR scratch/VRAM use and barriers in the NR path.
- #2383 blocky reflections and temporal smearing on reflective surfaces; #2363 recurring DLSS FG / Ray Reconstruction warnings (check whether it is log noise).

## Translation / shaders (upstream-rewrite)
- **Same family as the black blocks** (see Second pass): #2404 black squares instead of shadows, #2396 flickering textures back, #2429 tree LOD flicker, #2370 wrong lighting in interiors. A/B with `LARP_PROMOTE_BINDINGS` (default OFF in our tree since `dfd08a5`) and report which of them go away.
- **#2379**: launcher "Prepare shaders" took 8 minutes and the game then translated everything again. Check that the launcher's prepare mode and the in-game run use the same cache key (cache dir, console profile, promoted sidecars, `prepare_mode`).

## Input (native-kbm)
- #2382 controller and button compatibility failure (no details); #2394 customizable controller hotkeys (feature request). Nothing else new.

## Menu (menu-ui)
- #2411 overlay menu visual bug (RTX 3060 laptop, v0.7.2): superseded by the bespoke menu, re-check there.
- #2362 ultrawide 3440x1440: the map is stretched (UI scaling item).
- #2360 NR on F6 and #2376 speed-adaptive streaming are feature requests, not planned.
- The menu frame-rate hook exists: `frame::set_menu_fps(Option<u32>)` and `frame::set_menu_open(bool)`; nothing calls it yet.

## Not actionable
#2401, #2400, #2419, #2417, #2367, #2398, #2391, #2368 (antivirus flag), #2397 (folder layout).
