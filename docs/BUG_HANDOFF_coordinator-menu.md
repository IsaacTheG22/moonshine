# Hand-off to the coordinator (menu, settings, overlay)

Full context in `docs/KNOWN_BUGS.md`. Data-only changes made in `crates/larp-game/src/settings.rs`:
- Resolution now lists 5120x2160, 5120x1440, 3840x1600, 2560x1080 (all handled by the ultrawide patches and covered by existing back-buffer budget tests); the test only allows 16:10 or 21:9 and wider unlisted sizes. (vodka #1696 #1724 #1663)
- Frame-rate cap now offers 20/30/40/45/50/60/72/90/120 (file and `LARP_FRAME_RATE` already take 1..1000). (larp #2447 #6731)

Open menu items upstream: #3444 Q/E tab keys unresponsive, focus regain fires one; #3407 name the build in the F10 title; #6692 ask before enabling crash-recovery Safe Mode; #4036 mouse click/scroll in F10; #5217 `char_width` counts combining kana marks as 2 columns; #2498 overlay builds its panel on the present thread (~15 ms every 250 ms); #6686 and vodka #1682 separate UI/menu frame cap (needs a frame-clock hook from stability-perf).
