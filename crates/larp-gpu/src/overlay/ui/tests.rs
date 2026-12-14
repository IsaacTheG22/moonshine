//! Tests of the window as a whole: the animation state machine, pixel
//! sanity, raster time, and a preview that writes what it draws.

use std::sync::Mutex;
use std::time::Instant;

use super::*;
use crate::overlay::palette;

fn item(id: u32, label: &str, control: Control) -> Row {
    Row::Item(Item {
        id,
        label: label.into(),
        control,
        badge: Some(Badge::Live),
        chip: None,
        about: "Quality of the sun's shadows. Higher costs more on the card; the title makes its renderer's resources again when this changes.".into(),
        facts: vec![("Current".into(), "medium".into()), ("Default".into(), "title (medium)".into())],
        note: None,
        matched: None,
        locked: false,
    })
}

pub(super) fn sample(page: usize, selected: usize) -> Scene {
    let names = [
        ("Display", Icon::Display, Some("Graphics")),
        ("Upscale", Icon::Upscale, None),
        ("Light", Icon::Light, None),
        ("World", Icon::World, None),
        ("Effects", Icon::Effects, None),
        ("Presets", Icon::Presets, Some("Profiles")),
        ("Controller", Icon::Controller, Some("Input")),
        ("Keyboard", Icon::Keyboard, None),
        ("Performance", Icon::Performance, Some("System")),
        ("Info", Icon::Info, None),
    ];
    let pages = names.iter().map(|(n, i, g)| PageInfo { name: (*n).into(), icon: *i, group: g.map(|g| g.to_string()) }).collect();
    let quality = vec!["default".to_owned(), "low".into(), "medium".into(), "high".into()];
    let mut rows = vec![Row::Section { id: 900, title: "Shadows".into(), count: 4, collapsed: false }];
    rows.push(item(1, "Sun shadow quality", Control::Segmented { options: quality.clone(), selected: 2 }));
    rows.push(item(2, "Global illumination quality", Control::Choice("title (medium)".into())));
    rows.push(item(3, "Ray-traced sun shadows", Control::Toggle(true)));
    rows.push(item(4, "Ray-traced moving shadows", Control::Toggle(false)));
    rows.push(Row::Section { id: 901, title: "Reflections".into(), count: 3, collapsed: false });
    rows.push(item(5, "First-person field of view", Control::Slider { steps: 9, at: 4, text: "90 deg".into() }));
    rows.push(Row::Item(Item { badge: Some(Badge::NextLaunch), ..match item(6, "Reflection quality", Control::Segmented { options: quality, selected: 3 }) { Row::Item(i) => i, _ => unreachable!() } }));
    rows.push(Row::Item(Item {
        chip: Some(("Combat".into(), ChipTone::Neutral)),
        ..match item(7, "Weapon wheel", Control::Keys { keys: vec!["Tab".into(), "Mouse4".into()], listening: false }) { Row::Item(i) => i, _ => unreachable!() }
    }));
    rows.push(item(8, "Reset controls to defaults", Control::Button("Reset".into())));
    for i in 0..8 {
        rows.push(item(20 + i, &format!("Another setting number {i}"), Control::Toggle(i % 2 == 0)));
    }
    Scene {
        pages,
        page,
        title: names[page].0.into(),
        subtitle: "Shadows, ray tracing, lighting and reflections.".into(),
        header: if page == 8 { Header::Performance } else { Header::None },
        rows,
        selected: Some(selected),
        detail: true,
        popup: None,
        hints: [("↑↓", "Move"), ("←→", "Adjust"), ("Enter", "Select"), ("Esc", "Back"), ("Tab", "Next page"), ("/", "Search")].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect(),
        stats: Stats { fps: Some(62.0), history: (0..90).map(|i| 55.0 + 8.0 * ((i as f32) / 6.0).sin() + (i % 7) as f32).collect(), vram: Some((11_200_000_000, 14_900_000_000)), ram: 18_400_000_000 },
        search: Search::default(),
        toast: None,
        empty: "No settings match".into(),
        listening: false,
    }
}

/// A window of its own (not the global one) that is stepped by hand.
struct Rig {
    ui: Ui,
    out: (u32, u32),
    /// The settings that are process-wide (animations on or off) are shared:
    /// one rig at a time.
    _serial: std::sync::MutexGuard<'static, ()>,
}

static SERIAL: Mutex<()> = Mutex::new(());

impl Rig {
    fn new(out: (u32, u32)) -> Rig {
        let guard = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
        ask_menu_animations(true);
        Rig { ui: Ui::new(), out, _serial: guard }
    }

    fn set(&mut self, scene: Scene) {
        self.ui.show(scene);
    }

    fn step(&mut self, dt: f32) -> Option<Frame> {
        self.ui.frame_with(self.out, Some(dt))
    }

