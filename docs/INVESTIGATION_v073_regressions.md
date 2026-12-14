# v0.7.3 regressions: static findings (no game runs)

Diff `v0.7.2..v0.7.3` is one release commit (`8ae22b0`). Largest hot-path changes:
`larp-gpu/src/list/thin.rs` (+961), `dlss/nr/runtime*` (+~1300, new `caller.rs`, `direct.rs`, `digest.rs`), `detile_gpu.rs` (+540),
`draw.rs` (+528), `barriers.rs` (+335), `shader_replace.rs` (+327), `mips/maintenance.rs`, `heaps.rs`, `descriptor/stage.rs`, `staging.rs`,
`apps/larp/src/subrender.rs`, `larp-formats/src/bcpack` (split, +parity), `larp-hle` audio and dstorage.

## #2420 (older 4C/8T CPU slower) and #2380/#2381/#2421 (stutter)
- v0.7.3 scales the default recording threads to the CPU (`subrender.rs` `default_workers`: half the logical threads, 6..=8) so a
  4C/8T or 6C/12T no longer runs 8 recording threads next to 6 translators.
- **But the upstream launcher always set `LARP_SUBRENDER_WORKERS=8`** (default `subrender_workers: 8`), so launcher users never got that scaling.
  Fixed here (`19b6343`): the launcher default is Auto (variable not set); a saved 5 to 8 is kept.
  Needs a measurement on a 4C/8T box before claiming a gain.
- Other candidates for the 4080 SUPER / 4050 Laptop reports (not tested): `list/thin.rs` pacing, `draw.rs`, `staging.rs` arena search
  (now one pass), `mips/maintenance.rs` slices. A bisect needs the benchmark log (`benchlog`), not code reading.

## #2435 (GPU hang 0x887A0006 with openNR on RTX 4090)
- The NR runtime was rewritten in v0.7.3 for all RTX (RTX 20/30/40 use unsigned openNR `dlss-nr-compat/nvngx_dlssnr.dll`, SHA-256 checked).
  New files `runtime/caller.rs`, `direct.rs`, `digest.rs` drive the DLL directly. A TDR (nvlddmkm 153) in cinematic/underwater passes at 512 (title cut)
  points at NR resource state or scratch size when the render target changes size, not at the translator.
- Safe next step for the owner: log the NR input/output sizes and the resource state at each NR dispatch (`caller.rs`) and compare with the frame
  before the hang; keep NR off by default (it is). Needs the reporter's DRED log (launcher: GPU crash diagnostics on).

## #2379 (Prepare shaders took 8 min, then the game translated again)
- The "Shaders" run sets far fewer variables than Play (`process/environment.rs`: returns early for `Kind::Shaders` unless Balanced/WARP).
  The warm manifest hashes every `LARP_*` variable that is not in its runtime-only list (`pipeline/manifest.rs`, `affects_blobs`), and those
  include `LARP_RT`, `LARP_ULTRAWIDE`, `LARP_DLSS_PATH`, `LARP_FSR_PATH`, `LARP_XESS_PATH`, `LARP_SHADER_REPLACE`, `LARP_MODS_DIR`.
  So a manifest written under Prepare would not match Play. The blobs themselves are checked on disk by name, so the loss would be the "skip" fast path,
  not the blobs; the translation of 8 minutes again suggests the blob names also differ (promoted-binding sidecars, translation settings, replace folder).
- Next step (needs the reporter's launcher log or a local run): print the manifest identity parts in Prepare and Play and diff them.

## Not done here
Nothing above was reproduced; no timing was measured.
