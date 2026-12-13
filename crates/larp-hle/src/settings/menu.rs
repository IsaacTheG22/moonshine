//! The settings menu over the game: toggled with F10, driven by a pad's
//! d-pad or left stick, A and B and the shoulders, or by the keyboard's
//! arrows, Enter, Escape, Tab and the page keys (`crate::modules::gameinput`
//! gives the buttons held at each of its polls). While it is open, and
//! until everything is let go after it closes, the title is given no pad
//! or keyboard input. Drawn by `larp_gpu::overlay`.

mod fov;

use std::time::{Duration, Instant};

use larp_game::settings::{Target, When};
use larp_gpu::overlay::{self, Band, Panel, Row, Span, Tone};

use crate::modules::gameinput::mnk;
use crate::vehicle::AutoCenterMode;

use super::{Pick, QUEUED, State, file, save_choice, state};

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

const DIRECTIONS: u32 = UP | DOWN | LEFT | RIGHT;
/// A direction held repeats after this, then this often.
const REPEAT_AFTER: Duration = Duration::from_millis(350);
const REPEAT_EVERY: Duration = Duration::from_millis(90);
/// The live strip is drawn anew this often while the menu is open.
const REFRESH_EVERY: Duration = Duration::from_millis(500);

const COLUMNS: u16 = 76;
/// Options shown at once; the list scrolls past them.
const VISIBLE: usize = 14;
const LABEL_AT: u16 = 2;
const VALUE_AT: u16 = 34;
const WHEN_AT: u16 = 60;
/// Rows of the selected option's description.
const ABOUT_ROWS: usize = 2;
/// Rows of when its change takes effect.
const EFFECT_ROWS: usize = 2;

/// The tabs, in page order: settings by category, then the controls.
const PAGE_NAMES: [&str; PAGE_COUNT] = ["Display", "Upscale", "Light", "World", "FX", "Presets", "Controls", "Keybinds"];
/// One line under the tab bar for each tab.
const PAGE_ABOUT: [&str; PAGE_COUNT] = [
    "Resolution, window, frame rate and view.",
    "Upscaling, frame generation and latency.",
    "Shadows, ray tracing, lighting and reflections.",
    "Draw distance, crowds, textures and water.",
    "Post effects, particles, hair and surfaces.",
    "One-step setups; pick one to see what it changes.",
    "Mouse, driving and prompt settings.",
    "Rebind any key or mouse button; changes apply at once.",
];
const PRESETS_PAGE: usize = 5;
const CONTROLS_PAGE: usize = 6;
const KEYBINDS_PAGE: usize = 7;
const PAGE_COUNT: usize = 8;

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
        | "panel_scale" | "gamma" | "scaling_mode" | "first_person" | "first_person_fov" | "map_msaa"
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

#[derive(Clone, Copy, Debug)]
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
    /// Per page: the option the cursor is on and the first one shown.
    cursor: [usize; PAGE_COUNT],
    top: [usize; PAGE_COUNT],
    /// While a value is being chosen: its index in the option's picks
    /// (0 the default on settings pages).
    edit: Option<usize>,
    /// Present only while the FOV row is visible in the Picture panel.
    slider: Option<fov::Slider>,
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
    /// A line for the next panel (status / feedback note).
    note: Option<String>,
    /// When the panel was last drawn: the live strip is drawn anew twice a second.
    refreshed: Option<Instant>,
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

/// The menu's share of a poll of the input (without raw keyboard keys).
pub fn input(held: u32, anything: bool) -> bool {
    input_with_keys(held, anything, &[])
}

/// The menu's share of a poll of the input: `held` actions, `anything` pressed,
/// and `raw_vks` (currently held keyboard virtual keys for live key rebinding).
/// Returns true if the title is to get no input from this poll.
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
            s.menu.swallow = false;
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
    if act != 0 {
        act_on(s, act);
        if s.menu.open {
            show(s);
        }
    } else if fov::mouse(s) || s.menu.refreshed.is_none_or(|t| t.elapsed() >= REFRESH_EVERY) {
        show(s);
    }
    true
}

