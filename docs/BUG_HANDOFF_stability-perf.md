# Hand-off to stability-perf (runtime: memory, DLSS/RR/FG, frame)

Full context in `docs/KNOWN_BUGS.md` (see "Ideas to port"). Links are `larpcity/larp` unless marked `vodka`.

## Bugs
- #6695 #6728 #6717 #2701 (vodka #56): hang then the title's 30 s watchdog kills the run (AV write 0 at `+0x23cf683`), `larp-relay` stuck in CardWait/LineWait, GPU 0%, no TDR. Hypothesis: card budget/streaming wait, not a driver reset.
- #6685: v1.4-rc.1 save load always `0x80000003`, `card_room_mb=0` on a 16 GB 5070 Ti.
- #3789 #3285 #2821: once VRAM exceeds the budget by ~100 MB frame time jumps ~50x and never recovers. Hypothesis: WDDM evicts hot heaps; tiered residency priorities (#1450) are the known counter.
- #3919: holding ADS costs a ~100 ms frame and GPU use drops.
- #6529 (PR #1260): safecopy/titleviews global mutex and per-64 KiB alias set cost CPU.
- #6642: 64 GB PCs report 63 GiB and land in the `<= 64` bucket (16 preload workers).
- #3550: 13x "wait for a memory value was not met at a present" with FG.
- #4450 #5156 #6723 (PR #6044): FG warps/shakes the HUD; needs a HUD-less capture tag.
- #5160: DLSS 310.9.16 `CreateCuModule -232` on RTX 5070 Ti.
- #5276 #6753: render scale ignored with the upscaler off; startup crash at scale 1/1.
- #3064: 16,384+ stale GPU-buffer read errors after a mid-game upscaler-mode change.
- #6115: XMem 2 MiB reserve alignment replaces adjacent placeholders.
- #6686 and vodka #1682: a menu/UI frame rate separate from the scene cap. Frame clock lives in `larp-gpu/src/frame.rs` (`apply_live_fps`, `effective_interval_us`). No setting exists yet; the coordinator would wire it once you expose a hook.
- #3749: `LARP_HDR=1` falls back to SDR when adapter 0 output 0 is not the HDR display (`crates/larp-gpu/src/hdr.rs`).

## Ideas to port (VRAM/RAM without lowering settings), GPL-3.0, credit the source
1. Kestrel/Vespera (JonathanMXO/vespera): 16 MiB texture heaps with live compaction and a "hurry" evacuation after fast zone changes; release the idle card buffer heap past the target; placed buffers from 32 MiB heaps on small cards; fed heap written in place in GPU_UPLOAD with the feed lock released (CPU frame prep 27-41 ms to ~5 ms in their A/B); alias-pool and fed heaps at HIGH residency; cap 512 texture copies a frame; grace for mips let go at the wall.
2. larp: alias pool shared by need (#6272, #6148, #6604); reactive governor (#4310); kept-mip trim cap and content dedupe (#4834, #3634, #2784); sweep descriptor slots of ended views (#2640, #3438); small host copies packed in shared slabs (#3169, #5400, #1717); placed heaps for render targets (#4573); stream-budget lending (#2203); 6 GB pressure driven every frame (#5690); GPU scatter for the fed heap (#2456); staging arenas in ReBAR (#4042); commit streamed geometry whole on >=14 GiB (#5499).
3. Already in our tree: `SetResidencyPriority` (mips.rs, poolheap.rs), `ownedslab`, kept-mip code, `LARP_KEEP_GRAPHICS_PIPELINES`, `LARP_PRELOAD`, `LARP_MEM_LOG`, growth watch.