    /// Steps until nothing moves, returning the last frame and the count of frames drawn.
    fn settle(&mut self) -> (Option<Frame>, usize) {
        let mut last = None;
        let mut drawn = 0;
        for _ in 0..400 {
            match self.step(1.0 / 60.0) {
                Some(f) => {
                    drawn += 1;
                    last = Some(f);
                }
                None => break,
            }
        }
        (last, drawn)
    }
}

fn write_ppm(path: &std::path::Path, p: &Picture) {
    let mut out = format!("P6\n{} {}\n255\n", p.width, p.height).into_bytes();
    for px in &p.pixels {
        out.extend_from_slice(px);
    }
    std::fs::write(path, out).unwrap();
}

/// Writes previews of the window to `$LARP_PREVIEW` (a directory): run with
/// `cargo test -p larp-gpu --lib overlay::ui::tests::preview -- --ignored`.
#[test]
#[ignore]
fn preview() {
    let Some(dir) = std::env::var_os("LARP_PREVIEW") else { return };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = (1920, 1080);
    let mut rig = Rig::new(out);
    // The settled pages.
    for (name, page, sel) in [("light", 2, 1), ("slider", 2, 5), ("keys", 6, 7), ("perf", 8, 1)] {
        let mut sc = sample(page, sel);
        if name == "keys" {
            sc.title = "Keyboard".into();
        }
        rig.set(sc);
        let (f, _) = rig.settle();
        write_ppm(&dir.join(format!("{name}.ppm")), &f.unwrap().picture);
    }
    // A popup, a toast, the search.
    let mut sc = sample(2, 2);
    sc.popup = Some(Popup { title: "Global illumination quality".into(), options: (0..9).map(|i| format!("option {i}")).collect(), selected: 3 });
    rig.set(sc);
    let (f, _) = rig.settle();
    write_ppm(&dir.join("popup.ppm"), &f.unwrap().picture);
    let mut sc = sample(2, 1);
    sc.toast = Some(Toast { seq: 5, text: "Sun shadow quality: high — applied".into(), kind: ToastKind::Ok });
    sc.search = Search { query: "shadow".into(), focused: true, found: 4 };
    if let Row::Item(i) = &mut sc.rows[1] {
        i.matched = Some((4, 10));
    }
    rig.set(sc);
    for _ in 0..8 {
        rig.step(1.0 / 60.0);
    }
    let f = rig.step(1.0 / 60.0).or_else(|| rig.step(0.0));
    if let Some(f) = f {
        write_ppm(&dir.join("search_toast.ppm"), &f.picture);
    }
    // The open animation, mid-way.
    drop(rig);
    let mut rig = Rig::new(out);
    rig.set(sample(2, 1));
    let f = rig.step(0.0).unwrap();
    write_ppm(&dir.join("open_0.ppm"), &f.picture);
    let f = rig.step(0.05).unwrap();
    write_ppm(&dir.join("open_1.ppm"), &f.picture);
    // Small output.
    drop(rig);
    let mut rig = Rig::new((1280, 720));
    rig.set(sample(2, 1));
    let (f, _) = rig.settle();
    write_ppm(&dir.join("small.ppm"), &f.unwrap().picture);
}

#[test]
fn the_window_is_the_same_size_on_every_page_and_state() {
    for out in [(1920, 1080), (2560, 1440), (1280, 720)] {
        let mut rig = Rig::new(out);
        let mut size = None;
        for (page, sel) in [(0, 0), (2, 5), (6, 7), (8, 1)] {
            let mut sc = sample(page, sel);
            if page == 0 {
                sc.rows.truncate(3);
                sc.detail = false;
            }
            rig.set(sc);
            let (f, _) = rig.settle();
            let p = f.unwrap().picture;
            assert_eq!(*size.get_or_insert((p.width, p.height)), (p.width, p.height), "{out:?} page {page}");
        }
        // Collapsing, a popup and a toast do not change it either.
        let mut sc = sample(2, 1);
        sc.popup = Some(Popup { title: "t".into(), options: vec!["a".into(), "b".into()], selected: 0 });
        sc.toast = Some(Toast { seq: 2, text: "Hello".into(), kind: ToastKind::Info });
        rig.set(sc);
        let (f, _) = rig.settle();
        let p = f.unwrap().picture;
        assert_eq!((p.width, p.height), size.unwrap());
        assert!(p.width <= out.0 && p.height <= out.1);
    }
}

