//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab, the page keys and typing (a search), or by the
//! mouse (`pointer`). `crate::modules::gameinput` gives the buttons held at
//! each of its polls. While it is open, and until everything is let go after
//! it closes, the title is given no pad or keyboard input.
//!
//! This is the menu's logic only. It describes the window as a
//! [`larp_gpu::overlay::ui::Scene`] (`scene`) and the renderer there draws it,
//! at a fixed size, and animates what changes.

mod entries;
mod fov;
mod pointer;
mod scene;

use std::cell::Cell;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

use larp_game::settings::{Target, When};
use larp_gpu::overlay;
use larp_gpu::overlay::ui::ToastKind;

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use self::entries::{Entry, Kind, SEARCH_PAGE, entries, kind_of, section_of, selectable, step_cursor, toggle_pick};
use super::{Opt, Pick, QUEUED, State, save_choice, state};

/// The menu's actions, as bits of what is held.
pub const UP: u32 = 1;
pub const DOWN: u32 = 2;
pub const LEFT: u32 = 4;
pub const RIGHT: u32 = 8;
pub const CONFIRM: u32 = 0x10;
pub const BACK: u32 = 0x20;
pub const PREV_PAGE: u32 = 0x40;
pub const NEXT_PAGE: u32 = 0x80;
pub const TOGGLE: u32 = 0x100;
/// F7 switches the `first_person` option even when the menu is closed.
pub const FIRST_PERSON: u32 = 0x200;
/// The pad's triggers: the list scrolls a page up or down.
pub const SCROLL_UP: u32 = 0x400;
pub const SCROLL_DOWN: u32 = 0x800;

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// The live figures are handed to the window anew this often.
const REFRESH_EVERY: Duration = Duration::from_millis(500);
/// A value changed with Left and Right is saved when it has rested this long.
const SETTLE: Duration = Duration::from_millis(450);
/// Samples of the frame-rate graph.
const HISTORY: usize = 90;
/// Rows the page keys move the cursor by.
const PAGE_STEP: usize = 8;

/// Wheel movement since the last poll, in 1/120 notches (see [`wheel`]).
static WHEEL: AtomicI32 = AtomicI32::new(0);

/// The mouse wheel turned by `delta` (a WM_MOUSEWHEEL's, 120 a notch, up
/// positive) while the menu is open: the list scrolls at the next poll.
pub fn wheel(delta: i32) {
    WHEEL.fetch_add(delta, Ordering::AcqRel);
}

/// The tabs, in page order: settings by category, then the controls.
const PAGE_NAMES: [&str; PAGE_COUNT] =
    ["Display", "Upscale", "Light", "World", "Effects", "Presets", "Controller", "Keyboard", "Performance", "Info"];
/// One line under the title of each page.
const PAGE_ABOUT: [&str; PAGE_COUNT] = [
    "Resolution, window, frame rate, view and the menu itself.",
    "Upscaling, frame generation and latency.",
    "Shadows, ray tracing, lighting and reflections.",
    "Draw distance, crowds, textures and water.",
    "Post effects, particles, hair and surfaces.",
    "One-step setups; pick one to see what it changes.",
    "Mouse, driving and prompt settings.",
    "Rebind any key or mouse button; changes apply at once.",
    "Live frame rate and memory, and the settings that move them most.",
    "Files, hotkeys and how to use this menu.",
];
const PRESETS_PAGE: usize = 5;
const CONTROLS_PAGE: usize = 6;
const KEYBINDS_PAGE: usize = 7;
const PERF_PAGE: usize = 8;
const INFO_PAGE: usize = 9;
const PAGE_COUNT: usize = 10;


/// A ready-made set of choices, by the settings' keys and choice texts.
/// Keys or texts a build does not have are left out when it is applied.
struct Preset {
    name: &'static str,
    about: &'static str,
    set: &'static [(&'static str, &'static str)],
}

/// Presets change only the options that matter most for stability and
/// speed; everything else stays as the player set it.
const PRESETS: [Preset; 4] = [
    Preset {
        name: "Stability",
        about: "Fewest visual glitches and crashes: DLSS Quality, no frame generation, local RT shadows low.",
        set: &[
            ("upscaler", "dlss"),
            ("upscaler_mode", "quality"),
            ("frame_generation", "off"),
            ("ray_reconstruction", "off"),
            ("reflex", "on"),
            ("rt_local_shadows", "low"),
            ("rt_dynamic_shadows", "off"),
        ],
    },
    Preset {
        name: "Balanced",
        about: "Smooth everyday play: DLSS Quality, 2x frame generation, Reflex on, local RT shadows low.",
        set: &[
            ("upscaler", "dlss"),
            ("upscaler_mode", "quality"),
            ("frame_generation", "2x"),
            ("reflex", "on"),
            ("rt_local_shadows", "low"),
            ("texture_detail", "full"),
        ],
    },
    Preset {
        name: "Quality",
        about: "Sharpest picture: DLAA (native), no frame generation, full textures, high sun shadows.",
        set: &[
            ("upscaler", "dlss"),
            ("upscaler_mode", "native"),
            ("frame_generation", "off"),
            ("reflex", "on"),
            ("texture_detail", "full"),
            ("rt_directional_shadows", "high"),
            ("rt_local_shadows", "low"),
        ],
    },
    Preset {
        name: "40 fps target",
        about: "Experimental: aims for 40 fps with ray tracing on. Not yet measured; tune from here.",
        set: &[
            ("frame_rate", "40"),
            ("upscaler", "dlss"),
            ("upscaler_mode", "balanced"),
            ("frame_generation", "off"),
            ("reflex", "boost"),
            ("rt_local_shadows", "low"),
            ("texture_detail", "full"),
        ],
    },
];

/// What applying `preset` would change: the option, the choice and the
/// option's present text. Options fixed by the environment, missing ones and
/// ones already set are left out.
fn preset_changes(s: &State, preset: &Preset) -> Vec<(usize, usize, String)> {
    let mut out = Vec::new();
    for &(key, text) in preset.set {
        let Some(o) = s.opts.iter().position(|o| o.def.key == key) else { continue };
        let opt = &s.opts[o];
        if opt.env.is_some() || opt.def.at_launch() {
            continue;
        }
        let Some(choice) = opt.def.choices.iter().position(|c| c.text == text) else { continue };
        if opt.wanted == Some(choice) {
            continue;
        }
        out.push((o, choice, opt.text(opt.wanted).to_owned()));
    }
    out
}

/// The tab a setting is shown on, by its key. Anything not named here is a
/// world option (the largest group), so a new setting always has a place.
pub(super) fn category(key: &str) -> usize {
    match key {
        "resolution" | "display_mode" | "hdr" | "frame_rate" | "desired_fps" | "sync_interval"
        | "panel_scale" | "skip_intro" | "menu_animations" | "menu_scale" | "menu_fps" | "menu_opacity" | "gamma" | "scaling_mode" | "first_person" | "first_person_fov" | "map_msaa"
        | "graphics_quality_preset" | "async_compute_enabled" | "transfer_queues_enabled" => 0,
        "ray_reconstruction" | "frame_generation" | "frame_generator" | "reflex" | "frame_warp" | "taa"
        | "sharpen_intensity" | "vrs_enabled" | "manual_mip_bias" => 1,
        k if k.starts_with("upscaler") => 1,
        "lighting_quality" | "global_illumination_quality" | "bvh_quality" | "ssro_sample_count"
        | "reflection_quality" | "mirror_quality" | "timecycle_quality" | "water_lighting_quality" => 2,
        k if k.starts_with("rt_") || k.starts_with("volumetrics") || k.starts_with("water_reflection") => 2,
        k if k.contains("shadow") => 2,
        "depth_of_field" | "vignette" | "aim_vignette" | "dark_edges" | "heat_haze" | "particle_quality"
        | "fur_display_quality" | "subsurface_scatter_quality" | "alpha_transmission" | "pom_quality"
        | "tessellation" | "deepsurface_quality" | "damage_models_enabled" => 4,
        k if k.starts_with("motion_blur") || k.starts_with("hair_") || k.starts_with("lens_flares") => 4,
        _ => 3,
    }
}

const AIM_SENS_STEPS: &[f32] = &[
    0.0004, 0.0006, 0.0008, 0.0010, 0.0012, 0.0015, 0.0018, 0.0022, 0.0026, 0.0030, 0.0040, 0.0050,
    0.0060,
];

const CONTEXT_SENS_STEPS: &[f32] = &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0];
const STICK_SENS_STEPS: &[f32] = &[0.045, 0.075, 0.100, 0.135, 0.175, 0.220, 0.280, 0.350];

