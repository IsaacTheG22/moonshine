# The F10 menu

Open and close with F10. One fixed-size window; the list scrolls inside it.

**Pages:** Display, Upscale, Light, World, Effects (settings by category), Presets, Controller, Keyboard (key-cap binder: groups,
conflict tags, Home restores the default, Delete clears), Performance (live fps, VRAM/RAM, key tuning options), Info (files, hotkeys).
Sections fold; the search (`/` or just type) filters every page.

**Controls:** toggle, segmented, slider, choice popup. Left/Right change a value and it saves after a short rest or on Enter; Esc takes it back.
Keyboard: arrows, Enter, Esc, Tab (page), PgUp/PgDn/Home/End, Space (fold). Pad: d-pad or left stick, A, B, bumpers (page), triggers (scroll).
Mouse: click, drag sliders and the scroll bar, wheel (needs Mouse & Keyboard enabled).

**Settings (settings.ini, Display page):** `skip_intro` (default off, next launch), `menu_animations` (on/off; off is the reduced-motion mode),
`menu_scale` (75-150%), `menu_opacity` (card solidity; the overlay is an opaque copy, so it is never see-through), `menu_fps` (frame cap while a menu is open).

Details for developers: docs/menu-redesign-handover.md. Previews: docs/menu-previews/.