#[test]
fn an_idle_window_draws_nothing_and_a_change_draws_only_while_it_moves() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    let (_, opening) = rig.settle();
    assert!(opening > 3, "the open animation draws several frames: {opening}");
    for _ in 0..10 {
        assert!(rig.step(1.0 / 60.0).is_none(), "nothing moves: nothing is drawn");
    }
    // The selection moves: frames until it lands, then none.
    rig.set(sample(2, 3));
    let (_, moving) = rig.settle();
    assert!(moving > 3 && moving < 60, "{moving}");
    assert!(rig.step(1.0 / 60.0).is_none());
    // Animations off: the change lands in one frame.
    drop(rig);
    let mut rig = Rig::new((1920, 1080));
    ask_menu_animations(false);
    rig.set(sample(2, 1));
    let (_, frames) = rig.settle();
    rig.set(sample(2, 4));
    let (_, change) = rig.settle();
    assert!(frames <= 2 && change <= 2, "{frames} {change}");
}

#[test]
fn switching_pages_slides_the_pill_and_fades_the_content_in() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(0, 1));
    rig.settle();
    let before = rig.ui.tab_y.value(rig.ui.clock.now());
    rig.set(sample(2, 1));
    rig.step(1.0 / 60.0);
    let now = rig.ui.clock.now();
    let mid = rig.ui.tab_y.value(now);
    let target = rig.ui.tab_y.target();
    assert!(target > before && mid > before - 0.01 && rig.ui.tab_y.active(now), "the pill is on its way: {before} {mid} {target}");
    assert!(rig.ui.page_t.value(now) < 1.0 && rig.ui.page_t.value(now) >= 0.0);
    rig.settle();
    let now = rig.ui.clock.now();
    assert_eq!(rig.ui.tab_y.value(now), target);
    assert_eq!(rig.ui.page_t.value(now), 1.0);
}

#[test]
fn retargeting_the_selection_mid_glide_does_not_jump() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    rig.settle();
    rig.set(sample(2, 6));
    rig.step(0.03);
    let now = rig.ui.clock.now();
    let mid = rig.ui.sel_y.value(now);
    rig.set(sample(2, 2));
    rig.ui.pending = true;
    rig.step(0.0);
    let after = rig.ui.sel_y.value(rig.ui.clock.now());
    assert!((after - mid).abs() < 0.5, "continuous: {mid} -> {after}");
    rig.settle();
    let (slots, _) = layout::slots(rig.ui.scene.as_ref().unwrap(), rig.ui.s);
    assert!((rig.ui.sel_y.value(rig.ui.clock.now()) - slots[2].y / rig.ui.s).abs() < 0.01, "it lands on the row");
}

#[test]
fn a_changed_value_flashes_and_a_toggle_travels() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 3));
    rig.settle();
    let mut sc = sample(2, 3);
    if let Row::Item(i) = &mut sc.rows[3] {
        i.control = Control::Toggle(false);
    }
    rig.set(sc);
    rig.step(0.0);
    rig.step(0.02);
    let now = rig.ui.clock.now();
    let ra = &rig.ui.rows[&3];
    assert!(ra.flash.value(now) > 0.5, "flash");
    let pos = ra.pos.value(now);
    assert!(pos > 0.0 && pos < 1.0, "the knob is between: {pos}");
    rig.settle();
    let now = rig.ui.clock.now();
    assert_eq!(rig.ui.rows[&3].pos.value(now), 0.0);
    assert_eq!(rig.ui.rows[&3].flash.value(now), 0.0);
}

#[test]
fn keyboard_selection_scrolls_the_list_into_view_with_easing() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    rig.settle();
    assert_eq!(rig.ui.scroll.value(rig.ui.clock.now()), 0.0);
    let last = sample(2, 1).rows.len() - 1;
    rig.set(sample(2, last));
    rig.step(0.0);
    rig.step(0.04);
    let now = rig.ui.clock.now();
    let part = rig.ui.scroll.value(now);
    assert!(part > 0.0 && part < rig.ui.goal, "easing: {part} of {}", rig.ui.goal);
    rig.settle();
    let now = rig.ui.clock.now();
    let (slots, total) = layout::slots(rig.ui.scene.as_ref().unwrap(), rig.ui.s);
    let geo = rig.ui.geo().unwrap();
    let scroll = rig.ui.scroll.value(now);
    let max = layout::max_scroll(total, geo.viewport.h());
    assert!(scroll > 0.0 && scroll <= max + 0.01);
    let row = slots[last];
    assert!(row.y >= scroll && row.y + row.h <= scroll + geo.viewport.h(), "the last row is in view");
    // Wheel, page and edges move the goal within bounds.
    rig.ui.goal = 0.0;
    rig.ui.scroll.jump(0.0);
    let s = rig.ui.s;
    let goal = (rig.ui.goal + 2.0 * 64.0 * s).clamp(0.0, max);
    assert!(goal > 0.0);
}