#[derive(Clone, Copy, Debug, PartialEq)]
enum ControlRow {
    AimSensitivity,
    StickSensitivity,
    InvertY,
    SprintMode,
    KeyboardDriving,
    VehicleAutoCenter,
    NativeActions,
    WheelWeaponSwitch,
    PromptStyle,
    FollowLayout,
    VehicleSensitivity,
    ZoomSensitivity,
    Bind(usize),
    ResetDefaults,
}

/// The groups the keybinds are listed in, in order, with each control's group.
const BIND_GROUPS: [(&str, &[&str]); 6] = [
    ("On foot", &["MoveUp", "MoveDown", "MoveLeft", "MoveRight", "Sprint", "A", "X", "LS", "RS", "Focus"]),
    ("Combat", &["RT", "LT", "B", "RB", "LB", "QuickThrow", "SwitchShoulder", "Dive"]),
    ("Vehicle", &["Y", "Horn", "Handbrake", "Headlights", "VehicleAim"]),
    ("Aircraft", &["AircraftYawLeft", "AircraftYawRight", "AircraftPitchForward", "AircraftPitchBack", "AircraftGear"]),
    ("Interface", &["Menu", "View", "DpadUp", "DpadDown", "DpadLeft", "DpadRight"]),
    ("Minigame", &["RightStickMouse", "LookUp", "LookDown", "LookLeft", "LookRight"]),
];

fn bind_group(key: &str) -> &'static str {
    BIND_GROUPS.iter().find(|(_, keys)| keys.contains(&key)).map_or("Other", |(name, _)| name)
}

/// The rows of the Controls tab (settings) or the Keybinds tab (bindings,
/// by group).
fn control_rows(page: usize) -> Vec<ControlRow> {
    if page == KEYBINDS_PAGE {
        let mut rows = Vec::new();
        let names = BIND_GROUPS.iter().map(|g| g.0).chain(["Other"]);
        for name in names {
            rows.extend((0..mnk::CONTROLS.len()).filter(|&i| bind_group(mnk::CONTROLS[i].key) == name).map(ControlRow::Bind));
        }
        rows.push(ControlRow::ResetDefaults);
        return rows;
    }
    vec![
        ControlRow::AimSensitivity,
        ControlRow::StickSensitivity,
        ControlRow::InvertY,
        ControlRow::SprintMode,
        ControlRow::KeyboardDriving,
        ControlRow::VehicleAutoCenter,
        ControlRow::NativeActions,
        ControlRow::WheelWeaponSwitch,
        ControlRow::PromptStyle,
        ControlRow::FollowLayout,
        ControlRow::VehicleSensitivity,
        ControlRow::ZoomSensitivity,
    ]
}

fn nearest_idx(steps: &[f32], cur: f32) -> usize {
    steps
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (*a - cur).abs().total_cmp(&(*b - cur).abs()))
        .map_or(0, |(i, _)| i)
}

#[derive(Clone, Copy, Debug)]
struct Rebind {
    control_idx: usize,
    /// Wait for the Enter/A press that started rebinding to be released first.
    wait_release: bool,
}

