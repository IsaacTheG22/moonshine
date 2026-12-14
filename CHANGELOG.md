# Changelog

## Unreleased

First Moonshine work, on top of the upstream v0.7.0 code (its history is kept in [UPSTREAM-CHANGELOG.md](UPSTREAM-CHANGELOG.md), as the licence requires):

- Renamed the project, program, launcher, installer and update source to Moonshine.
- NVIDIA RTX GPUs only; Intel and AMD CPUs.
- Keyboard and mouse defaults updated: E interacts, Shift sprints, M or V opens the map, button prompts show keys.
- F10 menu redesigned: card look with brand header and tab pills, status chips, key-cap hints, live frame rate / video memory / system memory tiles, Presets tab, Controls tab, and a Keybinds tab (grouped bindings, per-binding restore with Home, duplicate-key "Conflict" tags).
- Settings are grouped by what they do (Display, Upscale, Light, World, FX) instead of a flat list.
- Keyboard and mouse: fixed a layout-fallback bug behind wrong key prompts, VehicleAutoCenter=off being ignored, and the gym trigger release lag; lean keys are configurable; follow-layout and per-context mouse sensitivity settings; `bindings.ini` is backed up before in-game saves. A native keyboard input scaffold (`NativeInput`, off by default) is on a branch awaiting testing.
- Ported 60+ upstream vodka pull requests (shadows, water, frame generation, memory, stalls, ray-tracing cost), each credited to its author in the commit message.
- Added benchmarking (`LARP_BENCH_LOG`, `scripts/bench.ps1`, docs/BENCHMARK.md), a stall tracer (`LARP_STALL_TRACE`) and an automatic safe start after a lost graphics device (`LARP_AUTO_SAFE`).
- None of the above has been measured in-game yet; there are no published performance numbers.
- Added legal notice, content policy, contribution and security documents, and a content-check CI workflow.