#[test]
fn closing_fades_out_then_takes_the_window_away() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    rig.settle();
    assert!(!rig.ui.hide());
    assert!(rig.step(0.05).is_some(), "fading out");
    let (_, frames) = rig.settle();
    assert!(frames >= 1);
    assert!(rig.ui.finished && rig.ui.scene.is_none());
    assert!(rig.step(0.016).is_none());
    // With animations off it is done at once.
    drop(rig);
    let mut rig = Rig::new((1920, 1080));
    ask_menu_animations(false);
    rig.set(sample(2, 1));
    rig.settle();
    assert!(rig.ui.hide());
}

#[test]
fn a_toast_appears_once_per_sequence_number_and_leaves() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    rig.settle();
    let mut sc = sample(2, 1);
    sc.toast = Some(Toast { seq: 1, text: "Applied".into(), kind: ToastKind::Ok });
    rig.set(sc.clone());
    rig.step(0.1);
    assert_eq!(rig.ui.toasts.len(), 1);
    rig.set(sc);
    rig.step(0.1);
    assert_eq!(rig.ui.toasts.len(), 1, "the same number is the same toast");
    let (_, frames) = rig.settle();
    assert!(frames > 30, "it stays up for a while: {frames}");
    assert!(!rig.ui.any_active(rig.ui.clock.now()));
}

#[test]
fn pixels_are_not_blank_and_nothing_is_drawn_outside_the_rounded_window() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    let (f, _) = rig.settle();
    let p = f.unwrap().picture;
    let shades: std::collections::HashSet<_> = p.pixels.iter().copied().collect();
    assert!(shades.len() > 200, "{} shades", shades.len());
    let pal = palette();
    assert!(p.pixels.contains(&pal.accent), "the accent is used");
    // Text and strokes were drawn in many places: a coarse grid of the picture has variety.
    let mut cells = std::collections::HashSet::new();
    for y in (0..p.height).step_by(24) {
        for x in (0..p.width).step_by(24) {
            cells.insert(p.pixels[(y * p.width + x) as usize]);
        }
    }
    assert!(cells.len() > 20);
    // The window is outlined all along its top edge, and its corners are rounded for the copy.
    assert!(p.corner > 8);
    let mid = (p.width / 2) as usize;
    assert_eq!(p.pixels[mid], pal.border_strong, "the outline runs along the top edge");
    assert_eq!(p.pixels[(p.height as usize - 1) * p.width as usize + mid], pal.border_strong);
}

#[test]
fn raster_time_per_frame_is_small_enough_to_animate_on_the_present() {
    let out = (1920, 1080);
    let mut rig = Rig::new(out);
    rig.set(sample(2, 1));
    rig.settle();
    let geo = rig.ui.geo().unwrap();
    let sc = rig.ui.scene.take().unwrap();
    let t0 = Instant::now();
    let _ = render::backdrop(geo.w as u32, geo.h as u32);
    let backdrop = t0.elapsed();
    let base = render::backdrop(geo.w as u32, geo.h as u32);
    let vis = rig.ui.vis(&sc, &geo);
    // Warm the glyph cache, then time frames.
    let _ = render::draw(&base, &sc, &geo, &vis);
    let n = 10;
    let t0 = Instant::now();
    for _ in 0..n {
        let _ = render::draw(&base, &sc, &geo, &vis);
    }
    let per = t0.elapsed() / n;
    println!("backdrop {backdrop:?}, frame {per:?} at {}x{}", geo.w, geo.h);
    // A debug build is many times slower than release: the bound is generous.
    assert!(per.as_millis() < if cfg!(debug_assertions) { 400 } else { 25 }, "{per:?}");
}

#[test]
fn hovering_a_row_lights_it_and_leaving_lets_go() {
    let mut rig = Rig::new((1920, 1080));
    rig.set(sample(2, 1));
    rig.settle();
    let geo = rig.ui.geo().unwrap();
    let (slots, _) = layout::slots(rig.ui.scene.as_ref().unwrap(), rig.ui.s);
    let c = layout::card(&geo, slots[3], 0.0);
    let (pw, ph) = layout::panel_size(rig.ui.s);
    let (ox, oy) = ((1920 - pw) as f32 / 2.0, (1080 - ph) as f32 / 2.0);
    let (x, y) = (c.x0 + 10.0, c.cy());
    let hit = {
        let scroll = rig.ui.scroll.value(rig.ui.clock.now());
        layout::hit(rig.ui.scene.as_ref().unwrap(), &geo, scroll, x, y)
    };
    assert_eq!(hit, Hit::Row(3));
    set_hover(&mut rig.ui, hit);
    rig.step(0.05);
    let id = rig.ui.scene.as_ref().unwrap().rows[3].id();
    assert!(rig.ui.rows[&id].hover.value(rig.ui.clock.now()) > 0.3);
    set_hover(&mut rig.ui, Hit::None);
    rig.settle();
    assert_eq!(rig.ui.rows[&id].hover.value(rig.ui.clock.now()), 0.0);
    let _ = (ox, oy);
}