#[derive(Default)]
pub(super) struct Menu {
    open: bool,
    page: usize,
    /// Per page (and the search results last): the entry the cursor is on.
    cursor: [usize; PAGE_COUNT + 1],
    /// A value being chosen: its index in the option's picks (0 the default
    /// on settings pages), the entry it is for, whether it is picked from a
    /// popup (else it is saved once `settle` has passed or Enter is pressed).
    edit: Option<usize>,
    edit_on: Option<Entry>,
    popup: bool,
    settle: Option<Instant>,
    /// While listening for a key or Mouse1..Mouse5 click to rebind.
    rebind: Option<Rebind>,
    /// Swallow keys until all keys are released after a rebind finishes.
    rebind_swallow: bool,
    /// What was held at the last poll.
    held: u32,
    /// The direction repeating and when it repeats next.
    repeat: Option<(u32, Instant)>,
    /// Closed, and the title gets nothing until all is let go.
    swallow: bool,
    /// A line to tell the player: shown as a notice at the next draw.
    note: Option<String>,
    /// When the window was last given its live figures.
    refreshed: Option<Instant>,
    /// The search: what is typed, and whether the field has the keys.
    search: String,
    search_focus: bool,
    /// Folded sections, by page and title.
    collapsed: Vec<(usize, &'static str)>,
    /// Set while a list is made with every section open (for counting).
    unfold: Cell<bool>,
    /// Shown frames a second, sampled each refresh.
    history: VecDeque<f32>,
    /// The keyboard keys held at the last poll.
    vks: Vec<u8>,
    /// The notice on view: its number, text and kind.
    toast: Option<(u64, String, ToastKind)>,
    toast_seq: u64,
    pointer: pointer::Pointer,
}

/// The options of settings page `page`, by index into the state's: not one given
/// at the launch alone.
fn on_page(s: &State, page: usize) -> Vec<usize> {
    (0..s.opts.len())
        .filter(|&i| category(s.opts[i].def.key) == page && !s.opts[i].def.at_launch() && !s.opts[i].def.ini_only())
        .collect()
}

fn index(pick: Pick) -> usize {
    pick.map_or(0, |i| i + 1)
}

fn pick(index: usize) -> Pick {
    index.checked_sub(1)
}

/// Hide Native when the active profile, output or backend cannot use it.
/// Recheck on confirmation too, in case the backend changed while editing.
fn hidden(def: &larp_game::settings::Setting, index: usize) -> bool {
    matches!(def.target, Target::UpscalerScale)
        && pick(index).is_some_and(|i| def.choices[i].value == 1.0)
        && !larp_gpu::dlss::native_available()
}

/// The next choice from `from` by `step` (1 or `n - 1`) of `n`, past those
/// the menu leaves out.
fn step_choice(def: &larp_game::settings::Setting, from: usize, step: usize, n: usize) -> usize {
    let mut at = from;
    for _ in 0..n {
        at = (at + step) % n;
        if !hidden(def, at) {
            break;
        }
    }
    at
}

/// The page whose list is on view: the search's while something is typed.
fn view_page(s: &State) -> usize {
    if s.menu.search.trim().is_empty() { s.menu.page } else { SEARCH_PAGE }
}

/// The page on view, its list and the cursor settled on a selectable entry.
fn view(s: &State) -> (usize, Vec<Entry>, usize) {
    let page = view_page(s);
    let list = entries(s, page);
    let mut at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    if !selectable(&list, at) {
        at = step_cursor(&list, at, 1);
    }
    (page, list, at)
}

/// Puts the cursor on option `key` (on its page), for tests elsewhere.
#[cfg(test)]
pub(super) fn focus(s: &mut State, key: &str) {
    let Some(o) = s.opts.iter().position(|o| o.def.key == key) else { return };
    let page = if s.opts.iter().any(|o| category(o.def.key) == s.menu.page && !o.def.at_launch()) && category(key) == s.menu.page { s.menu.page } else { category(key) };
    s.menu.page = page;
    if let Some(at) = entries(s, page).iter().position(|e| *e == Entry::Opt(o)) {
        s.menu.cursor[page] = at;
    }
}

/// The menu's share of a poll of the input (without raw keyboard keys).
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding
/// and typing in the search). Returns true if the title is to get no input
/// from this poll.
pub fn input_with_keys(held: u32, anything: bool, raw_vks: &[u8]) -> bool {
    let mut guard = state();
    let Some(s) = guard.as_mut() else {
        return false;
    };

    // While listening for a rebind, capture the next keyboard key or Mouse1..Mouse5 click.
    if s.menu.open
        && let Some(mut rb) = s.menu.rebind
    {
        if rb.wait_release {
            mnk::set_capturing_rebind(false);
            let _ = mnk::take_rebind_mouse_vk();
            if (held & CONFIRM) == 0 && raw_vks.is_empty() {
                rb.wait_release = false;
                s.menu.rebind = Some(rb);
                mnk::set_capturing_rebind(true);
            }
            s.menu.held = held;
            return true;
        }
        let is_modifier = |vk: u8| matches!(vk, 0x10..=0x12 | 0xA0..=0xA5);
        let key_vk = mnk::take_rebind_mouse_vk()
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0 && !is_modifier(vk)))
            .or_else(|| raw_vks.iter().copied().find(|&vk| vk != 0));
        if let Some(vk) = key_vk {
            mnk::set_capturing_rebind(false);
            if vk == 0x79 /* VK_F10 */ {
                close(s);
                s.menu.held = held;
                return true;
            }
            s.menu.rebind = None;
            s.menu.rebind_swallow = true;
            let meta = mnk::CONTROLS[rb.control_idx];
            if vk == 0x1B /* Esc */ {
                s.menu.note = Some("Rebind cancelled.".to_owned());
            } else if vk == 0x24 /* Home */ {
                s.menu.note = Some(match mnk::restore_binding(meta.key) {
                    Ok(_) => format!("{} back to its default: {}.", meta.label, mnk::default_binding(meta.key)),
                    Err(e) => format!("Could not restore {} ({e}).", meta.label),
                });
            } else if vk == 0x2E /* Delete */ {
                s.menu.note = Some(match mnk::set_binding(meta.key, None) {
                    Ok(path) => format!(
                        "Cleared {} (saved {}).",
                        meta.label,
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Cleared {}, could not save ({e}).", meta.label),
                });
            } else {
                let name = mnk::vk_name(vk);
                s.menu.note = Some(match mnk::set_binding(meta.key, Some(vk)) {
                    Ok(path) => format!(
                        "Bound {} -> {name} ({}).",
                        meta.label,
                        path.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not bind {} -> {name} ({e}).", meta.label),
                });
            }
            show(s);
        }
        s.menu.held = held;
        return true;
    }

    if s.menu.open && s.menu.rebind_swallow {
        let _ = mnk::take_rebind_mouse_vk();
        if raw_vks.is_empty() && held == 0 {
            s.menu.rebind_swallow = false;
        }
        s.menu.held = held;
        return true;
    }

    let pressed = held & !s.menu.held;
    s.menu.held = held;
    let fresh: Vec<u8> = raw_vks.iter().copied().filter(|vk| !s.menu.vks.contains(vk)).collect();
    s.menu.vks = raw_vks.to_vec();
    if pressed & FIRST_PERSON != 0
        && let Some(o) = s.opts.iter().position(|o| o.def.target == Target::FirstPerson)
    {
        change(s, o, Some(usize::from(!crate::firstperson::on())));
        if s.menu.open {
            show(s);
        }
    }
    if pressed & TOGGLE != 0 {
        if s.menu.open {
            close(s);
        } else {
            s.menu.open = true;
            larp_gpu::frame::set_menu_open(true);
            s.menu.swallow = false;
            s.menu.pointer = pointer::Pointer::default();
            show(s);
        }
        return true;
    }
    if !s.menu.open {
        if s.menu.swallow && anything {
            return true;
        }
        s.menu.swallow = false;
        return false;
    }
    let now = Instant::now();
    let mut act = pressed;
    // The page keys move the cursor a page; Tab and the shoulders change page.
    if fresh.iter().any(|vk| matches!(vk, 0x21 | 0x22)) {
        act &= !(PREV_PAGE | NEXT_PAGE);
    }
    match s.menu.repeat {
        _ if pressed & DIRECTIONS != 0 => {
            let d = pressed & DIRECTIONS;
            s.menu.repeat = Some((d & d.wrapping_neg(), now + REPEAT_AFTER));
        }
        Some((d, _)) if held & d == 0 => s.menu.repeat = None,
        Some((d, at)) if now >= at => {
            act |= d;
            s.menu.repeat = Some((d, now + REPEAT_EVERY));
        }
        _ => {}
    }
    let mut changed = pointer::poll(s);
    changed |= typed(s, &fresh);
    if act != 0 {
        act_on(s, act);
        changed = true;
    }
    if s.menu.open {
        changed |= settle(s, now);
        if changed || s.menu.refreshed.is_none_or(|t| t.elapsed() >= REFRESH_EVERY) {
            show(s);
        }
    }
    true
}

fn close(s: &mut State) {
    cancel_edit(s);
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    larp_gpu::frame::set_menu_open(false);
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.search_focus = false;
    s.menu.pointer = pointer::Pointer::default();
    s.menu.swallow = true;
    overlay::ui::close();
}

/// Hands the window its scene as the menu stands.
fn show(s: &mut State) {
    // A tab with nothing on it (a build or host that leaves its options
    // out) is skipped: the menu opens on the first tab that has some.
    if s.menu.page < PRESETS_PAGE && on_page(s, s.menu.page).is_empty() {
        if let Some(first) = (0..PRESETS_PAGE).find(|&p| !on_page(s, p).is_empty()) {
            s.menu.page = first;
        }
    }
    if let Some(text) = s.menu.note.take() {
        s.menu.toast_seq += 1;
        let kind = scene::toast_kind(&text);
        s.menu.toast = Some((s.menu.toast_seq, text, kind));
    }
    if s.menu.refreshed.is_none_or(|t| t.elapsed() >= REFRESH_EVERY) {
        if let Some(fps) = overlay::perf::live().fps {
            if s.menu.history.len() == HISTORY {
                s.menu.history.pop_front();
            }
            s.menu.history.push_back(fps);
        }
    }
    s.menu.refreshed = Some(Instant::now());
    overlay::ui::set_scene(scene::build(s));
}

/// Keys typed: the search, the page keys, Home and End, Space.
fn typed(s: &mut State, fresh: &[u8]) -> bool {
    if fresh.is_empty() || s.menu.rebind.is_some() || (s.menu.edit.is_some() && s.menu.popup) {
        return false;
    }
    let mut changed = false;
    for &vk in fresh {
        let letter = match vk {
            0x41..=0x5A => Some((vk as char).to_ascii_lowercase()),
            0x30..=0x39 => Some(vk as char),
            0x60..=0x69 => Some((b'0' + (vk - 0x60)) as char),
            0x20 | 0xBD | 0x6D if s.menu.search_focus => Some(if vk == 0x20 { ' ' } else { '-' }),
            _ => None,
        };
        if let Some(c) = letter {
            flush(s);
            s.menu.search.push(c);
            s.menu.search_focus = true;
            s.menu.cursor[SEARCH_PAGE] = 0;
            changed = true;
            continue;
        }
        match vk {
            0x08 if s.menu.search_focus || !s.menu.search.is_empty() => {
                s.menu.search.pop();
                s.menu.search_focus = true;
                s.menu.cursor[SEARCH_PAGE] = 0;
                changed = true;
            }
            0xBF if !s.menu.search_focus => {
                flush(s);
                s.menu.search_focus = true;
                changed = true;
            }
            0x20 => {
                let (page, list, at) = view(s);
                if let Some(name) = section_of(&list, at) {
                    flush(s);
                    toggle_fold(s, page, name);
                    changed = true;
                }
            }
            0x21 | 0x22 | 0x23 | 0x24 => {
                flush(s);
                let (page, list, at) = view(s);
                let to = match vk {
                    0x21 => walk(&list, at, false, PAGE_STEP),
                    0x22 => walk(&list, at, true, PAGE_STEP),
                    0x24 => (0..list.len()).find(|&i| selectable(&list, i)).unwrap_or(at),
                    _ => (0..list.len()).rev().find(|&i| selectable(&list, i)).unwrap_or(at),
                };
                s.menu.cursor[page] = to;
                changed = true;
            }
            _ => {}
        }
    }
    changed
}

/// `at` moved `n` selectable entries down or up, stopping at the end.
fn walk(list: &[Entry], mut at: usize, down: bool, n: usize) -> usize {
    for _ in 0..n {
        let next = if down { (at + 1..list.len()).find(|&i| selectable(list, i)) } else { (0..at).rev().find(|&i| selectable(list, i)) };
        match next {
            Some(i) => at = i,
            None => break,
        }
    }
    at
}

/// A value changed with Left and Right is saved once it has rested.
fn settle(s: &mut State, now: Instant) -> bool {
    if s.menu.popup || s.menu.settle.is_none_or(|t| now < t) {
        return false;
    }
    commit_edit(s);
    true
}

/// Saves a value still being changed, before something else is done.
fn flush(s: &mut State) {
    if s.menu.edit.is_some() && !s.menu.popup {
        commit_edit(s);
    }
}

/// Saves the value being chosen, for the entry it was begun on.
fn commit_edit(s: &mut State) {
    let (edit, on) = (s.menu.edit.take(), s.menu.edit_on.take());
    s.menu.settle = None;
    s.menu.popup = false;
    let (Some(e), Some(on)) = (edit, on) else { return };
    match on {
        Entry::Opt(o) => {
            let def = s.opts[o].def;
            if hidden(def, e) {
                fov::cancel_preview(s, o);
            } else {
                change(s, o, pick(e));
            }
        }
        Entry::Ctl(row) => apply_control_choice(s, row, e),
        _ => {}
    }
}

/// Drops the value being chosen, taking back what a preview showed.
fn cancel_edit(s: &mut State) {
    if let (Some(_), Some(Entry::Opt(o))) = (s.menu.edit, s.menu.edit_on) {
        fov::cancel_preview(s, o);
    }
    s.menu.edit = None;
    s.menu.edit_on = None;
    s.menu.popup = false;
    s.menu.settle = None;
}

/// Starts choosing `to` for `entry` with Left and Right (or the mouse).
fn begin_edit(s: &mut State, entry: Entry, to: usize, popup: bool) {
    s.menu.edit = Some(to);
    s.menu.edit_on = Some(entry);
    s.menu.popup = popup;
    s.menu.settle = (!popup).then(|| Instant::now() + SETTLE);
    if let Entry::Opt(o) = entry {
        fov::preview(s, o, to);
    }
}

fn go_page(s: &mut State, page: usize) {
    cancel_edit(s);
    s.menu.search.clear();
    s.menu.search_focus = false;
    s.menu.page = page % PAGE_COUNT;
}

/// Opens or folds the section `name` of `page`, leaving the cursor on its title.
fn toggle_fold(s: &mut State, page: usize, name: &'static str) {
    if page == SEARCH_PAGE {
        return;
    }
    match s.menu.collapsed.iter().position(|(p, n)| *p == page && *n == name) {
        Some(i) => {
            s.menu.collapsed.remove(i);
        }
        None => s.menu.collapsed.push((page, name)),
    }
    if let Some(i) = entries(s, page).iter().position(|e| *e == Entry::Header(name)) {
        s.menu.cursor[page] = i;
    }
}

/// What a Left or Right does to `entry`: `dir` is 1 or -1.
fn adjust(s: &mut State, entry: Entry, dir: i32) {
    let pending = s.menu.edit.filter(|_| s.menu.edit_on == Some(entry));
    match entry {
        Entry::Opt(o) => {
            let (def, fixed) = (s.opts[o].def, s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()));
            if let Some(var) = fixed {
                s.menu.note = Some(format!("Fixed by {var} in the environment: not changed here."));
                return;
            }
            let n = def.choices.len() + 1;
            let cur = pending.unwrap_or_else(|| index(s.opts[o].wanted));
            match kind_of(def) {
                Kind::Toggle => {
                    let on = entries::is_on(&s.opts[o], s.opts[o].wanted);
                    if on != (dir > 0) {
                        change(s, o, toggle_pick(def, dir > 0));
                    }
                }
                Kind::Choice => begin_edit(s, entry, step_choice(def, cur, if dir > 0 { 1 } else { n - 1 }, n), false),
                _ => begin_edit(s, entry, (cur as i32 + dir).clamp(0, n as i32 - 1) as usize, false),
            }
        }
        Entry::Ctl(row) => {
            let n = control_choice_count(row);
            if n == 0 {
                return;
            }
            let cur = pending.unwrap_or_else(|| control_current_idx(row));
            match entries::control_kind(row) {
                Some(Kind::Toggle) => {
                    if (cur != 0) != (dir > 0) {
                        apply_control_choice(s, row, usize::from(dir > 0));
                    }
                }
                _ => begin_edit(s, entry, (cur as i32 + dir).clamp(0, n as i32 - 1) as usize, false),
            }
        }
        _ => {}
    }
}

