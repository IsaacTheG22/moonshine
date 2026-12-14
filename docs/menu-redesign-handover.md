# F10 menu redesign: handover

Layout: `larp-gpu/src/overlay/ui*` renders a `Scene` (fixed-size window, own animation clock, redraws only while animating).
`larp-hle/src/settings/menu.rs` is the logic; `menu/entries.rs` page lists, sections, search; `menu/scene.rs` builds the Scene;
`menu/pointer.rs` mouse (needs Mouse & Keyboard enabled); `menu/fov.rs` FOV preview. Wheel: `settings::wheel(delta)` (called from mnk.rs).

Behaviour: Left/Right change a value in place and save after 450 ms or on Enter; Esc cancels; Enter on a choice list opens a popup;
`/` or any letter searches; Space folds a section; PgUp/PgDn/Home/End move the cursor; Tab and bumpers change page.
New settings appear automatically on the page `category()` gives them (default World); add a key there to place it.

Settings added: skip_intro (layer must honour it at launch), menu_animations, menu_scale, menu_opacity.
Limits: overlay is an opaque copy (no true transparency); menu_opacity is card solidity.
Previews: docs/menu-previews/ (from sample scenes: `LARP_PREVIEW=dir cargo test -p larp-gpu --lib overlay::ui::tests::preview -- --ignored`).

TODO: LT/RT scrolling (needs new action bits in gameinput, SCROLL_UP=0x400/SCROLL_DOWN=0x800 reserved); menu_fps cap wiring
(frame::set_menu_fps/set_menu_open once on main); previews of the Controller/Keyboard pages from real scenes.