fn close(s: &mut State) {
    fov::cancel(s);
    s.menu.slider = None;
    mnk::set_capturing_rebind(false);
    s.menu.open = false;
    s.menu.edit = None;
    s.menu.rebind = None;
    s.menu.rebind_swallow = false;
    s.menu.repeat = None;
    s.menu.note = None;
    s.menu.swallow = true;
    overlay::hide();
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

fn act_on_controls(s: &mut State, act: u32) {
    let page = s.menu.page;
    let list = control_rows(page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&row) = list.get(at) else { return };
    s.menu.note = None;

    if let Some(e) = s.menu.edit {
        let n = control_choice_count(row).max(1);
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some((e + n - 1) % n);
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some((e + 1) % n);
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            apply_control_choice(s, row, e);
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }

    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (s.menu.page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (s.menu.page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        if !mnk::enabled() {
            s.menu.note = Some("Mouse & Keyboard inactive (check Enabled=1 or bindings.ini syntax).".to_owned());
            return;
        }
        match row {
            ControlRow::Bind(i) => {
                s.menu.rebind = Some(Rebind { control_idx: i, wait_release: true });
                return;
            }
            ControlRow::ResetDefaults => {
                s.menu.note = Some(match mnk::reset_defaults() {
                    Ok(p) => format!(
                        "Reset controls to defaults ({}).",
                        p.file_name().and_then(|n| n.to_str()).unwrap_or("bindings.ini")
                    ),
                    Err(e) => format!("Could not reset bindings.ini ({e})."),
                });
            }
            _ => s.menu.edit = Some(control_current_idx(row)),
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }

    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
}

fn act_on(s: &mut State, act: u32) {
    let page = s.menu.page;
    if page == CONTROLS_PAGE || page == KEYBINDS_PAGE {
        act_on_controls(s, act);
        return;
    }
    if page == PRESETS_PAGE {
        act_on_presets(s, act);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let Some(&o) = list.get(at) else { return };
    s.menu.note = None;
    if let Some(e) = s.menu.edit {
        let def = s.opts[o].def;
        if def.target == Target::FirstPersonFov {
            fov::adjust(s, o, e, act);
            return;
        }
        let n = def.choices.len() + 1;
        if act & (UP | LEFT) != 0 {
            s.menu.edit = Some(step_choice(def, e, n - 1, n));
        } else if act & (DOWN | RIGHT) != 0 {
            s.menu.edit = Some(step_choice(def, e, 1, n));
        } else if act & CONFIRM != 0 {
            s.menu.edit = None;
            if !hidden(def, e) {
                change(s, o, pick(e));
            }
        } else if act & BACK != 0 {
            s.menu.edit = None;
        }
        return;
    }
    if act & UP != 0 {
        s.menu.cursor[page] = (at + list.len() - 1) % list.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[page] = (at + 1) % list.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (page + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (page + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        match s.opts[o].def.env.filter(|_| s.opts[o].env.is_some()) {
            Some(var) => {
                s.menu.note = Some(format!(
                    "Fixed by {var} in the environment: not changed here."
                ))
            }
            None => {
                let opt = &s.opts[o];
                let current = index(opt.wanted);
                // A saved Native may have come from a different profile.
                // Open on the effective choice without overwriting the file.
                s.menu.edit = Some(if hidden(opt.def, current) {
                    index(opt.def.choices.iter().position(|c| c.text == "quality"))
                } else {
                    current
                });
            }
        }
    } else if act & BACK != 0 {
        close(s);
        return;
    }
    let page = s.menu.page;
    let at = s.menu.cursor[page];
    let top = &mut s.menu.top[page];
    if at < *top {
        *top = at;
    } else if at >= *top + VISIBLE {
        *top = at + 1 - VISIBLE;
    }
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
}

fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in text.split_whitespace() {
        let line = lines.last_mut().expect("one line at least");
        if !line.is_empty() && line.len() + 1 + word.len() > width {
            lines.push(word.to_owned());
        } else {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
    }
    lines
}

fn span(column: u16, text: impl Into<String>, tone: Tone) -> Span {
    Span { column, text: text.into(), tone }
}

fn row(band: Band, spans: Vec<Span>) -> Row {
    Row { band, spans }
}

fn rule() -> Row {
    row(Band::Rule, Vec::new())
}

fn when_text(when: When) -> (&'static str, Tone) {
    match when {
        When::Now => ("now", Tone::Now),
        When::Reset => ("now, resets", Tone::Now),
        When::Start(_) => ("next start", Tone::Later),
    }
}

/// The strip under the tab bar: shown frames a second, card and PC memory,
/// and a bar for the card's memory against its budget.
fn live_rows() -> Vec<Row> {
    let live = overlay::perf::live();
    let gb = |bytes: u64| bytes as f64 / (1u64 << 30) as f64;
    let fps = live.fps.map_or_else(|| "-".to_owned(), |f| format!("{f:.0}"));
    let mut spans = vec![span(2, format!("Frame rate\t{fps} fps"), Tone::Heading)];
    match live.vram {
        Some((used, budget)) if budget > 0 => {
            let tone = if used * 10 >= budget * 9 { Tone::Fixed } else { Tone::Value };
            spans.push(span(16, format!("Video memory\t{:.1} / {:.1} GB", gb(used), gb(budget)), tone));
        }
        _ => spans.push(span(16, "Video memory\t-", Tone::Dim)),
    }
    spans.push(span(36, format!("System memory\t{:.1} GB", gb(live.ram)), Tone::Text));
    let mut rows = vec![row(Band::Stats, spans)];
    if let Some((used, budget)) = live.vram.filter(|&(_, b)| b > 0) {
        let share = ((used as f64 / budget as f64).clamp(0.0, 1.0) * 65535.0) as u16;
        let colour = if used * 10 >= budget * 9 { [230, 130, 60] } else { [90, 200, 150] };
        rows.push(row(Band::Meter { parts: vec![(share, colour)], mark: None, thick: 3 }, Vec::new()));
    }
    rows
}

fn show_presets(s: &mut State) {
    let at = s.menu.cursor[PRESETS_PAGE].min(PRESETS.len() - 1);
    let mut rows = vec![title_bar(PRESETS_PAGE)];
    rows.extend(live_rows());
    rows.push(row(Band::Plain, vec![span(1, PAGE_ABOUT[PRESETS_PAGE], Tone::Dim)]));
    rows.push(rule());
    for (i, preset) in PRESETS.iter().enumerate() {
        let n = preset_changes(s, preset).len();
        let band = if i == at { Band::Selected } else { Band::Plain };
        let tone = if i == at { Tone::Heading } else { Tone::Text };
        let (text, text_tone) = if n == 0 { ("already set".to_owned(), Tone::Now) } else { (format!("{n} changes"), Tone::Value) };
        rows.push(row(band, vec![span(LABEL_AT, preset.name, tone), span(VALUE_AT, text, text_tone)]));
    }
    rows.push(rule());
    for line in wrap(PRESETS[at].about, (COLUMNS - 2) as usize).into_iter().take(2) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let changes = preset_changes(s, &PRESETS[at]);
    for (o, choice, was) in changes.iter().take(6) {
        let def = s.opts[*o].def;
        rows.push(row(
            Band::Plain,
            vec![
                span(LABEL_AT, def.label, Tone::Dim),
                span(VALUE_AT, format!("{was} > {}", def.choices[*choice].text), Tone::Later),
            ],
        ));
    }
    if changes.len() > 6 {
        rows.push(row(Band::Plain, vec![span(LABEL_AT, format!("and {} more", changes.len() - 6), Tone::Dim)]));
    }
    if let Some(note) = s.menu.note.clone() {
        rows.push(row(Band::Plain, vec![span(1, note, Tone::Later)]));
    }
    rows.push(rule());
    rows.push(row(Band::Hints, vec![span(1, "Up/Down move   Left/Right tab   A/Enter apply   B/Esc close", Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}

fn act_on_presets(s: &mut State, act: u32) {
    let at = s.menu.cursor[PRESETS_PAGE].min(PRESETS.len() - 1);
    s.menu.note = None;
    if act & UP != 0 {
        s.menu.cursor[PRESETS_PAGE] = (at + PRESETS.len() - 1) % PRESETS.len();
    } else if act & DOWN != 0 {
        s.menu.cursor[PRESETS_PAGE] = (at + 1) % PRESETS.len();
    } else if act & (LEFT | PREV_PAGE) != 0 {
        s.menu.page = (PRESETS_PAGE + PAGE_COUNT - 1) % PAGE_COUNT;
    } else if act & (RIGHT | NEXT_PAGE) != 0 {
        s.menu.page = (PRESETS_PAGE + 1) % PAGE_COUNT;
    } else if act & CONFIRM != 0 {
        let preset = &PRESETS[at];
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
    } else if act & BACK != 0 {
        close(s);
    }
}

fn title_bar(page: usize) -> Row {
    let mut title = vec![span(1, "Moonshine", Tone::Heading)];
    let mut column = 12;
    for (i, name) in PAGE_NAMES.iter().enumerate() {
        let tone = if i == page { Tone::Value } else { Tone::Dim };
        title.push(span(column, *name, tone));
        column += name.len() as u16 + 2;
    }
    row(Band::Title, title)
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

fn show_controls(s: &State) {
    let page = s.menu.page;
    let list = control_rows(page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let clashes = if page == KEYBINDS_PAGE { mnk::conflicts().len() } else { 0 };
    let about = match clashes {
        0 => PAGE_ABOUT[page].to_owned(),
        1 => "1 key is bound to two actions at once; see the Conflict tag.".to_owned(),
        n => format!("{n} keys are bound to two actions at once; see the Conflict tags."),
    };
    let mut rows = Vec::new();
    rows.push(title_bar(page));
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about, if clashes > 0 { Tone::Later } else { Tone::Dim }),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());

    for slot in 0..VISIBLE {
        let Some(&item) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let selected = top + slot == at;
        let (label, value, when, _) = control_row_view(item);
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let bind = if let ControlRow::Bind(i) = item { Some(i) } else { None };
        let clash = bind.and_then(|i| mnk::conflict_for(mnk::CONTROLS[i].key));
        let when = bind.map_or(when, |i| if clash.is_some() { "Conflict" } else { bind_group(mnk::CONTROLS[i].key) });
        let when_tone = match when {
            "Conflict" => Tone::Later,
            _ if bind.is_some() => Tone::Chip,
            "next start" => Tone::Later,
            _ => Tone::Now,
        };
        let value_tone = if bind.is_some() { Tone::Keys } else { Tone::Value };
        let mut spans = vec![span(LABEL_AT, label, label_tone)];
        if selected && s.menu.rebind.is_some() {
            spans.push(span(VALUE_AT, "[ Press key... ]", Tone::Later));
            spans.push(span(WHEN_AT, "listening", Tone::Later));
        } else if let Some(e) = s.menu.edit.filter(|_| selected) {
            spans.push(span(VALUE_AT, format!("< {} >", control_choice_text(item, e)), Tone::Value));
            spans.push(span(WHEN_AT, when, when_tone));
        } else {
            spans.push(span(VALUE_AT, value, value_tone));
            spans.push(span(WHEN_AT, when, when_tone));
        }
        rows.push(row(if selected { Band::Selected } else { Band::Plain }, spans));
    }

    rows.push(rule());
    let about_text = list.get(at).map_or("", |&item| control_row_view(item).3);
    let mut about = wrap(about_text, (COLUMNS - 2) as usize);
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }

    let effect_text = if s.menu.rebind.is_some() {
        "Press any key or Mouse1-5 to bind it. Esc cancels, Delete clears, Home restores the default.".to_owned()
    } else if let Some(ControlRow::Bind(i)) = list.get(at).copied() {
        if let Some(clash) = mnk::conflict_for(mnk::CONTROLS[i].key) {
            format!("Conflict: {clash}. Rebind one of them.")
        } else {
            format!("Default: {}. Applies immediately and saves to bindings.ini.", mnk::default_binding(mnk::CONTROLS[i].key))
        }
    } else {
        "Applies immediately and saves to bindings.ini. Hotkeys: F5 on-foot, F6 cursor, F8 auto-center, [/] sens.".to_owned()
    };
    let mut effect = wrap(&effect_text, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(
            Band::Plain,
            vec![span(1, line, if s.menu.rebind.is_some() { Tone::Later } else { Tone::Now })],
        ));
    }

    let status = s.menu.note.clone().unwrap_or_else(|| match mnk::bindings_path() {
        Some(p) => format!("File: {}", p.display()),
        None => "Inactive: Mouse & Keyboard disabled (LARP_MNK=0, Enabled=0, or invalid bindings.ini).".to_owned(),
    });
    let max_status = (COLUMNS - 2) as usize;
    let status = if status.chars().count() > max_status {
        let tail: String = status
            .chars()
            .rev()
            .take(max_status - 3)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        format!("...{tail}")
    } else {
        status
    };
    rows.push(row(Band::Plain, vec![span(1, status, Tone::Later)]));
    rows.push(rule());
    let hints = if s.menu.rebind.is_some() {
        "Any key cancel   Esc cancel   Del clear   Home default"
    } else if s.menu.edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right tab   Enter edit   Esc close   F10 hide"
    };
    rows.push(row(Band::Hints, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel { columns: COLUMNS, rows });
}

/// The panel for the menu as it stands, shown from the next present.
fn show(s: &mut State) {
    // A tab with nothing on it (a build or host that leaves its options
    // out) is skipped: the menu opens on the first tab that has some.
    if s.menu.page < PRESETS_PAGE && on_page(s, s.menu.page).is_empty() {
        if let Some(first) = (0..PRESETS_PAGE).find(|&p| !on_page(s, p).is_empty()) {
            s.menu.page = first;
        }
    }
    let page = s.menu.page;
    s.menu.refreshed = Some(Instant::now());
    let mut previous = s.menu.slider.take();
    if page == CONTROLS_PAGE || page == KEYBINDS_PAGE {
        show_controls(s);
        return;
    }
    if page == PRESETS_PAGE {
        show_presets(s);
        return;
    }
    let list = on_page(s, page);
    let at = s.menu.cursor[page].min(list.len().saturating_sub(1));
    let top = s.menu.top[page];
    let mut rows = Vec::new();
    rows.push(title_bar(page));
    rows.extend(live_rows());
    let about_page = PAGE_ABOUT[page];
    rows.push(row(
        Band::Plain,
        vec![
            span(1, about_page, Tone::Dim),
            span(WHEN_AT + 6, format!("{}/{}", at + 1, list.len()), Tone::Dim),
        ],
    ));
    rows.push(rule());
    for slot in 0..VISIBLE {
        let Some(&o) = list.get(top + slot) else {
            rows.push(row(Band::Plain, Vec::new()));
            continue;
        };
        let opt = &s.opts[o];
        let selected = top + slot == at;
        if opt.def.target == Target::FirstPersonFov {
            let edit = s.menu.edit.filter(|_| selected);
            rows.push(fov::row(opt, selected, edit));
            if selected || s.menu.edit.is_none() {
                s.menu.slider = Some(previous.take().unwrap_or_else(|| fov::Slider::new(top + slot, o)));
            }
            continue;
        }
        let label_tone = if selected { Tone::Heading } else { Tone::Text };
        let mut spans = vec![span(LABEL_AT, opt.def.label, label_tone)];
        match (&opt.env, s.menu.edit.filter(|_| selected)) {
            (Some((text, _)), _) => {
                spans.push(span(VALUE_AT, text.clone(), Tone::Fixed));
                spans.push(span(WHEN_AT, "environment", Tone::Fixed));
            }
            (None, Some(e)) => {
                spans.push(span(
                    VALUE_AT,
                    format!("< {} >", opt.text(pick(e))),
                    Tone::Value,
                ));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
            (None, None) => {
                spans.push(span(VALUE_AT, opt.text(opt.wanted), Tone::Value));
                let (w, t) = when_text(opt.when(s.live));
                spans.push(span(WHEN_AT, w, t));
            }
        }
        rows.push(row(
            if selected {
                Band::Selected
            } else {
                Band::Plain
            },
            spans,
        ));
    }
    rows.push(rule());
    let selected = list.get(at).map(|&o| &s.opts[o]);
    let mut about = selected.map_or_else(Vec::new, |o| wrap(o.def.about, (COLUMNS - 2) as usize));
    about.resize(ABOUT_ROWS, String::new());
    for line in about.into_iter().take(ABOUT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, Tone::Text)]));
    }
    let (effect, effect_tone, state_line) = match selected {
        Some(o) => match (&o.env, o.def.env) {
            (Some((text, _)), Some(var)) => (
                format!("Fixed by {var}={text} in the environment; the file's value is not used."),
                Tone::Fixed,
                if o.def.target == Target::UpscalerScale {
                    super::ours_status(o.def.target)
                } else {
                    String::new()
                },
            ),
            _ => {
                let when = o.when(s.live);
                let tone = if matches!(when, When::Now | When::Reset) {
                    Tone::Now
                } else {
                    Tone::Later
                };
                let running = if o.wanted != o.running && !matches!(when, When::Now | When::Reset) {
                    format!("This run: {}.", o.text(o.running))
                } else {
                    super::ours_status(o.def.target)
                };
                (file::when(when), tone, running)
            }
        },
        None => (String::new(), Tone::Dim, String::new()),
    };
    let mut effect = wrap(&effect, (COLUMNS - 2) as usize);
    effect.resize(EFFECT_ROWS, String::new());
    for line in effect.into_iter().take(EFFECT_ROWS) {
        rows.push(row(Band::Plain, vec![span(1, line, effect_tone)]));
    }
    let line = s.menu.note.clone().unwrap_or(state_line);
    rows.push(row(Band::Plain, vec![span(1, line, Tone::Later)]));
    if s.menu.note.is_none() && s.manager.is_none() && selected.is_some_and(|o| o.def.target.in_block()) {
        let last = rows.len() - 1;
        rows[last] = row(
            Band::Plain,
            vec![span(
                1,
                "No hooks for this build: the title's settings are not changed.",
                Tone::Fixed,
            )],
        );
    }
    rows.push(rule());
    let hints = if s.menu.edit.is_some() && selected.is_some_and(|o| o.def.target == Target::FirstPersonFov) {
        "Left/Right adjust   Down reset   A/Enter save   B/Esc cancel"
    } else if s.menu.edit.is_some() {
        "Left/Right choose   A/Enter set   B/Esc cancel"
    } else {
        "Up/Down move   Left/Right page   A/Enter change   B/Esc close   F10 hide"
    };
    rows.push(row(Band::Hints, vec![span(1, hints, Tone::Dim)]));
    overlay::show(Panel {
        columns: COLUMNS,
        rows,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reflection_quality_waits_for_restart_in_both_directions() {
        use crate::settings::{BLOCK_SIZE, applying, load};
        use std::sync::atomic::Ordering;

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
                s.menu.page = 2;
                let rows = on_page(s, 2);
                let row = rows.iter()
                    .position(|&i| s.opts[i].def.key == "reflection_quality")
                    .unwrap();
                s.menu.cursor[2] = row;
                act_on(s, CONFIRM);
                for &action in actions {
                    act_on(s, action);
                }
                act_on(s, CONFIRM);
                let opt = &s.opts[rows[row]];
                assert_eq!(when_text(opt.when(s.live)).0, "next start");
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

    /// The screen effects' help texts carry their warnings: each is shown whole in the
    /// panel's rows for it, and each label fits before the value's column.
    #[test]
    fn categories_place_settings_on_the_expected_tabs() {
        assert_eq!(category("resolution"), 0);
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
            let n = larp_game::settings::SETTINGS
                .iter()
                .filter(|d| category(d.key) == page && !d.at_launch() && !d.ini_only())
                .count();
            assert!(n > 0, "tab {} is empty", PAGE_NAMES[page]);
        }
        // The tab bar fits the panel.
        let width: usize = PAGE_NAMES.iter().map(|n| n.len() + 2).sum();
        assert!(width <= 70, "{width}");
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
            assert!(preset.name.len() < usize::from(VALUE_AT - LABEL_AT), "{}", preset.name);
            assert!(wrap(preset.about, (COLUMNS - 2) as usize).len() <= 2, "{}", preset.name);
            for &(key, text) in preset.set {
                let def = larp_game::settings::SETTINGS
                    .iter()
                    .find(|d| d.key == key)
                    .unwrap_or_else(|| panic!("{}: no setting {key}", preset.name));
                assert!(
                    def.choices.iter().any(|c| c.text == text),
                    "{}: {key} has no choice {text}",
                    preset.name
                );
            }
        }
    }

    #[test]
    fn the_screen_effects_help_fits_the_panel() {
        for key in ["depth_of_field", "vignette", "aim_vignette", "dark_edges", "heat_haze"] {
            let def = larp_game::settings::SETTINGS.iter().find(|s| s.key == key).expect(key);
            let about = wrap(def.about, (COLUMNS - 2) as usize);
            assert!(about.len() <= ABOUT_ROWS, "{key}: {about:?}");
            assert!(def.about.starts_with("Experimental"), "{key}");
            assert!(def.label.chars().count() < usize::from(VALUE_AT - LABEL_AT), "{key}");
        }
    }
}