/// What Enter does to `entry` when no value is being chosen.
fn activate(s: &mut State, page: usize, entry: Entry) {
    match entry {
        Entry::Header(name) => toggle_fold(s, page, name),
        Entry::Opt(o) => {
            let def = s.opts[o].def;
            if let Some(var) = def.env.filter(|_| s.opts[o].env.is_some()) {
                s.menu.note = Some(format!("Fixed by {var} in the environment: not changed here."));
                return;
            }
            let current = index(s.opts[o].wanted);
            match kind_of(def) {
                Kind::Toggle => {
                    let on = entries::is_on(&s.opts[o], s.opts[o].wanted);
                    change(s, o, toggle_pick(def, !on));
                }
                Kind::Segmented => change(s, o, pick(step_choice(def, current, 1, def.choices.len() + 1))),
                Kind::Slider => {}
                Kind::Choice => {
                    // A saved Native may have come from a different profile.
                    // Open on the effective choice without overwriting the file.
                    let at = if hidden(def, current) {
                        index(def.choices.iter().position(|c| c.text == "quality"))
                    } else {
                        current
                    };
                    begin_edit(s, entry, at, true);
                }
            }
        }
        Entry::Ctl(row) => {
            if !mnk::enabled() {
                s.menu.note = Some("Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).".to_owned());
                return;
            }
            match row {
                ControlRow::Bind(i) => s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true }),
                ControlRow::ResetDefaults => {
                    s.menu.note = Some(match mnk::reset_defaults() {
                        Ok(p) => format!("Reset controls to defaults ({}).", p.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")),
                        Err(e) => format!("Could not reset bindings.ini ({e})."),
                    });
                }
                _ => {
                    let n = control_choice_count(row);
                    match entries::control_kind(row) {
                        Some(Kind::Toggle) => apply_control_choice(s, row, usize::from(control_current_idx(row) == 0)),
                        Some(Kind::Segmented) if n > 0 => apply_control_choice(s, row, (control_current_idx(row) + 1) % n),
                        _ => {}
                    }
                }
            }
        }
        Entry::Preset(i) => apply_preset(s, i),
        Entry::Info(_) => {}
    }
}

fn apply_preset(s: &mut State, i: usize) {
    let preset = &PRESETS[i];
    let changes = preset_changes(s, preset);
    let n = changes.len();
    for (o, choice, _) in changes {
        change(s, o, Some(choice));
    }
    s.menu.note = Some(if n == 0 {
        format!("{} was already set.", preset.name)
    } else {
        format!("Applied {}: {n} settings changed.", preset.name)
    });
}

/// One step of the menu: the actions `act` newly pressed (or repeating).
fn act_on(s: &mut State, act: u32) {
    // A value being picked from a popup takes the keys.
    if let (Some(e), Some(on), true) = (s.menu.edit, s.menu.edit_on, s.menu.popup) {
        let Entry::Opt(o) = on else {
            cancel_edit(s);
            return;
        };
        let def = s.opts[o].def;
        let n = def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some(step_choice(def, e, n - 1, n));
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some(step_choice(def, e, 1, n));
        } else if act & CONFIRM != 0 {
            commit_edit(s);
        } else if act & BACK != 0 {
            cancel_edit(s);
        }
        return;
    }
    // A value being changed in place: Left and Right go on, Enter saves, Esc
    // takes it back, anything else saves it first.
    if s.menu.edit.is_some() {
        if act & BACK != 0 {
            cancel_edit(s);
            return;
        }
        if act & CONFIRM != 0 {
            commit_edit(s);
            return;
        }
        if act & (LEFT | RIGHT) != 0 {
            if let Some(entry) = s.menu.edit_on {
                adjust(s, entry, if act & RIGHT != 0 { 1 } else { -1 });
            }
            return;
        }
        commit_edit(s);
    }

    let (page, list, at) = view(s);
    let entry = list.get(at).copied();
    if s.menu.search_focus {
        if act & BACK != 0 {
            s.menu.search.clear();
            s.menu.search_focus = false;
        } else if act & CONFIRM != 0 {
            s.menu.search_focus = false;
        } else if act & (UP | DOWN) != 0 {
            s.menu.cursor[page] = step_cursor(&list, at, if act & UP != 0 { -1 } else { 1 });
        } else if act & (PREV_PAGE | NEXT_PAGE) != 0 {
            let to = if act & PREV_PAGE != 0 { s.menu.page + PAGE_COUNT - 1 } else { s.menu.page + 1 };
            go_page(s, to);
        }
        return;
    }
    if act & (SCROLL_UP | SCROLL_DOWN) != 0 {
        s.menu.cursor[page] = walk(&list, at, act & SCROLL_DOWN != 0, PAGE_STEP);
    } else if act & UP != 0 {
        s.menu.cursor[page] = step_cursor(&list, at, -1);
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = step_cursor(&list, at, 1);
    } else if act & PREV_PAGE != 0 {
        go_page(s, s.menu.page + PAGE_COUNT - 1);
    } else if act & NEXT_PAGE != 0 {
        go_page(s, s.menu.page + 1);
    } else if act & (LEFT | RIGHT) != 0 {
        if let Some(entry) = entry {
            adjust(s, entry, if act & RIGHT != 0 { 1 } else { -1 });
        }
    } else if act & CONFIRM != 0 {
        if let Some(entry) = entry {
            activate(s, page, entry);
        }
    } else if act & BACK != 0 {
        if s.menu.search.is_empty() {
            close(s);
        } else {
            s.menu.search.clear();
        }
    }
}

