# Known bugs catalogue (survey of 2026-12-14)

Read-only survey of public issue trackers, written for Moonshine (NVIDIA RTX only, Intel and AMD CPUs).
Reporters are credited by issue number only. Upstream code and ideas named here are GPL-3.0: credit
the project (and the PR author in the commit trailer) when porting.

## Read this first

**Priority (coordinator, from the user):** `skuza-oss/vodka` is our base and its issues come first; `larpcity/larp`
and Kestrel are references for which bugs exist on that line and which fixes might be portable, not sources to
merge wholesale. Vodka's most-reported NVIDIA bugs: device removed / BSOD (#1739, #715, #165, #333, #941, #56),
slow texture streaming while driving (#1896), pipeline compile stalls (#1741, #1142), blocky shadows after 0.7.2
(#2122), night black artifacts (#1723), keybinds/controls (#278, #1356, #1676), ultrawide (#1663, #1696, #508).

- **`larpcity/larp` mass-closed its tracker on 2026-12-13** ("issue tracker reset for v1.4"). Of 3,485
  issues, 118 are open; thousands of older ones were closed *without* a fix. "Closed" below therefore
  means *not known fixed*. Reporters were told to re-file in the v1.4 umbrellas: #6615 crashes, #6616
  perf/stutter, #6617 graphics, #6618 input, #6619 audio, #6620 setup/launcher, #6621 Linux, #6622 AMD,
  #6623 Arc, #6624 features. Those umbrellas are the live v1.4 bug queue.
- `skuza-oss/vodka` (our base v0.7.0) has **1,022 open of 1,283** issues (not ~400); 848 are `bug`.
  It is the stale line: replies stop at v0.7.2 and many ask for logs. Its crash/BSOD reports overlap the
  larp ones (same exit codes, same signatures).
- `JonathanMXO/vespera` (Kestrel; fork of larp v1.2.4) has issues enabled but **0 issues**.
  `build-CNF-larp/larp` has **0 issues**. `egaliTechnology/larp-vr` has 7 (5 feature requests, 1 bug).
  `larpcity/larpcity-neo` (C++ edition) has 57 (47 open), unlabelled, mostly build/feature chatter.
- Third-party `gh search issues` hits for "larpcity" / "vodka xbox" are almost all inside the repos above.
- Latest upstream builds: v1.3.1 (2026-12-11, stable), v1.4-rc.1 (2026-12-14, test). The v1.4-rc.1 build is
  `5bbbfdb`; the NVIDIA reports in the open list are against it.

## Counts per area (keyword buckets on titles; indicative, not exact)

First match wins in the order listed. "NV" = labelled windows-nvidia (larp) / any vodka issue (all NVIDIA-first).

| Area | larp total | larp open | larp NV | vodka total | vodka open |
|---|---|---|---|---|---|
| Crashes, freezes, watchdog, assertions | 782 | 10 | 366 | 204 | 177 |
| Device removed / TDR / BSOD | 219 | 5 | 96 | 38 | 34 |
| Performance, stutter, frame pacing | 204 | 9 | 132 | 99 | 83 |
| Shadows / RT | 124 | 5 | 79 | 63 | 59 |
| Water, clouds, sky, night | 178 | 4 | 88 | 85 | 70 |
| Reflections, halos, ghosting, blur, flicker | 111 | 1 | 74 | 36 | 29 |
| Other visual (textures, black, pink, corruption) | 251 | 4 | 153 | 113 | 90 |
| VRAM / RAM growth | 70 | 2 | 43 | 19 | 15 |
| DLSS / FG / RR / FSR / XeSS | 85 | 4 | 42 | 27 | 17 |
| Input / KBM / controller / DualSense | 100 | 9 | 53 | 57 | 44 |
| Launcher / install / update | 66 | 4 | 29 | 43 | 31 |
| Shader compile / pipeline cache | 66 | 2 | 25 | 30 | 21 |
| HDR / resolution / ultrawide | 32 | 3 | 14 | 20 | 13 |
| Audio | 36 | 2 | 19 | 4 | 3 |
| Saves | 29 | 1 | 18 | 9 | 6 |
| Feature requests | 383 | 24 | 106 | 223 | 168 |
| Uncategorised (titles without keywords) | 749 | 29 | 401 | 213 | 162 |

Platform split in larp: 988 `bug`, 718 `windows-nvidia`, 400 `amd`, 261 `linux-proton`, 20 `intel-arc`.
**Linux/Proton, AMD and Arc are out of scope for Moonshine** and are only listed when the root cause is shared.

## Owners

translation = `upstream-rewrite` (larp-shader, list/*, passrec, barriers, descriptor/*, pipeline/*, threads);
runtime = `stability-perf` (DLSS/RR/FG, memory, cardmem, hostmem, mips, frame); input = `native-kbm`
(gameinput/*, mouselook, native_actions, prompts); menu = coordinator (settings/*, overlay*);
"this session" = the bug-triage session that wrote this file.

## Catalogue by area

Status words: **open** = open upstream; **closed-unfixed** = closed in the 2026-12-13 reset or as
not-planned with no fix; **fixed** = a merged fix exists. "In tree" says whether this checkout has it (verified by grep/log unless marked *unchecked*).

### Crashes, device removed, BSOD (NVIDIA relevant)

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #3281 (umbrella), #2925, #3076, #3047, #2794; vodka #715, #165, #333, #941 | `-2005270523` / `0x887A0005/6` device removed, 15 min to hours, often a fixed pipeline in flight | RTX 2000-5000, 8 GB worst | open (re-file #6615); `nv-profile --mb 2048` shader-heap raise is the workaround | nv-profile + shader-heap line + `LARP_D3D12_DRED` present; autosafe holds FG one run after a loss | runtime + translation | NVIDIA driver shader-heap exhaustion plus compute/mesh pipelines that exceed per-draw limits; DRED page-fault data decides |
| larp #6728, #6717, #6695, #6685, #2701; vodka #56, #1417 | Hang then the title's 30 s watchdog kills the run: AV write 0 at `+0x23cf683`; `larp-relay` in CardWait/LineWait with no TDR; GPU use drops to 0 | RTX 3080, 4060 Laptop, 4070 Ti, 5070 Ti | open (v1.4-rc.1) | `LARP_STALL_TRACE`, cardwait diagnostics present; fix *no* | runtime | CPU-side wait on card memory/streaming (card budget zero or lent), not a TDR; credit/deadlock in the streaming pause (see larp #2203 stream-budget lend, merged) |
| larp #6685 | v1.4-rc.1 save load always hits `0x80000003` streaming deadlock check, `card_room_mb=0` | RTX 5070 Ti 16 GB, 32 GB RAM | open | not checked | runtime | card room computed 0 when the budget is exhausted before the save's first stream |
| larp #2989 | `0x80000003` at `+0x8f67e7`: title's frame batch-context pool empty (3 contexts on Series S) | RTX 2070 SUPER (Proton) | open | not checked | translation | all three contexts still held: a submit path that never returns a context under backpressure |
| larp #2898, #2695, #3871 | Deterministic `0xC0000005 +0x3de5cea` / `0x80000003` in Prestream at fixed mission starts (minigame, int_priso, int_prolo) | RTX 2060 12 GB, others | open / closed-unfixed | not checked | translation + runtime | tile heap near its limit during Prestream; dstorage zlib `ERROR_INVALID_DATA` seen in #3871 |
| vodka #1739 | Repeated Windows BSODs (0xBE) while a second batch of ~40k pipelines compiles | RTX 5080, driver 621.47 | open | pipeline-worker recovery ports present | translation | driver-side crash from compile pressure; reduce parallel compiles / PSO size |
| vodka #56, larp #3558 | Exit `0xC0000374` (heap corruption) in `nvgpucomp64.dll` after a 10 s no-frame stall | RTX 5070 Ti | open | not checked | runtime | driver compiler thread corrupted by pipeline creation racing a stall |
| larp #6665, #6739, #6742, #6719, #6720 | Auto-filed "Crash: closed with code …" / empty reports | mixed | open | n/a | this session | needs `zip-logs`; no actionable text |
| larp #4350 | CS thread-group products wrap u32 and clear a gate for crafted dimensions | any | open | not checked | translation | integer overflow in a size gate; use checked multiply |
| larp #3693 | `XTaskQueueTerminate(wait=true)` from a task of its own queue waits forever | any | open (PR #3638) | **fixed here** (test `terminate_with_wait_from_a_task_of_the_queue_returns`) | this session | the caller counted as its own outstanding work |
| larp #6628 | `XDspDeactivate` double-free corrupts the live-stream count | any | open (PR #3123) | **fixed here** (live-stream registry + 2 tests) | this session | raw pointer boxed before liveness check |
| larp #6115 | XMem 2 MiB reserve alignment replaces adjacent placeholders | any | open | not checked | runtime | placeholder split/merge in the reserve path |

### Visual artifacts

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #1506, #391, #1539, #1395, #4216; vodka #2122 | Blocky 16x16 sun-shadow tiles, flicker; disappears when the PSO disk cache is bypassed (#1554) | RTX 3000-5000, wave32 | closed-unfixed except replacement shaders; vodka #2122 open after v0.7.2 | `shaders/replace` shadow tile shaders; `Port upstream PR #1246` (sun shadow min/max mip) present | translation | CS_ShadowRenderTile/Classify replaced shader mismatch on wave32; cached translation stale across shader changes |
| larp #4979 | Dark squares in sunlight: `CS_ShadowTileClassify` atlas test rejects tiles | 32-lane hosts | open (PR #5255) | not checked | translation | classifier mip/atlas test translated wrong |
| larp #2806 | Blocky local-light shadows at `rt_local_shadows` medium+ (constant-cost mask) | NVIDIA | closed (root cause given) | not checked | translation | mask precision in local shadow pass |
| larp #1816, #2128, #925, #5320, #1406; vodka #1214 | Neon/rainbow outlines on shoreline at night; blocky water texture; green/red fringes where water meets objects; tile grid on water | RTX 3070, 5080, 8 GB cards | closed-unfixed; #5320 fixed by alias-pool zeroing (merged #6271) | `Port upstream PR #1562` water reflections was **reverted**; `#1573` water warm indexes present | translation | alias-pool textures not zeroed before shader writes; host view heap cap (#925) |
| larp #1269 | Blue halo around character and water edges at DLSS Quality | NVIDIA | closed | not checked | runtime | DLSS input (reactive mask / exposure) for transparent surfaces |
| larp #2908, #3209; vodka #508, #1214 | Doubled translucent silhouette / ghosting; temporal artifacts at 7680x2160 (fixed by DLSS Balanced) | RTX 3070, 5090D | closed-unfixed; #508 open | not checked | runtime | missing/wrong motion vectors on translucent characters; huge render target with DLSS Quality |
| larp #2935, #6708, #6726 (also #4653) | RT reflection smearing on camera move; scene-wide blur at night with downward camera, reproduces with upscaler and FG off | RTX 3080 | open | RT diagnostics (`LARP_DEBUG_RT_SHADOW`) present | translation + runtime | reflection history not reset on camera motion; not upscaler-related because it reproduces with it off |
| larp #433, #1938, #5993, #4305, #2400, #2043; vodka #1723 | Black textures, flicker, black cars/roads at night, trees flicker indoors | RTX 3090, 4070 Ti, 5090 | closed-unfixed / open | not checked | translation | descriptor/view slot clamped or heap-bound errors (see #2085 view slots past 606,782 clamped to null) |
| larp #2062, #3237, #375, #5467 | Textures fail to load / low-res after revisiting / unload while idle; 6 GB budget stays full | RTX 3060-4060 | closed-unfixed | ownerless-view and kept-mip code present (*unchecked* behaviour) | runtime | stream budget never released; ownerless view cap |
| larp #5793, #5160 | Heavy block corruption on RTX 50 (wave64 readfirstlane); DLSS 310.9.16 `CreateCuModule -232` black screen | RTX 5070 Ti / 50 series | closed | not checked | translation / runtime | Blackwell wave-size assumption; DLSS DLL version vs driver |
| larp #2085, #2330, #5167, #4064 | Phone screen black (view slots clamped), phone photos corrupted, rainbow focus mode, map/pause blank on one migrated save | NVIDIA | closed-unfixed | not checked | translation | slot clamp; save-specific state |
| larp #2923, #2980 | Interaction markers wrong on 32:9 (HUD laid out at 16:9 while FOV is wide); stepped letterbox at 5120x1440 | RTX 5080 | open | ultrawide crate hosts these sizes (this session added menu entries) | native-kbm (prompts) + this session | marker projection uses 16:9 aspect |
| larp #4450, #5156, #6723, #6044 | World-pinned UI shakes with FG; HUD not tagged HUD-less so FG warps/flickers it | RTX 4070 | open | not checked | runtime | HUD-less capture missing in Streamline tag; overlay composited over every generated picture |
| vodka #442, #977 | Blue artifacts; stretched geometry and see-through terrain on 0.6.x | NVIDIA | open | n/a | translation | regression from geometry/indirect path |

### Performance, stutter, stalls

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #537, #2443, #6733; vodka #1741, #1142 | In-play pipeline waits of 0.25-1.1 s on warm starts, all mesh+pixel; pipelines stuck compiling | RTX 3000-4000 | #2443 idea: keep every mesh pipeline resident (~25k) | `LARP_KEEP_GRAPHICS_PIPELINES`, `LARP_PRELOAD` present | translation | catalogue of mesh pipelines is closed; residency removes waits at ~RAM cost |
| larp #3919 | Holding aim costs a ~100 ms frame, GPU 98% to 40-70% | RTX 5070 Ti Laptop | closed-unfixed | not checked | runtime | ADS toggles a pass that stalls the queue (frame report would show) |
| larp #3789, #3285, #2821 | After VRAM exceeds the budget by ~100 MB frame time jumps 50x and never recovers; RAM/VRAM regression 1.2.3 to 1.2.4 | RTX 4060 8 GB | closed-unfixed | memory growth watch (`7145e91`) present | runtime | residency eviction of hot heaps (WDDM) once over budget |
| larp #6717, #1896 (vodka), #6529 | 10-25 s freezes, GPU 0%, even on a clean cache; textures slow while driving | RTX 3080 | open | not checked | runtime | streaming stall (`thin_wait_ms`) with free VRAM; safecopy/titleviews mutex contention (#6529) |
| larp #5554, #5904, #3777 | ~10k draws/frame, draw bind and view mirror dominate the recording thread | RTX 4080 / 4090 | closed | partial ports (`#1683`, `#1742`, `#1743`) | translation | recording thread CPU cost |
| larp #6731, #2447 | `LARP_FRAME_RATE=60` forces a 60 cap over the title's 30; docs say 1..1000 but menu offered 20/30/40/60 | RTX 3060 | open | menu now offers 45/50/72/90/120 (this session); parsing already accepts 1..1000 | this session | menu choice list only |
| larp #6686 | Temporary FPS cap in menus and during shader/pipeline work | any | open | no | menu + runtime | frame clock in `larp-gpu/src/frame.rs` |
| vodka #1682 | Uncapped UI frame rate: map/cursor lag when scene capped to 30 | any | open | no | menu + runtime (frame clock) | UI uses the scene clock; see Ideas |
| vodka #315, #201, #680, #1007 | Micro-stutter, FPS drops in gunfights and city driving | RTX 4060 Laptop, i7 | open | n/a | translation | CPU-bound recording and pipeline creation |
| larp #2498 | Perf overlay rebuilds panel on the present thread, 15 ms spike every 250 ms | any | open (`fix-in-flight`) | n/a | menu (overlay) | do it off-thread |

### VRAM / RAM growth

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #3981, #2821, #5040, #3296, #6404 | Blackwell commit growth, huge RAM in 1.2.4, VRAM never above 7 GB, memory not given back | RTX 5060 Ti / 5070 Ti, 6-8 GB | closed-unfixed | growth watch present | runtime | `larp-image` private bytes; heap release |
| vodka #1319 | Crash when VRAM is full (AMD/Linux) | AMD | open | n/a | out of scope | shared lesson: budget exhaustion must degrade, not crash |
| larp #6642 | 64 GB PCs report 63 GiB and land in the `<= 64` bucket, giving 16 preload workers | any | closed | not checked | runtime | bucket boundary |

### DLSS / FG / RR

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #2703 | Ray reconstruction merge (feature) | NVIDIA | open | RR present in tree | runtime | |
| larp #5160 | DLSS 310.9.16 fails to create the feature on 5070 Ti | RTX 5070 Ti | closed | `7145e91` guards inputs | runtime | NGX/driver mismatch |
| larp #3550 | 13x "wait for memory value not met at present" | RTX 5070 Ti | closed | not checked | runtime | FG present fence |
| larp #6749 | Create FSR-FG context off the presenting thread | AMD-only | open | n/a | out of scope | |
| larp #5276, #6753 | Render scale has no effect with the upscaler off; 1/1 not native; startup crash at scale 1/1 | any | #5288 (render scale) open | not checked | runtime | own-size placement when upscaler off |

### Input / KBM / controller

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #6715, #6690, #6633, #2467, #3599, #5042, #2829, #4947, #4036, #6649; vodka #1356, #1676, #474 | Mouse aim/fire not bound; Ctrl acts as Space in Pay 'n' Spray; WM_INPUT sampled before the title pumps; boat dock prompt; mouse click disabled in a sequence | NVIDIA | open (many have ready branches in #6649) | `native-kbm` is working on gameinput | input | see `docs/BUG_HANDOFF_native-kbm.md` |
| larp #6082, #2178, #875, #4880, #1869 | DualSense rumble max, R2 trigger wrong in vehicles / stuck, light bar cannot be disabled, touchpad | NVIDIA | #4880 open | ps5_trigger/haptics present | input | |
| larp #3444, #3407, #6692 | F10 Q/E tab keys unresponsive; show build in F10 title; ask before enabling Safe Mode | any | open | menu redesigned | menu | |

### Menus, launcher, install

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #1427 | Defender blocks the NVIDIA zip | any | closed | n/a | this session (docs) | unsigned binaries heuristic |
| larp #1388 | Launcher .bat fails with non-ASCII game folder | any | closed | launcher/ is Tauri; *unchecked* | this session | encoding |
| larp #5658 (AMD), #5662 | First-time setup every launch; fresh install fails to launch | mixed | closed | *unchecked* | this session | settings persistence |
| larp #4670, #3768, #5077 | Monitor sleeps / screensaver / "No Signal" during play | RTX 4080, 5070 | closed (power state) | **already in tree** (`apps/larp/src/run.rs` keeps system and display awake) | n/a | |
| larp #6157 | options.ini not read on the Linux path | Linux | open | out of scope | | |
| vodka #1870 | Git merge error in shaders/replace (users building from source) | n/a | open | n/a | | |

### HDR, resolution, ultrawide

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| vodka #1696, #1724, #1663; larp #4823 | No 21:9/32:9 resolutions in the menu or launcher; ultrawide mode renders at 1968x832 with DLSS (render size is a scale of the monitor's own size, launcher resolution ignored) | RTX 3080 Ti | open/closed | **this session** adds 2560x1080, 3840x1600, 5120x1440, 5120x2160 to the Resolution setting (`crates/larp-game/src/settings.rs`); backbuffer budgets for them were already tested | this session + menu | `auto_res` of the ultrawide patches picks the monitor size when no explicit size is set |
| larp #3749 | `LARP_HDR=1` falls back to SDR when adapter 0 output 0 is not the HDR display | multi-monitor | open (`fix-in-flight`) | **already in tree**: `hdr.rs` `output_desc` scans every adapter's outputs and prefers an HDR one (tested) | n/a | |
| vodka #1663, larp #2923 | HUD/markers off on ultrawide | RTX 3080 Ti, 5080 | open | partial | input (prompts) | see above |
| larp #5276 | Render scale 1/1 is not native | any | closed | not checked | runtime | |
| vodka #508 | Ghosting at 7680x2160 | RTX 5090D | open | | runtime | |

### Audio

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #2342, #1252, #777, #3651, #94; vodka #416, #1041 | Crackling/chopping; audio corruption with SMT; cuts out at speed | NVIDIA | closed-unfixed | `LARP_AUDIO_LOCK` *unchecked* | this session (audio) | mixer thread starvation; SMT scheduling |
| larp #3794 | 3D positional voices silent, 2D fine (USB headset 16-bit/48k only) | RTX 5060 Ti | closed | not checked | this session | endpoint format negotiation |
| larp #5095, #4683 | HDMI audio lost mid-session; no radio/cutscene music | RTX 5090 | closed | not checked | this session | device-change handling |
| larp #6628 | DSP stream double free | any | open | **fixed here** | this session | |
| larp #5217 | `char_width` counts combining kana marks as 2 columns | any | open | not checked | menu (overlay text) | |

### Saves

| Issues | Symptom | Hardware | Upstream | In tree | Owner | Hypothesis |
|---|---|---|---|---|---|---|
| larp #4203, #3204, #4818, #1857, #2028 | Saves disappeared on 1.3.0; migration from another fork fails; "can't save" | any | closed-unfixed | xgamesave module present; *unchecked* | this session | save path/container migration; need logs |
| larp #4064 | Map/pause blank on one migrated save | RTX 4060 Laptop | closed | | translation | save-specific |

### Out of scope (Linux / AMD / Arc), counted only

larp `amd` 400 and `linux-proton` 261 issues; Arc 20. Shared root causes worth knowing: #6046 RDNA2 VGPR spills (shader size), #3009 and #6737 descriptor-heap OOB in indirect compute, #1761 GPUVM fault, #2246 Arc use-after-free of larp memory (a **memory-safety bug in common code**, check regions/readback paths), #3064 stale GPU-buffer read errors after a mid-game upscaler-mode change (16,384+ `larp_gpu::regions` errors).

## Ideas to port (cut VRAM/RAM without lowering settings)

Handed to `stability-perf` in `docs/BUG_HANDOFF_stability-perf.md`. Sources are GPL-3.0; credit them.

| Idea | Source | What it does | In tree? | Size |
|---|---|---|---|---|
| 16 MiB texture heaps with live compaction + "hurry" mode | JonathanMXO/vespera (Kestrel), commits "fix/minigame-vram-pressure", "fix/texture-level-churn" | Small heaps can be emptied and released; an evacuate mode after fast zone changes frees nearly empty heaps | no | not small |
| Release the idle card buffer heap past the target; log where free heap space sits | vespera `fix/release-idle-buffer-heap` | stops idle 128 MiB+ heaps pinning VRAM | no (check hostmem) | small |
| Cut a small card's placed buffers from 32 MiB heaps | vespera `fix/placed-buffer-heaps`; larp #3571, #5100 `LARP_CARD_HEAP_MB` | less slack per heap | no | small |
| Fed heap written in place in a GPU_UPLOAD heap, feed lock released | vespera (`LARP_FED_IN_PLACE`, `LARP_FED_UNLOCKED`); larp #2456 (GPU scatter), #4042 (staging arenas in ReBAR) | removes a full copy per frame and the RAM mirror | no | not small |
| Alias pool shared by need, placed only in live heaps | larp #6272, #6148, vespera `fix/alias-pool-old-heaps`; larp #6604 skip per-frame zero-fill for clearable pool textures | saves ~2.5 GB at native 4K on 12 GB cards | partial (check) | medium |
| Tiered WDDM residency priorities (alias pool, fed heap HIGH) | larp #1450, #4684, #6086, vespera `keep alias pool heaps at HIGH` | stops the OS evicting hot heaps over budget (the #3789 collapse) | `SetResidencyPriority` exists in mips.rs, poolheap.rs | small |
| Reactive VRAM pressure governor | larp #4310 (`LARP_VRAM_GOVERNOR`) | trims kept mips as the budget is approached | no | medium |
| Kept-mip trim cap / shrink near the wall / dedupe coarser mip sets by content | larp #4834, #3634, #2784, vespera "shrinking mip cache" | gives back mip memory without dropping texture detail | partial (`cardmem.rs`) | medium |
| Sweep shader-visible descriptor slots for ended views | larp #2640, #3438 | stops view-slot leaks (black textures at slot 606k) | no | small |
| Pack small host copies and mirrored shadow copies in shared slabs | larp #3169, #5400, #1717 | fewer tiny heaps | `ownedslab` exists | small |
| Opt-in placed heaps for committed render targets | larp #4573 | placed RT memory can be aliased | no | medium |
| Commit streamed geometry whole in VRAM on >=14 GiB cards | larp #5499 | removes upload churn on a 16 GB 5070 Ti | no | small |
| Pipeline residency options (keep mesh pipelines, map catalogs instead of copying) | larp #2443, #915, #1945 | fewer in-play waits, lower RAM for catalogs | `LARP_KEEP_GRAPHICS_PIPELINES`, `LARP_PRELOAD` | small |
| Shadow snapshot pool cap, intermediate scratch chunk tier | larp #1434, #6050 | bounds RAM | no | small |
| Title-memory read contention: shared lock and per-64 KiB alias set | larp #6529 / PR #1260 (89x on a microbench) | lower CPU in safecopy/titleviews | no | medium |
| ZonX low-VRAM streaming audit | larp #6734 (links to the ZonX project) | list of proven streaming/pacing changes | not examined | not small (audit) |
| Stream-budget lending while the title waits on its streaming pause | larp #2203 | removes the deadlock-adjacent waits | not checked | small |

## Needs in-game evidence

Everything above marked "not checked" for behaviour, plus: the new Resolution entries (2560x1080 and the three others
need one start each to confirm the patches and the back-buffer budget), the 45/50/72/90/120 caps (the title's
game clock steps are tied to the cap, so check physics and cutscene speed at 90/120), and whether the DSP and task-queue
fixes change any audio or sequence behaviour. Never launch from an automated session.

## Fixed later in this session (2026-12-14)

- Launcher updater could not verify any Moonshine release: the build-stamp scanner still searched for a leading `V` (VODKA) and, once fixed, the runtime's upper-case `MOONSHINE-BUILD-ID` did not match the launcher's `Moonshine-BUILD-ID`. Both are now read case-insensitively; 3 failing tests fixed (`launcher/src-tauri/src/updater/history.rs`).
- Launcher `skip_intro` now defaults to off; the Game tab already had the toggle.
- New "Prepare report" button in the launcher console: zips launcher/play/crash logs (account name redacted) into `logs/moonshine-report-<time>.zip`; nothing is sent (`launcher/src-tauri/src/report.rs`).
- Pagefile/commit-limit: the runtime already reads `ullAvailPageFile` (`host.rs`) and the launcher's PC Setup has a pagefile fix; no further deadlock was reproducible from reports without logs.
- Launcher localization test: the four menu strings ('Skip intro', 'Menu animations', 'Menu size', 'Menu surface opacity') are now translated in all 12 languages; launcher rebuilt from upstream v0.7.3 (`30b33c4`), `npm test` 156 pass.

## Second pass: newest skuza-oss/vodka issues (2026-12-14 16:30)

**Regression since v0.7.2 (our tree contains it: v0.7.2 is merged, `60e4ffd` is an ancestor): black rectangular blocks / "black cubes" all over the screen on NVIDIA.**
Reports: vodka #2171 (logs; gone with `LARP_PROMOTE_BINDINGS=0`), #2148 (17 comments), #2145, #2142, #2135, #2122, #2173, #2167, #2166, #2177, #2021, #2093; RTX 4060, 4070 SUPER, 4080 Laptop, DLSS Quality and DLAA, FG on, not affected by RT/BVH/shadow quality or DLSS mode.
Hypothesis: promoted root-signature bindings (`promote_bindings_enabled`, default ON, `crates/larp-shader/src/emit/lower.rs`; sidecars `.cbvs/.srvs/.tsrvs/.tuavs`) bind the wrong data for some shaders (shadow/lighting passes). Owner: translation (upstream-rewrite). Mitigation to decide: default promotion off, or off for the shadow/lighting passes, after an A/B in game; the variable is part of the shader cache key.

Other new vodka items:

| Issues | Symptom | Status in tree | Owner |
|---|---|---|---|
| #2067 (PR #2178) | `larp-shader` panic `structure.rs:311` index 0xEFFFFFFF while 68-94k pipelines compile, after `0x8007000E` host pipeline refusals, exit 0xC0000409, RTX 4070 SUPER | same code present (`Bools::mk`) | translation: a stale or foreign `Bool` handle or hash chain after an out-of-memory refusal; add a bounds-safe lookup that fails the program instead of panicking |
| #2090, #1997, #1998 | `xboxbvhbuilder.dll` "Unknown file magic" / unimplemented import at start (GTX 1650 and others) | upstream PR #2095 adds a PC Setup check for a short or non-MZ DLL | translation / launcher |
| #2010 (PR #2013) | `get-runtimes.ps1`: XeSS never verifies, `libxell.dll` is signed by Microsoft not Intel | **fixed here** (per-file signer) | this session |
| #2012, #2016 (PR #2100) | custom FPS limit (28); upstream added `LARP_MAX_FPS` | our menu offers 45/50/72/90/120 and `LARP_FRAME_RATE` takes 1..1000 | menu |
| #1999 | 27 `settings.ini` keys ignored silently; VRAM overrun silent | not checked | menu / runtime |
| #2130, #2028, #2041, #2042, #2045 | DualSense cannot throw grenades; keyboard steering snaps; bindings broken; scope sensitivity | v0.7.2 input hunks not adopted (see UPSTREAM.md) | input |
| #2124, #2123, #2092 | launcher update fails | Moonshine's updater uses its own repo; stamp bug fixed above | this session |
| #2094, #1991, #1988 | VRAM climbs, 8 GB runs out, 30 to 10 fps after 1.5 h | see VRAM/RAM section | runtime |
| #2091 | translator threads above normal priority cost 8% on a busy 8-core CPU | not checked | translation |
| #1996/#2174/#2175 etc. | empty or non-actionable reports | n/a | n/a |

## Third pass: newest skuza-oss/vodka issues (open #2359 to #2437, 2026-12-14)

About 60 new open issues, most v0.7.3. AMD and Linux/Proton reports (#2437, #2436, #2433, #2428, #2427, #2423, #2416, #2409, #2408, #2402, #2430, #2385, #2369) are out of scope here (NVIDIA only, Windows only) and not listed further. NVIDIA-relevant ones:

| Issues | Symptom | Status in tree | Owner |
|---|---|---|---|
| #2380, #2381, #2405, #2406, #2420, #2421, #2371 | v0.7.3 slower than v0.7.2 / v0.7.1: FPS down, stutter, plastic low-res textures on 6 GB cards (RTX 4050 Laptop, 4080 SUPER, 5070 Ti, older 4C/8T CPUs) | not reproduced here; our tree has the v0.7.3 merge. Needs a bisect with the benchmark log (`benchlog`) | stability-perf, cpu-perf, rt-perf |
| #2359, #2378 | VRAM creep on 6 GB; 170-340 ms `gpu_wait_ms` stalls and +408 MB geometry at one spot (gas station) | growth watch now also logs a `health:` line every 5 minutes (`804f661`) to date the creep | stability-perf |
| #2435 | GPU hang 0x887A0006 with openNR (DLSS 5 NR compat) on RTX 4090 in cinematic/underwater passes | NR is off by default; hang is in the NR path or its memory use | upstream-rewrite (shader/NR), stability-perf |
| #2404, #2383, #2396, #2429, #2370 | black squares instead of shadows; blocky reflections and smearing; flickering textures "are back"; tree LOD flicker; wrong interior lighting | same family as the promoted-bindings black blocks (see Second pass); A/B with `LARP_PROMOTE_BINDINGS=0` (default is OFF in our tree since `dfd08a5`) | upstream-rewrite |
| #2399, #2431, #2361, #2366, #2393, #2390, #2389, #2395 | crashes: 0x80000003 in `larp-image` world entry; after leaving a police search zone; at loading; in a gunfight; driver reset / device hung | no logs in most; ask for crash bundle (launcher Prepare report now makes one) | translation / runtime |
| #2379 | Launcher "Prepare shaders" took 8 min, then the game translated everything again | launcher prepare flow and the in-game cache key may disagree (cache dir, console profile, or promoted sidecars); needs the launcher log | launcher (this session), translation |
| #2363 | recurring DLSS FG / Ray Reconstruction warnings | log noise or real? needs log | runtime |
| #2362 | ultrawide 3440x1440: map stretched | Moonshine offers more ultrawide sizes (`settings.rs`); the map stretch is a UI scaling item | menu / translation |
| #2403 | wants the CPU worker RAM limit able to be turned off (pipeline compile too slow) | no setting exists; the limit protects the commit limit | stability-perf (design) |
| #2397 | runtime files all in the root folder; wants `runtimes/dlss`, `fsr`, ... | packaging change, not planned | launcher (later) |
| #2411 | visual bug in any overlay menu (RTX 3060 laptop, v0.7.2) | the menu is being replaced by the bespoke window | menu |
| #2387 | updater aborts when saves is a junction/symlink | **fixed here** (`e752652`) | this session |
| #2360, #2394, #2376 | feature requests: NR on F6, controller hotkeys, speed-adaptive streaming | not planned | n/a |
| #2368 | antivirus flags the build as risky | expected for injection tools; sign releases | coordinator |
| #2401, #2400, #2419, #2417, #2382, #2391, #2367, #2398 | install questions, no log / not actionable | n/a | n/a |