fn control_choice_count(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => AIM_SENS_STEPS.len(),
        ControlRow::StickSensitivity => STICK_SENS_STEPS.len(),
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::FollowLayout
        | ControlRow::WheelWeaponSwitch => 2,
        ControlRow::SprintMode => mnk::SprintMode::ALL.len(),
        ControlRow::VehicleSensitivity | ControlRow::ZoomSensitivity => CONTEXT_SENS_STEPS.len(),
        ControlRow::VehicleAutoCenter => 3,
        ControlRow::PromptStyle => mnk::PromptMode::ALL.len(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_current_idx(row: ControlRow) -> usize {
    match row {
        ControlRow::AimSensitivity => nearest_idx(AIM_SENS_STEPS, mnk::aim_sensitivity()),
        ControlRow::StickSensitivity => nearest_idx(STICK_SENS_STEPS, mnk::stick_sensitivity()),
        ControlRow::InvertY => usize::from(mnk::invert_y()),
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .iter()
            .position(|&m| m == mnk::sprint_mode())
            .unwrap_or(0),
        ControlRow::KeyboardDriving => usize::from(mnk::keyboard_driving_setting()),
        ControlRow::VehicleAutoCenter => match mnk::vehicle_auto_center_mode() {
            AutoCenterMode::Off => 0,
            AutoCenterMode::Auto => 1,
            AutoCenterMode::On => 2,
        },
        ControlRow::NativeActions => usize::from(mnk::native_actions_enabled()),
        ControlRow::FollowLayout => usize::from(mnk::follow_controller_layout()),
        ControlRow::VehicleSensitivity => nearest_idx(CONTEXT_SENS_STEPS, mnk::vehicle_sensitivity()),
        ControlRow::ZoomSensitivity => nearest_idx(CONTEXT_SENS_STEPS, mnk::zoom_sensitivity()),
        ControlRow::WheelWeaponSwitch => usize::from(mnk::wheel_weapon_switch_enabled()),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .iter()
            .position(|&m| m == mnk::prompt_mode())
            .unwrap_or(0),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => 0,
    }
}

fn control_choice_text(row: ControlRow, idx: usize) -> String {
    match row {
        ControlRow::AimSensitivity => {
            format!("{:.4}", AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)])
        }
        ControlRow::StickSensitivity => {
            format!("{:.3}", STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)])
        }
        ControlRow::VehicleSensitivity | ControlRow::ZoomSensitivity => {
            format!("{:.2}x", CONTEXT_SENS_STEPS[idx.min(CONTEXT_SENS_STEPS.len() - 1)])
        }
        ControlRow::InvertY
        | ControlRow::KeyboardDriving
        | ControlRow::NativeActions
        | ControlRow::FollowLayout
        | ControlRow::WheelWeaponSwitch => {
            if idx != 0 { "on" } else { "off" }.to_owned()
        }
        ControlRow::SprintMode => mnk::SprintMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::VehicleAutoCenter => match idx {
            0 => "off",
            1 => "auto (1.5s)",
            _ => "on",
        }
        .to_owned(),
        ControlRow::PromptStyle => mnk::PromptMode::ALL
            .get(idx)
            .copied()
            .unwrap_or_default()
            .as_str()
            .to_owned(),
        ControlRow::Bind(_) | ControlRow::ResetDefaults => String::new(),
    }
}

fn apply_control_choice(s: &mut State, row: ControlRow, idx: usize) {
    let file_label = |p: &std::path::Path| {
        p.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("bindings.ini")
            .to_owned()
    };
    let res = match row {
        ControlRow::AimSensitivity => {
            let v = AIM_SENS_STEPS[idx.min(AIM_SENS_STEPS.len() - 1)];
            mnk::set_aim_sensitivity(v).map(|p| format!("AimSensitivity -> {v:.4} ({})", file_label(&p)))
        }
        ControlRow::StickSensitivity => {
            let v = STICK_SENS_STEPS[idx.min(STICK_SENS_STEPS.len() - 1)];
            mnk::set_stick_sensitivity(v).map(|p| format!("Sensitivity -> {v:.3} ({})", file_label(&p)))
        }
        ControlRow::InvertY => {
            let on = idx != 0;
            mnk::set_invert_y(on).map(|p| {
                format!("InvertY -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::SprintMode => {
            let mode = mnk::SprintMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_sprint_mode(mode)
                .map(|p| format!("SprintMode -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::KeyboardDriving => {
            let on = idx != 0;
            mnk::set_keyboard_driving(on).map(|p| {
                format!("KeyboardDriving -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::VehicleAutoCenter => {
            let mode = match idx {
                0 => AutoCenterMode::Off,
                1 => AutoCenterMode::Auto,
                _ => AutoCenterMode::On,
            };
            mnk::set_vehicle_auto_center_mode(mode)
                .map(|p| format!("VehicleAutoCenter -> {} ({})", mode.as_str(), file_label(&p)))
        }
        ControlRow::NativeActions => {
            let on = idx != 0;
            mnk::set_native_actions_enabled(on).map(|p| {
                format!("NativeActions -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::WheelWeaponSwitch => {
            let on = idx != 0;
            mnk::set_wheel_weapon_switch_enabled(on).map(|p| {
                format!(
                    "WheelWeaponSwitch -> {} ({})",
                    if on { "on" } else { "off" },
                    file_label(&p)
                )
            })
        }
        ControlRow::FollowLayout => {
            let on = idx != 0;
            mnk::set_follow_controller_layout(on).map(|p| {
                format!("FollowControllerLayout -> {} ({})", if on { "on" } else { "off" }, file_label(&p))
            })
        }
        ControlRow::VehicleSensitivity => {
            let v = CONTEXT_SENS_STEPS[idx.min(CONTEXT_SENS_STEPS.len() - 1)];
            mnk::set_vehicle_sensitivity(v).map(|p| format!("VehicleSensitivity -> {v:.2}x ({})", file_label(&p)))
        }
        ControlRow::ZoomSensitivity => {
            let v = CONTEXT_SENS_STEPS[idx.min(CONTEXT_SENS_STEPS.len() - 1)];
            mnk::set_zoom_sensitivity(v).map(|p| format!("ZoomSensitivity -> {v:.2}x ({})", file_label(&p)))
        }
        ControlRow::PromptStyle => {
            let mode = mnk::PromptMode::ALL.get(idx).copied().unwrap_or_default();
            mnk::set_prompt_mode(mode).map(|p| {
                format!("Prompts -> {} (next start, {})", mode.as_str(), file_label(&p))
            })
        }
        ControlRow::Bind(_) | ControlRow::ResetDefaults => return,
    };
    s.menu.note = Some(match res {
        Ok(msg) => msg,
        Err(e) => format!("Could not save bindings.ini ({e})."),
    });
}

/// The file's value of option `o` becomes `to`: written to the file at
/// once, and given to the title at once or at the next start.
fn change(s: &mut State, o: usize, to: Pick) {
    let opt = &mut s.opts[o];
    if opt.wanted == to {
        return;
    }
    let (was, def) = (opt.text(opt.wanted), opt.def);
    let text = to.map_or("default", |i| def.choices[i].text);
    if let Err(e) = save_choice(&s.path, &mut s.file, def, text) {
        // The FOV slider previews before confirmation. All other choices
        // remain unapplied until the save succeeds, so retry stays possible.
        if def.target == Target::FirstPersonFov {
            super::ours(def.target, opt.written());
        }
        s.menu.note = Some("Could not save settings.ini. Check file access and try again.".into());
        tracing::warn!(path = %s.path.display(), %e, "settings: menu choice not saved");
        return;
    }
    opt.wanted = to;
    let saved = format!("written to {}", s.path.display());
    let when = match opt.when(s.live) {
        w @ (When::Now | When::Reset) if !def.target.in_block() => {
            opt.running = to;
            super::ours(def.target, to.map(|i| def.choices[i].value));
            if w == When::Now { "at once, by the layer" } else { "at the title's frame reset, which the layer asks for" }
                .to_owned()
        }
        w @ (When::Now | When::Reset) => {
            opt.queued = Some(to);
            QUEUED.store(true, std::sync::atomic::Ordering::Release);
            if w == When::Now { "at once" } else { "at once, by the title's frame reset" }.to_owned()
        }
        When::Start(why) => format!("at the next start ({why})"),
    };
    println!(
        "settings       menu: {} {} -> {}, {when}; {saved}",
        def.key,
        was,
        opt.text(to)
    );
    let now = opt.text(to);
    s.menu.note = Some(match opt.when(s.live) {
        When::Start(_) => format!("{}: {now}. Takes effect at the next launch.", def.label),
        _ => format!("{}: {now} (applied).", def.label),
    });
}

fn control_row_view(r: ControlRow) -> (&'static str, String, &'static str, &'static str) {
    match r {
        ControlRow::AimSensitivity => (
            "Aim sensitivity",
            format!("{:.4}", mnk::aim_sensitivity()),
            "now",
            "1:1 native mouse sensitivity (rad/count). Hotkeys: [ / ] adjust live.",
        ),
        ControlRow::StickSensitivity => (
            "Stick sensitivity",
            format!("{:.3}", mnk::stick_sensitivity()),
            "now",
            "Mouse-to-right-stick speed (used on weapon wheel and Alt RightStickMouse).",
        ),
        ControlRow::InvertY => (
            "Invert Y",
            if mnk::invert_y() { "on" } else { "off" }.to_owned(),
            "now",
            "Invert vertical 1:1 mouse aiming.",
        ),
        ControlRow::SprintMode => (
            "Sprint mode",
            mnk::sprint_mode().as_str().to_owned(),
            "now",
            "Optional Auto-Sprint mode: tap (auto-tap A), holda (hold A), click/hold (LS for Standard FPS).",
        ),
        ControlRow::KeyboardDriving => (
            "Keyboard driving",
            if mnk::keyboard_driving_setting() { "on" } else { "off" }.to_owned(),
            "now",
            "W/S gas/brake or throttle, Shift/Ctrl lean or pitch, Space handbrake/boat jump, Q/E yaw, G gear. F5 toggles.",
        ),
        ControlRow::VehicleAutoCenter => (
            "Vehicle auto-center",
            match mnk::vehicle_auto_center_mode() {
                AutoCenterMode::Off => "off",
                AutoCenterMode::Auto => "auto (1.5s)",
                AutoCenterMode::On => "on",
            }
            .to_owned(),
            if crate::vehicle::auto_center_hook_active() { "now" } else { "next start" },
            "Vehicle follow camera: auto (1.5s mouse hold), off (never), or on (stock). F8 cycles live.",
        ),
        ControlRow::NativeActions => (
            "Native PC actions",
            if mnk::native_actions_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "Surgical GTA VI native controls: wheel weapon switch, H headlights, G quick-throw, X shoulder, Ctrl dive, RMB car aim.",
        ),
        ControlRow::WheelWeaponSwitch => (
            "Wheel weapon switch",
            if mnk::wheel_weapon_switch_enabled() { "on" } else { "off" }.to_owned(),
            "now",
            "Scroll wheel cycles weapons on foot and items inside Weapon Wheel (Map zoom and Menus unaffected).",
        ),
        ControlRow::PromptStyle => (
            "Button prompts",
            mnk::prompt_mode().as_str().to_owned(),
            "next start",
            "On-screen icon style: auto (PC key caps with bindings.ini), keys, xbox, or playstation.",
        ),
        ControlRow::FollowLayout => (
            "Follow game's pad layout",
            if mnk::follow_controller_layout() { "on" } else { "off" }.to_owned(),
            "now",
            "On: keys follow the layout chosen in the game's own controls. Off: always the standard layout.",
        ),
        ControlRow::VehicleSensitivity => (
            "Vehicle mouse sensitivity",
            format!("{:.2}x", mnk::vehicle_sensitivity()),
            "now",
            "Multiplies aim sensitivity while you sit in a vehicle.",
        ),
        ControlRow::ZoomSensitivity => (
            "Zoomed mouse sensitivity",
            format!("{:.2}x", mnk::zoom_sensitivity()),
            "now",
            "Multiplies aim sensitivity while aiming or scoped, for finer control.",
        ),
        ControlRow::Bind(i) => {
            let m = mnk::CONTROLS[i];
            (m.label, mnk::format_binding(m.key), "rebind", m.about)
        }
        ControlRow::ResetDefaults => (
            "Reset controls to defaults",
            "press Enter".to_owned(),
            "now",
            "Restore all default Mouse & Keyboard settings and bindings in bindings.ini.",
        ),
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{file, first_person_fov, parse};
    use larp_game::settings::SETTINGS;
    use larp_gpu::overlay::ui::{Control, Hit, Row as GRow};

    /// A state with every option the menu lists, saved to a file of its own.
    fn state_with(text: &str, tag: &str) -> State {
        let path = std::env::temp_dir().join(format!("larp-menu-{tag}-{}.ini", std::process::id()));
        std::fs::write(&path, text).unwrap();
        let opts = SETTINGS
            .iter()
            .map(|def| Opt { def, wanted: None, running: None, queued: None, title: None, env: None })
            .collect();
        State {
            path,
            file: file::File::parse(text),
            opts,
            menu: Menu { open: true, ..Menu::default() },
            manager: None,
            live: false,
            applied: false,
        }
    }

    fn position(s: &State, key: &str) -> usize {
        s.opts.iter().position(|o| o.def.key == key).unwrap_or_else(|| panic!("no option {key}"))
    }

    /// The row of option `key` on its own page, with the page made current.
    fn go_to(s: &mut State, key: &str) -> usize {
        let o = position(s, key);
        let page = category(key);
        s.menu.page = page;
        s.menu.search.clear();
        let (_, list, _) = view(s);
        let at = list.iter().position(|e| *e == Entry::Opt(o)).unwrap_or_else(|| panic!("{key} is not listed on page {page}"));
        s.menu.cursor[page] = at;
        at
    }

    fn cleanup(s: State) {
        let _ = std::fs::remove_file(&s.path);
    }

    #[test]
    fn reflection_quality_waits_for_restart_in_both_directions() {
        use crate::settings::{BLOCK_SIZE, applying, load};

        // load and applying touch process-wide settings shared with other tests.
        const CHILD: &str = "LARP_TEST_REFLECTION_RESTART";
        if std::env::var_os(CHILD).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap(), "--nocapture"])
                .env(CHILD, "1")
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed;"),
                "{stdout}{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }

        let root = std::env::temp_dir().join(format!("larp-reflections-{}", std::process::id()));
        std::fs::create_dir(&root).unwrap();
        let path = root.join("settings.ini");
        std::fs::write(&path, "[untested]\nreflection_quality = default\n").unwrap();
        let apply = |title: i32| {
            let mut block = [0u8; BLOCK_SIZE];
            block[0x4c4..0x4c8].copy_from_slice(&title.to_le_bytes());
            // SAFETY: this test owns a complete, writable settings block.
            unsafe { applying(block.as_mut_ptr()) };
            i32::from_le_bytes(block[0x4c4..0x4c8].try_into().unwrap())
        };
        load(path.clone());
        assert_eq!(apply(0), 0);
        for (actions, saved, title, current, next) in [
            (&[LEFT][..], "ultra", 0, 0, 3),
            (&[RIGHT, RIGHT][..], "low", 1, 3, 0),
            (&[LEFT][..], "default", 1, 0, 1),
        ] {
            {
                let mut guard = state();
                let s = guard.as_mut().unwrap();
                s.live = true;
                let at = go_to(s, "reflection_quality");
                let o = position(s, "reflection_quality");
                assert_eq!(s.menu.cursor[2], at);
                act_on(s, CONFIRM);
                assert!(s.menu.popup, "a list of choices opens a popup");
                for &action in actions {
                    act_on(s, action);
                }
                act_on(s, CONFIRM);
                let opt = &s.opts[o];
                assert!(matches!(opt.when(s.live), When::Start(_)));
                assert_ne!(opt.wanted, opt.running);
                assert_eq!(opt.queued, None);
                assert!(!QUEUED.load(Ordering::Acquire));
            }
            assert_eq!(apply(title), current);
            assert_eq!(
                std::fs::read_to_string(&path).unwrap(),
                format!("[untested]\nreflection_quality = {saved}\n")
            );
            load(path.clone());
            assert_eq!(apply(1), next);
        }

        let mut guard = state();
        let s = guard.as_mut().unwrap();
        s.live = true;
        for (key, when) in [("mirror_quality", When::Reset), ("particle_quality", When::Now)] {
            let i = s.opts.iter().position(|o| o.def.key == key).unwrap();
            assert_eq!(s.opts[i].when(s.live), when);
            change(s, i, Some(1));
            assert_eq!(s.opts[i].queued, Some(Some(1)));
            assert!(QUEUED.swap(false, Ordering::AcqRel));
        }
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }

    #[test]
    fn categories_place_settings_on_the_expected_tabs() {
        assert_eq!(category("resolution"), 0);
        assert_eq!(category("skip_intro"), 0);
        assert_eq!(category("menu_scale"), 0);
        assert_eq!(category("upscaler_mode"), 1);
        assert_eq!(category("frame_generation"), 1);
        assert_eq!(category("rt_local_shadows"), 2);
        assert_eq!(category("local_shadow_quality"), 2);
        assert_eq!(category("crowd_density"), 3);
        assert_eq!(category("something_new"), 3);
        assert_eq!(category("motion_blur_limit"), 4);
        assert!(category("reflection_quality") < PRESETS_PAGE);
        assert_eq!(PAGE_NAMES.len(), PAGE_COUNT);
        assert_eq!(PAGE_ABOUT.len(), PAGE_COUNT);
        // Every settings tab has something on it.
        for page in 0..PRESETS_PAGE {
            let n = SETTINGS.iter().filter(|d| category(d.key) == page && !d.at_launch() && !d.ini_only()).count();
            assert!(n > 0, "tab {} is empty", PAGE_NAMES[page]);
        }
        // Ten tabs and the group labels fit the sidebar.
        assert_eq!(scene::pages().len(), PAGE_COUNT);
    }

    #[test]
    fn the_keybinds_tab_lists_every_control_once_with_a_default() {
        let rows = control_rows(KEYBINDS_PAGE);
        let mut seen: Vec<usize> = rows.iter().filter_map(|r| if let ControlRow::Bind(i) = r { Some(*i) } else { None }).collect();
        seen.sort_unstable();
        assert_eq!(seen, (0..mnk::CONTROLS.len()).collect::<Vec<_>>());
        for m in mnk::CONTROLS {
            assert_ne!(bind_group(m.key), "Other", "{} has no group", m.key);
            assert!(!mnk::default_binding(m.key).is_empty());
        }
        assert_eq!(mnk::default_binding("Y"), "E");
        assert_eq!(mnk::default_binding("Sprint"), "Shift");
        assert!(control_rows(CONTROLS_PAGE).iter().all(|r| !matches!(r, ControlRow::Bind(_))));
    }

    #[test]
    fn presets_use_real_settings_and_choices() {
        for preset in &PRESETS {
            for &(key, text) in preset.set {
                let def = SETTINGS.iter().find(|d| d.key == key).unwrap_or_else(|| panic!("{}: no setting {key}", preset.name));
                assert!(def.choices.iter().any(|c| c.text == text), "{}: {key} has no choice {text}", preset.name);
            }
        }
    }

    #[test]
    fn the_screen_effects_help_says_they_are_experimental() {
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            let def = SETTINGS.iter().find(|s| s.key == key).expect(key);
            assert!(def.about.starts_with("Experimental"), "{key}");
        }
    }

    #[test]
    fn every_setting_is_reachable_on_some_page_and_found_by_search() {
        let mut s = state_with("", "reach");
        for (o, opt) in s.opts.iter().enumerate() {
            if opt.def.at_launch() || opt.def.ini_only() {
                continue;
            }
            let page = category(opt.def.key);
            assert!(entries(&s, page).contains(&Entry::Opt(o)), "{} is not on page {page}", opt.def.key);
        }
        for def in SETTINGS.iter().filter(|d| !d.at_launch() && !d.ini_only()) {
            s.menu.search = def.label.to_owned();
            let o = position(&s, def.key);
            // Past the cap of the results the label may be crowded out only by
            // better matches; a full label is always the best match.
            assert!(entries(&s, SEARCH_PAGE).contains(&Entry::Opt(o)), "search for '{}' misses {}", def.label, def.key);
        }
        s.menu.search = "zzzz nothing".to_owned();
        assert!(entries(&s, SEARCH_PAGE).is_empty());
        cleanup(s);
    }

    #[test]
    fn search_lists_matches_under_their_page_and_leaves_with_escape() {
        let mut s = state_with("", "search");
        s.menu.search = "shadow".to_owned();
        assert_eq!(view_page(&s), SEARCH_PAGE);
        let scene = scene::build(&s);
        assert!(scene.search.found > 3);
        assert!(scene.title == "Search" && scene.subtitle.contains("shadow"));
        let mut items = 0;
        for row in &scene.rows {
            if let GRow::Item(item) = row {
                items += 1;
                assert!(item.matched.is_some() || item.about.to_lowercase().contains("shadow") || item.label.to_lowercase().contains("shadow"), "{}", item.label);
            }
        }
        assert!(items > 0);
        assert!(matches!(scene.rows[0], GRow::Section { .. }), "results start with the page they are on");
        // Esc leaves the search first, the menu next.
        s.menu.search_focus = true;
        act_on(&mut s, BACK);
        assert!(s.menu.search.is_empty() && !s.menu.search_focus && s.menu.open);
        act_on(&mut s, BACK);
        assert!(!s.menu.open);
        cleanup(s);
    }

    #[test]
    fn typing_focuses_the_search_and_backspace_edits_it() {
        let mut s = state_with("", "typing");
        assert!(typed(&mut s, &[0x53, 0x55, 0x4E])); // s u n
        assert_eq!(s.menu.search, "sun");
        assert!(s.menu.search_focus);
        assert!(typed(&mut s, &[0x08]));
        assert_eq!(s.menu.search, "su");
        assert!(typed(&mut s, &[0x20, 0x31])); // a space is typed, then 1
        assert_eq!(s.menu.search, "su 1");
        s.menu.search.clear();
        s.menu.search_focus = false;
        assert!(typed(&mut s, &[0xBF]));
        assert!(s.menu.search_focus && s.menu.search.is_empty());
        cleanup(s);
    }

    #[test]
    fn skip_intro_is_on_the_display_page_and_off_by_default() {
        let mut s = state_with("", "skip");
        let at = go_to(&mut s, "skip_intro");
        let scene = scene::build(&s);
        let GRow::Item(item) = &scene.rows[at] else { panic!("not an item") };
        assert_eq!(item.label, "Skip intro");
        assert_eq!(item.control, Control::Toggle(false));
        assert_eq!(item.badge, Some(larp_gpu::overlay::ui::Badge::NextLaunch));
        // Enter flips it and the file keeps it.
        act_on(&mut s, CONFIRM);
        assert!(s.file.text().contains("skip_intro = on"), "{}", s.file.text());
        let GRow::Item(item) = &scene::build(&s).rows[at] else { panic!() };
        assert_eq!(item.control, Control::Toggle(true));
        assert!(s.menu.note.as_deref().is_some_and(|n| n.contains("next launch")));
        cleanup(s);
    }

    #[test]
    fn left_and_right_change_a_slider_in_place_and_save_once_it_rests() {
        let mut s = state_with("", "slider");
        go_to(&mut s, "menu_scale");
        let o = position(&s, "menu_scale");
        let before = s.opts[o].wanted;
        let t0 = Instant::now();
        act_on(&mut s, RIGHT);
        act_on(&mut s, RIGHT);
        assert_eq!(s.opts[o].wanted, before, "nothing is saved while it moves");
        let shown = s.menu.edit.unwrap();
        assert_eq!(shown, index(before) + 2);
        // The scene already shows the pending value.
        let at = s.menu.cursor[0];
        let GRow::Item(item) = &scene::build(&s).rows[at] else { panic!() };
        let Control::Slider { at: step, .. } = item.control else { panic!("{:?}", item.control) };
        assert_eq!(step, shown);
        assert!(!settle(&mut s, t0));
        assert!(settle(&mut s, t0 + SETTLE * 4));
        assert_eq!(s.opts[o].wanted, pick(shown));
        assert!(s.menu.edit.is_none());
        // Esc takes a pending value back; Enter saves it at once.
        act_on(&mut s, LEFT);
        act_on(&mut s, BACK);
        assert!(s.menu.edit.is_none() && s.opts[o].wanted == pick(shown) && s.menu.open);
        act_on(&mut s, LEFT);
        act_on(&mut s, CONFIRM);
        assert_eq!(s.opts[o].wanted, pick(shown - 1));
        cleanup(s);
    }

    #[test]
    fn a_pending_value_is_saved_before_the_cursor_moves_away() {
        let mut s = state_with("", "moveaway");
        go_to(&mut s, "menu_scale");
        let o = position(&s, "menu_scale");
        act_on(&mut s, RIGHT);
        let to = s.menu.edit.unwrap();
        act_on(&mut s, DOWN);
        assert_eq!(s.opts[o].wanted, pick(to));
        assert!(s.menu.edit.is_none());
        cleanup(s);
    }

    #[test]
    fn toggles_flip_on_left_and_right_without_waiting() {
        let mut s = state_with("", "toggle");
        go_to(&mut s, "menu_animations");
        let o = position(&s, "menu_animations");
        act_on(&mut s, LEFT);
        assert_eq!(s.opts[o].wanted, toggle_pick(s.opts[o].def, false));
        act_on(&mut s, RIGHT);
        assert_eq!(s.opts[o].wanted, toggle_pick(s.opts[o].def, true));
        cleanup(s);
    }

    #[test]
    fn sections_fold_with_space_and_enter_and_keep_the_cursor_on_the_title() {
        let mut s = state_with("", "fold");
        go_to(&mut s, "skip_intro");
        let before = entries(&s, 0).len();
        assert!(typed(&mut s, &[0x20]));
        let after = entries(&s, 0);
        assert!(after.len() < before);
        let (_, list, at) = view(&s);
        assert_eq!(list[at], Entry::Header("Startup"));
        let scene = scene::build(&s);
        assert!(scene.rows.iter().any(|r| matches!(r, GRow::Section { title, collapsed: true, count: 1, .. } if title == "Startup")));
        act_on(&mut s, CONFIRM);
        assert_eq!(entries(&s, 0).len(), before);
        let (_, list, at) = view(&s);
        assert!(matches!(list[at], Entry::Opt(_)), "the cursor moves onto the row under the title");
        cleanup(s);
    }

    #[test]
    fn the_triggers_scroll_a_page_and_skip_intro_round_trips_the_file() {
        let mut s = state_with("[picture]\nskip_intro = on\n", "trig");
        s.menu.page = 3;
        let (_, _, at) = view(&s);
        act_on(&mut s, SCROLL_DOWN);
        assert!(view(&s).2 > at);
        act_on(&mut s, SCROLL_UP);
        assert_eq!(view(&s).2, at);
        let def = SETTINGS.iter().find(|d| d.key == "skip_intro").unwrap();
        assert_eq!(parse(def, "on").unwrap(), toggle_pick(def, true));
        assert_eq!(parse(def, "off").unwrap(), toggle_pick(def, false));
        cleanup(s);
    }

    #[test]
    fn the_cursor_never_rests_on_a_header_over_rows() {
        let mut s = state_with("", "cursor");
        for page in 0..PAGE_COUNT {
            s.menu.page = page;
            let (_, list, mut at) = view(&s);
            for _ in 0..list.len() * 2 {
                assert!(selectable(&list, at), "page {page}: {at}");
                at = step_cursor(&list, at, 1);
            }
        }
        cleanup(s);
    }

    #[test]
    fn the_scene_is_the_list_with_one_selected_row_and_helpful_hints() {
        let mut s = state_with("", "scene");
        for page in 0..PAGE_COUNT {
            s.menu.page = page;
            let scene = scene::build(&s);
            assert_eq!(scene.pages.len(), PAGE_COUNT);
            assert_eq!(scene.page, page);
            assert_eq!(scene.rows.len(), entries(&s, page).len(), "{}", PAGE_NAMES[page]);
            assert!(!scene.hints.is_empty());
            let at = scene.selected.expect("a row is selected");
            assert!(matches!(scene.rows[at], GRow::Item(_)) || matches!(scene.rows[at], GRow::Section { collapsed: true, .. }));
            // Ids are unique, so animation state can follow a row.
            let mut ids: Vec<u32> = scene.rows.iter().map(GRow::id).collect();
            ids.sort_unstable();
            ids.dedup();
            assert_eq!(ids.len(), scene.rows.len(), "{}", PAGE_NAMES[page]);
        }
        cleanup(s);
    }

    #[test]
    fn mouse_presses_act_on_the_row_they_hit() {
        let mut s = state_with("", "mouse");
        let at = go_to(&mut s, "menu_animations");
        let o = position(&s, "menu_animations");
        let out = (1920, 1080);
        let mid = [0.5, 0.5];
        // A toggle flips.
        assert!(pointer::step(&mut s, Hit::Toggle(at), false, true, out, mid));
        assert_eq!(s.opts[o].wanted, toggle_pick(s.opts[o].def, false));
        // A held button is not a second click.
        assert!(!pointer::step(&mut s, Hit::Toggle(at), true, true, out, mid));
        // A segment picks its choice.
        let at = go_to(&mut s, "menu_scale");
        let o = position(&s, "menu_scale");
        assert!(pointer::step(&mut s, Hit::Segment(at, 3), false, true, out, mid));
        assert_eq!(s.opts[o].wanted, pick(3));
        // A slider drags: nothing is saved until the button is let go.
        assert!(pointer::step(&mut s, Hit::Slider(at, 1), false, true, out, mid));
        assert!(pointer::step(&mut s, Hit::Slider(at, 5), true, true, out, mid));
        assert_eq!(s.opts[o].wanted, pick(3));
        assert!(pointer::step(&mut s, Hit::None, true, false, out, mid));
        assert_eq!(s.opts[o].wanted, pick(5));
        // A tab changes the page, clearing a search.
        s.menu.search = "x".to_owned();
        pointer::step(&mut s, Hit::Tab(2), false, true, out, mid);
        assert_eq!(s.menu.page, 2);
        assert!(s.menu.search.is_empty());
        // A section title folds it.
        let (page, list, _) = view(&s);
        let header = list.iter().position(|e| matches!(e, Entry::Header(_))).unwrap();
        let Entry::Header(name) = list[header] else { unreachable!() };
        pointer::step(&mut s, Hit::Section(header), false, true, out, mid);
        assert!(entries::collapsed(&s, page, name));
        // The close button closes.
        pointer::step(&mut s, Hit::Close, false, true, out, mid);
        assert!(!s.menu.open);
        cleanup(s);
    }

    #[test]
    fn a_popup_takes_a_click_on_an_option_and_drops_on_a_click_away() {
        let mut s = state_with("", "popup");
        let at = go_to(&mut s, "reflection_quality");
        let o = position(&s, "reflection_quality");
        let out = (1920, 1080);
        let mid = [0.5, 0.5];
        pointer::step(&mut s, Hit::Choice(at), false, true, out, mid);
        assert!(s.menu.popup && s.menu.edit.is_some());
        let scene = scene::build(&s);
        let popup = scene.popup.expect("a popup is described");
        assert!(popup.options.len() >= 3);
        pointer::step(&mut s, Hit::PopupAway, false, true, out, mid);
        assert!(s.menu.edit.is_none() && s.opts[o].wanted.is_none());
        pointer::step(&mut s, Hit::Choice(at), false, true, out, mid);
        pointer::step(&mut s, Hit::PopupOption(2), false, true, out, mid);
        assert!(s.menu.edit.is_none());
        assert_eq!(s.opts[o].wanted, pick(scene::popup_indices(s.opts[o].def)[2]));
        cleanup(s);
    }

    #[test]
    fn page_keys_move_the_cursor_and_do_not_change_page() {
        let mut s = state_with("", "pgdn");
        s.menu.page = 3;
        let (_, list, at) = view(&s);
        assert!(list.len() > PAGE_STEP + 2);
        assert!(typed(&mut s, &[0x22]));
        let (_, _, down) = view(&s);
        assert!(down > at);
        assert!(typed(&mut s, &[0x23]));
        let (_, list, end) = view(&s);
        assert!(selectable(&list, end) && end + 1 >= list.len().saturating_sub(1));
        assert!(typed(&mut s, &[0x24]));
        let (_, list, first) = view(&s);
        assert_eq!(first, (0..list.len()).find(|&i| selectable(&list, i)).unwrap());
        assert_eq!(s.menu.page, 3);
        cleanup(s);
    }

    #[test]
    fn a_preset_applies_from_enter_and_says_so() {
        let mut s = state_with("", "preset");
        s.menu.page = PRESETS_PAGE;
        s.menu.cursor[PRESETS_PAGE] = 1;
        let (_, list, _) = view(&s);
        assert_eq!(list[1], Entry::Preset(0));
        act_on(&mut s, CONFIRM);
        let note = s.menu.note.clone().unwrap();
        assert!(note.starts_with("Applied Stability"), "{note}");
        assert!(preset_changes(&s, &PRESETS[0]).is_empty());
        act_on(&mut s, CONFIRM);
        assert!(s.menu.note.as_deref().unwrap().contains("already set"));
        cleanup(s);
    }

    #[test]
    fn fov_previews_cancels_and_saves_without_changing_camera_mode() {
        let def = SETTINGS.iter().find(|d| d.target == Target::FirstPersonFov).unwrap();
        let text = "[picture]\nfirst_person = off\n; preserve this\nfirst_person_fov = 91\n";
        let mut s = state_with(text, "fov");
        let o = position(&s, "first_person_fov");
        let saved = parse(def, "91").unwrap();
        s.opts[o].wanted = saved;
        s.opts[o].running = saved;
        crate::settings::ours(def.target, s.opts[o].written());
        assert_eq!(first_person_fov(), Some(91.0));
        go_to(&mut s, "first_person_fov");
        act_on(&mut s, RIGHT);
        assert_eq!(first_person_fov(), Some(92.0), "the camera follows the slider");
        assert_eq!(s.file.text(), text, "nothing is written yet");
        act_on(&mut s, BACK);
        assert_eq!(first_person_fov(), Some(91.0), "Esc takes the preview back");
        act_on(&mut s, RIGHT);
        act_on(&mut s, CONFIRM);
        assert_eq!(first_person_fov(), Some(92.0));
        assert_eq!(std::fs::read_to_string(&s.path).unwrap(), text.replace("91", "92"));
        // Closing with a preview pending restores the saved value.
        act_on(&mut s, RIGHT);
        assert_eq!(first_person_fov(), Some(93.0));
        close(&mut s);
        assert_eq!(first_person_fov(), Some(92.0));
        // The first step is the game's own field of view.
        s.menu.open = true;
        let at = s.menu.cursor[0];
        for _ in 0..(at + 200) {
            act_on(&mut s, LEFT);
            if s.menu.edit == Some(0) {
                break;
            }
        }
        assert_eq!(first_person_fov(), None);
        act_on(&mut s, CONFIRM);
        assert_eq!(std::fs::read_to_string(&s.path).unwrap(), text.replace("91", "default"));
        cleanup(s);
    }
}
